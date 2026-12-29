# SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
# SPDX-License-Identifier: GPL-3.0-or-later

# Pivot's development image. It starts from Steward's development image,
# which has the Rust toolchain, Qt 6 and cxx-qt's needs, mutter, dbus and the
# accessibility test tools (Pivot's window is tested the way Steward's is),
# and adds the conversion engines so tests convert real files.
#
# Build Steward's image first (`make init` in the Steward checkout).

ARG BASE_IMAGE=steward-dev:26.10
FROM ${BASE_IMAGE}

SHELL ["/bin/bash", "-o", "pipefail", "-c"]
USER root
ENV DEBIAN_FRONTEND=noninteractive \
    LANG=C.UTF-8

# Engines (P1): FFmpeg, libvips with HEIC/AVIF (libheif and its encoder
# plugins), Poppler, bsdtar; bubblewrap for the sandbox; gio for the Trash.
RUN --mount=type=cache,target=/var/cache/apt,sharing=locked \
    --mount=type=cache,target=/var/lib/apt,sharing=locked \
    rm -f /etc/apt/apt.conf.d/docker-clean && \
    apt-get update && \
    apt-get install -y --no-install-recommends \
      ffmpeg libvips-tools libraw-bin libheif-plugin-x265 libheif-plugin-aomenc libheif-plugin-libde265 libheif-plugin-dav1d \
      poppler-utils qpdf ghostscript tesseract-ocr pandoc libreoffice-writer-nogui libreoffice-calc-nogui libreoffice-impress-nogui fonts-crosextra-carlito fonts-crosextra-caladea fonts-liberation libimage-exiftool-perl libarchive-tools bubblewrap libglib2.0-bin \
      shellcheck python3-pyflakes desktop-file-utils nodejs

USER dev
WORKDIR /workspace
