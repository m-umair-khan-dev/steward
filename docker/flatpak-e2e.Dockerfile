# The full end-to-end suite against a test Flatpak (E9-02): the dev image,
# which has every tool the scenarios use, plus Flatpak. `make flatpak-e2e`.
ARG UBUNTU_VERSION=26.10
FROM steward-dev:${UBUNTU_VERSION}
# Root on purpose: the runner starts the system bus and installs the bundle,
# then drops to the host user with setpriv before any test runs.
# hadolint ignore=DL3002,DL3066
USER root
# hadolint ignore=DL3008
RUN apt-get update && \
    apt-get install -y --no-install-recommends flatpak util-linux && \
    rm -rf /var/lib/apt/lists/*
CMD ["docker/scripts/run-flatpak-e2e"]
