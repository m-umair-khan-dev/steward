# SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
# SPDX-License-Identifier: GPL-3.0-or-later

# Pivot's development and build image, on its own (it used to start from
# Steward's): Ubuntu, the Rust toolchain in rust-toolchain.toml, Qt 6 with
# what cxx-qt and Pivot's QML need, D-Bus for the Pivot1 tests, and the
# conversion engines, so tests convert real files. The same image builds the
# .deb, so the package matches the Ubuntu release it is built on.
#
#   docker build --build-arg UBUNTU_IMAGE=ubuntu:26.10 -f docker/Dockerfile .

ARG UBUNTU_IMAGE=ubuntu:26.10
FROM ${UBUNTU_IMAGE}

SHELL ["/bin/bash", "-o", "pipefail", "-c"]
ENV DEBIAN_FRONTEND=noninteractive \
    LANG=C.UTF-8

# Building: compilers, mold, and what the tests and lint use.
RUN --mount=type=cache,target=/var/cache/apt,sharing=locked \
    --mount=type=cache,target=/var/lib/apt,sharing=locked \
    rm -f /etc/apt/apt.conf.d/docker-clean && \
    apt-get update && \
    apt-get install -y --no-install-recommends \
      ca-certificates curl git xz-utils build-essential pkg-config mold dpkg-dev \
      dbus dbus-daemon libglib2.0-bin libglib2.0-dev shared-mime-info bubblewrap \
      python3 python3-gi gir1.2-glib-2.0 python3-pytest python3-pyflakes \
      shellcheck desktop-file-utils nodejs

# Qt 6: what cxx-qt builds against and what Pivot's QML imports.
RUN --mount=type=cache,target=/var/cache/apt,sharing=locked \
    --mount=type=cache,target=/var/lib/apt,sharing=locked \
    apt-get update && \
    apt-get install -y --no-install-recommends \
      qt6-base-dev qt6-base-dev-tools qt6-declarative-dev qt6-declarative-dev-tools qmake6 \
      qml6-module-qtquick qml6-module-qtquick-window qml6-module-qtquick-dialogs \
      qml6-module-qtquick-shapes qml6-module-qtqml-workerscript qml6-module-qtquick-templates \
      qt6-wayland qt6-qpa-plugins libgl-dev

# The engines (P1, P5, P6): FFmpeg, libvips with HEIC/AVIF, camera RAW,
# Poppler, qpdf, Ghostscript, Tesseract, Pandoc, LibreOffice and the fonts
# office files are measured with, ExifTool, bsdtar.
RUN --mount=type=cache,target=/var/cache/apt,sharing=locked \
    --mount=type=cache,target=/var/lib/apt,sharing=locked \
    apt-get update && \
    apt-get install -y --no-install-recommends \
      ffmpeg libvips-tools libraw-bin libheif-plugin-x265 libheif-plugin-aomenc libheif-plugin-libde265 libheif-plugin-dav1d \
      poppler-utils qpdf ghostscript tesseract-ocr pandoc \
      libreoffice-writer-nogui libreoffice-calc-nogui libreoffice-impress-nogui \
      fonts-crosextra-carlito fonts-crosextra-caladea fonts-liberation \
      libimage-exiftool-perl libarchive-tools

# Rust, at the version rust-toolchain.toml names.
ENV RUSTUP_HOME=/usr/local/rustup \
    CARGO_HOME=/usr/local/cargo \
    PATH=/usr/local/cargo/bin:$PATH \
    CARGO_TARGET_DIR=/var/cache/cargo-target \
    CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUSTFLAGS="-C link-arg=-fuse-ld=mold" \
    QMAKE=qmake6
WORKDIR /tmp/toolchain
COPY rust-toolchain.toml ./
RUN curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs \
      | sh -s -- -y --no-modify-path --profile minimal --default-toolchain none && \
    rustup toolchain install && \
    rustup default "$(sed -n 's/^channel = "\(.*\)"/\1/p' rust-toolchain.toml)" && \
    rustc --version && \
    chmod -R a+rwX "$RUSTUP_HOME" "$CARGO_HOME"

# A user with the host's id, so files written to the checkout stay the
# host user's (make passes HOST_UID and HOST_GID; CI uses 1001).
ARG HOST_UID=1000
ARG HOST_GID=1000
RUN (userdel -r ubuntu 2>/dev/null || true) && \
    (groupdel ubuntu 2>/dev/null || true) && \
    (getent group "${HOST_GID}" >/dev/null || groupadd -g "${HOST_GID}" dev) && \
    useradd -l -m -u "${HOST_UID}" -g "${HOST_GID}" -s /bin/bash dev && \
    mkdir -p /var/cache/cargo-target && chown dev /var/cache/cargo-target
USER dev
WORKDIR /workspace
