# syntax=docker/dockerfile:1.7
# Build, run and test image for the Steward desktop app (DESIGN.md §9.3).
# Stages: base -> dev (interactive work, tests) -> build (release binaries)
#         base -> package (.deb) -> artifact (just the .deb, for --output)
#         clean Ubuntu -> install-test (installs the .deb with apt, smoke tests).

ARG UBUNTU_IMAGE=ubuntu:24.04
ARG DEB_SOURCE=built
FROM ${UBUNTU_IMAGE} AS base
SHELL ["/bin/bash", "-o", "pipefail", "-c"]
ENV DEBIAN_FRONTEND=noninteractive \
    LANG=C.UTF-8

# Build dependencies, runtime libraries, and what the headless test session needs
# (compositors, D-Bus, accessibility bus, software rendering). Package names are
# confirmed for 24.04 and 26.04 in ADR 0001.
RUN --mount=type=cache,target=/var/cache/apt,sharing=locked \
    --mount=type=cache,target=/var/lib/apt,sharing=locked \
    rm -f /etc/apt/apt.conf.d/docker-clean && \
    apt-get update && \
    apt-get install -y --no-install-recommends \
      ca-certificates curl git xz-utils build-essential pkg-config mold \
      libgtk-4-dev libadwaita-1-dev libgtksourceview-5-dev libwebkitgtk-6.0-dev \
      libpoppler-glib-dev libgtk-4-media-gstreamer gstreamer1.0-plugins-good libgtk-4-bin \
      blueprint-compiler gettext desktop-file-utils appstream \
      gvfs gvfs-backends dbus dbus-daemon bubblewrap poppler-utils libarchive-tools xdg-user-dirs shared-mime-info \
      mutter weston libgl1-mesa-dri libegl-mesa0 \
      at-spi2-core python3 python3-gi gir1.2-atspi-2.0 python3-pytest python3-pil \
      adwaita-icon-theme yaru-theme-gtk yaru-theme-icon fonts-ubuntu

ENV RUSTUP_HOME=/usr/local/rustup \
    CARGO_HOME=/usr/local/cargo \
    PATH=/usr/local/cargo/bin:$PATH \
    CARGO_TARGET_DIR=/var/cache/cargo-target \
    CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUSTFLAGS="-C link-arg=-fuse-ld=mold"
WORKDIR /tmp/toolchain
COPY rust-toolchain.toml ./
RUN curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs \
      | sh -s -- -y --no-modify-path --profile minimal --default-toolchain none && \
    rustup toolchain install && \
    rustup default "$(sed -n 's/^channel = "\(.*\)"/\1/p' rust-toolchain.toml)" && \
    rustc --version

# Qt 6 / QML front end (ADR 0009). A separate layer so the layers above stay cached.
RUN --mount=type=cache,target=/var/cache/apt,sharing=locked \
    --mount=type=cache,target=/var/lib/apt,sharing=locked \
    apt-get update && \
    apt-get install -y --no-install-recommends \
      qt6-base-dev qt6-base-dev-tools qt6-declarative-dev qt6-declarative-dev-tools qmake6 \
      qml6-module-qtquick qml6-module-qtquick-window \
      qml6-module-qtquick-shapes qml6-module-qtqml-workerscript qml6-module-qtquick-templates \
      qml6-module-qtquick-controls qml6-module-qtquick-layouts \
      qt6-wayland qt6-qpa-plugins libqt6svg6 libgl-dev && \
    # Only in Qt 6.5+ (not on 24.04, which has Qt 6.4): installed where they
    # exist; the app checks for QtQuick.Effects at run time.
    for optional in qml6-module-qtquick-effects qt6-svg-plugins; do \
      if apt-cache show "$optional" >/dev/null 2>&1; then \
        apt-get install -y --no-install-recommends "$optional"; fi; \
    done
# Peek (Phase 3): PDF pages, audio and video, and the folder picker in Preferences.
# Video and PDF thumbnailers, as an Ubuntu desktop has, so videos and PDFs in
# the fixture home show a frame or a page (glycin, already here, does
# pictures). The PDF one is Papers' where it is packaged, Evince's before that
# (24.04).
RUN --mount=type=cache,target=/var/cache/apt,sharing=locked \
    --mount=type=cache,target=/var/lib/apt,sharing=locked \
    apt-get update && \
    apt-get install -y --no-install-recommends \
      qml6-module-qtquick-pdf qml6-module-qtmultimedia qml6-module-qtquick-dialogs \
      libqt6multimedia6 ffmpegthumbnailer && \
    if apt-cache show papers >/dev/null 2>&1; then viewer=papers; else viewer=evince; fi && \
    apt-get install -y --no-install-recommends "$viewer"
# Translations (P6-T04): the locales the drafts cover, plus en_US for the
# pseudo-locale, and fonts for Japanese and Chinese.
RUN --mount=type=cache,target=/var/cache/apt,sharing=locked \
    --mount=type=cache,target=/var/lib/apt,sharing=locked \
    apt-get update && \
    apt-get install -y --no-install-recommends locales fonts-noto-cjk python3-hypothesis && \
    locale-gen en_US.UTF-8 de_DE.UTF-8 es_ES.UTF-8 fr_FR.UTF-8 ja_JP.UTF-8 zh_CN.UTF-8
ENV QMAKE=qmake6 \
    QT_LINUX_ACCESSIBILITY_ALWAYS_ON=1
WORKDIR /workspace

# ---- dev: interactive development and tests, runs as the host user ----------
FROM base AS dev
# Inherited from base already; repeated so hadolint (which checks each stage on its own) sees it.
SHELL ["/bin/bash", "-o", "pipefail", "-c"]
ARG HOST_UID=1000
ARG HOST_GID=1000
ARG NEXTEST_VERSION
ARG NEXTEST_SHA256
ARG WATCHEXEC_VERSION
ARG WATCHEXEC_SHA256
RUN --mount=type=cache,target=/var/cache/apt,sharing=locked \
    --mount=type=cache,target=/var/lib/apt,sharing=locked \
    apt-get update && apt-get install -y --no-install-recommends gdb sqlite3 wl-clipboard
# Pivot's engines, so its scenarios run on real files: vips and LibRaw for
# pictures (PV3), ExifTool and FFmpeg for the tools (PV5), and qpdf,
# Ghostscript, Tesseract, Pandoc and LibreOffice for documents and PDF (PV6).
RUN --mount=type=cache,target=/var/cache/apt,sharing=locked \
    --mount=type=cache,target=/var/lib/apt,sharing=locked \
    apt-get update && apt-get install -y --no-install-recommends libvips-tools libraw-bin libimage-exiftool-perl ffmpeg qpdf ghostscript tesseract-ocr pandoc libreoffice-writer-nogui libreoffice-calc-nogui libreoffice-impress-nogui
# Prebuilt, checksum-verified tools (versions in docker/versions.env).
RUN set -eux; \
    curl -sSfL -o /tmp/nextest.tar.gz \
      "https://get.nexte.st/${NEXTEST_VERSION}/x86_64-unknown-linux-gnu.tar.gz"; \
    echo "${NEXTEST_SHA256}  /tmp/nextest.tar.gz" | sha256sum -c -; \
    tar -xzf /tmp/nextest.tar.gz -C /usr/local/cargo/bin cargo-nextest; \
    curl -sSfL -o /tmp/watchexec.tar.xz \
      "https://github.com/watchexec/watchexec/releases/download/v${WATCHEXEC_VERSION}/watchexec-${WATCHEXEC_VERSION}-x86_64-unknown-linux-gnu.tar.xz"; \
    echo "${WATCHEXEC_SHA256}  /tmp/watchexec.tar.xz" | sha256sum -c -; \
    tar -xJf /tmp/watchexec.tar.xz -C /usr/local/bin --strip-components=1 \
      "watchexec-${WATCHEXEC_VERSION}-x86_64-unknown-linux-gnu/watchexec"; \
    rm /tmp/nextest.tar.gz /tmp/watchexec.tar.xz; \
    cargo-nextest --version; watchexec --version
# Ubuntu images ship a default user at UID 1000; replace it with one matching the
# host so files written to the bind-mounted source keep the right owner.
# The cache directories exist (owned by dev) so named volumes inherit that owner.
RUN (userdel -r ubuntu 2>/dev/null || true) && \
    (groupdel ubuntu 2>/dev/null || true) && \
    groupadd -g "${HOST_GID}" dev && \
    useradd -l -m -u "${HOST_UID}" -g "${HOST_GID}" -s /bin/bash dev && \
    mkdir -p "${CARGO_TARGET_DIR}" /usr/local/cargo/registry /usr/local/cargo/git && \
    chown dev:dev /usr/local/cargo "${CARGO_TARGET_DIR}" \
      /usr/local/cargo/registry /usr/local/cargo/git
USER ${HOST_UID}:${HOST_GID}

# ---- build: release binaries -------------------------------------------------
FROM base AS build
ARG UBUNTU_VERSION=unknown
# Development packages only, e.g. steward/observe for traces (make deb-dev).
ARG STEWARD_FEATURES=
COPY . .
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,id=cargo-target-build-${UBUNTU_VERSION},target=/var/cache/cargo-target \
    cargo build --release --locked -p steward -p steward-indexer -p steward-cli -p steward-cloud \
      ${STEWARD_FEATURES:+--features "$STEWARD_FEATURES"} && \
    mkdir -p /out && \
    cp "${CARGO_TARGET_DIR}/release/steward" "${CARGO_TARGET_DIR}/release/steward-indexer" \
       "${CARGO_TARGET_DIR}/release/steward-cli" "${CARGO_TARGET_DIR}/release/steward-cloud" /out/

# ---- debtools: lintian and cargo-deb (cached on their own in CI) -------------
FROM base AS debtools
ARG CARGO_DEB_VERSION
RUN --mount=type=cache,target=/var/cache/apt,sharing=locked \
    --mount=type=cache,target=/var/lib/apt,sharing=locked \
    apt-get update && apt-get install -y --no-install-recommends lintian
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    cargo install cargo-deb --version "${CARGO_DEB_VERSION}" --locked && cargo deb --version

# ---- package: the .deb for this Ubuntu release (P6-T08) ----------------------
FROM debtools AS package
SHELL ["/bin/bash", "-o", "pipefail", "-c"]
# The Microsoft Entra application id that turns OneDrive on (ADR 0017). A
# public client id, not a secret: it is visible in the binary anyway. Empty
# builds say OneDrive is not available.
ARG STEWARD_ONEDRIVE_CLIENT_ID=""
# The directory it is registered in, for a single-tenant registration (a
# tenant id); empty means personal and any organisation's accounts.
ARG STEWARD_ONEDRIVE_TENANT=""
# One build cache per Ubuntu release: objects built against one release's Qt
# must never be linked on another (24.04 has Qt 6.4, 26.10 Qt 6.11).
ARG UBUNTU_VERSION=unknown
COPY . .
# The edition the app offers updates for (P14-T05): this release's .deb only.
# E6-07: lintian on the package, with the accepted tags (each with its reason).
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,id=cargo-target-package-${UBUNTU_VERSION},target=/var/cache/cargo-target \
    STEWARD_EDITION="ubuntu-${UBUNTU_VERSION}" packaging/build-deb /out && \
    lintian --fail-on error,warning --suppress-tags-from-file docker/scripts/lintian-accepted /out/*.deb

# ---- artifact: only the .deb (docker build --output) --------------------------
FROM scratch AS artifact
COPY --from=package /out/ /

# ---- install-test: a clean Ubuntu installs the .deb with apt (E6-05) ---------
ARG UBUNTU_IMAGE=ubuntu:24.04
FROM ${UBUNTU_IMAGE} AS install-base
SHELL ["/bin/bash", "-o", "pipefail", "-c"]
ENV DEBIAN_FRONTEND=noninteractive \
    LANG=C.UTF-8
# Only what the smoke tests need; the app's own dependencies come
# from the package.
RUN --mount=type=cache,target=/var/cache/apt,sharing=locked \
    --mount=type=cache,target=/var/lib/apt,sharing=locked \
    rm -f /etc/apt/apt.conf.d/docker-clean && \
    apt-get update && \
    apt-get install -y --no-install-recommends \
      dbus dbus-daemon mutter libgl1-mesa-dri libegl-mesa0 at-spi2-core \
      python3 python3-gi gir1.2-atspi-2.0 python3-pytest python3-pil \
      xdg-user-dirs locales && \
    locale-gen de_DE.UTF-8

# The .deb under test: the one built above, or one given to `make deb-test
# deb=...` (for example a release's, P14-T01) through the `given` context.
FROM package AS debs-built
FROM scratch AS debs-given
# `given` is a build context (--build-context given=dist/given), not a stage.
# hadolint ignore=DL3022
COPY --from=given . /out/
# hadolint ignore=DL3006
FROM debs-${DEB_SOURCE} AS debs

# install-base changes rarely and is cached on its own in CI (Makefile);
# from here on everything changes with the package.
FROM install-base AS install-test
COPY --from=debs /out/ /tmp/deb/
# Docker's Ubuntu image skips translations and man pages to stay small; a
# desktop installs them, and the test checks they arrive.
RUN rm -f /etc/dpkg/dpkg.cfg.d/excludes
# Recommends are installed on purpose: a user's apt installs them too.
# hadolint ignore=DL3015
RUN --mount=type=cache,target=/var/cache/apt,sharing=locked \
    --mount=type=cache,target=/var/lib/apt,sharing=locked \
    apt-get -o Acquire::Retries=5 update && apt-get install -y /tmp/deb/*.deb
RUN (userdel -r ubuntu 2>/dev/null || true) && useradd -m -u 1000 -s /bin/bash tester
WORKDIR /workspace
COPY tests/ tests/
COPY docker/scripts/ docker/scripts/
RUN chown -R tester /workspace
USER 1000:1000
ENV STEWARD_BIN=/usr/bin/steward \
    STEWARD_INSTALLED=1
CMD ["docker/scripts/run-install-test"]

# --- Flatpak install test (E9-02): the bundle on a plain system --------------
# Only Flatpak, a compositor and the harness: the KDE runtime and the bundle
# are installed when the container starts (docker/scripts/run-flatpak-test),
# because bubblewrap needs the run's relaxed seccomp, which a build lacks.
FROM install-base AS flatpak-test
RUN --mount=type=cache,target=/var/cache/apt,sharing=locked \
    --mount=type=cache,target=/var/lib/apt,sharing=locked \
    apt-get update && \
    apt-get install -y --no-install-recommends flatpak ca-certificates util-linux
RUN (userdel -r ubuntu 2>/dev/null || true) && useradd -m -u 1000 -s /bin/bash tester
WORKDIR /workspace
COPY tests/ tests/
COPY docker/scripts/ docker/scripts/
RUN chown -R tester /workspace
COPY docker/scripts/steward-flatpak /usr/local/bin/steward-flatpak
ENV STEWARD_BIN=/usr/local/bin/steward-flatpak \
    STEWARD_INSTALLED=1
CMD ["docker/scripts/run-flatpak-test"]
