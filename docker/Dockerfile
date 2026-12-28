# SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
# SPDX-License-Identifier: GPL-3.0-or-later

# Pivot's development image: the Rust toolchain and the engines, so tests
# convert real files. Used through the Makefile (`make test`, `make shell`).

ARG UBUNTU_IMAGE=ubuntu:26.10
FROM ${UBUNTU_IMAGE}

SHELL ["/bin/bash", "-o", "pipefail", "-c"]
ENV DEBIAN_FRONTEND=noninteractive \
    LANG=C.UTF-8

# Engines (P1): FFmpeg, libvips with HEIC/AVIF (libheif and its encoder
# plugins), Poppler, bsdtar; bubblewrap for the sandbox; gio for the Trash.
RUN --mount=type=cache,target=/var/cache/apt,sharing=locked \
    --mount=type=cache,target=/var/lib/apt,sharing=locked \
    rm -f /etc/apt/apt.conf.d/docker-clean && \
    apt-get update && \
    apt-get install -y --no-install-recommends \
      ca-certificates curl build-essential pkg-config \
      ffmpeg libvips-tools libheif-plugin-x265 libheif-plugin-aomenc libheif-plugin-libde265 libheif-plugin-dav1d \
      poppler-utils libarchive-tools bubblewrap libglib2.0-bin

ENV RUSTUP_HOME=/usr/local/rustup \
    CARGO_HOME=/usr/local/cargo \
    PATH=/usr/local/cargo/bin:$PATH \
    CARGO_TARGET_DIR=/var/cache/cargo-target
WORKDIR /tmp/toolchain
COPY rust-toolchain.toml ./
RUN curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs \
      | sh -s -- -y --no-modify-path --profile minimal --default-toolchain none && \
    rustup toolchain install && \
    rustup default "$(sed -n 's/^channel = "\(.*\)"/\1/p' rust-toolchain.toml)" && \
    rustc --version && \
    chmod -R a+rwX "$RUSTUP_HOME" "$CARGO_HOME"

WORKDIR /workspace
