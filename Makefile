# Every workflow is a make target wrapping Docker Compose (DESIGN.md §9.7).
# Only Docker (with Compose) and make are needed on the host.

SHELL := /bin/bash
.DEFAULT_GOAL := help

include docker/versions.env

# Values set in the environment win over .env: CI sets UBUNTU_VERSION per
# matrix job, and .env (made from .env.example when missing, also on CI)
# would otherwise turn every package job into a 26.10 build.
FROM_ENV := UBUNTU_VERSION CARGO_BUILD_JOBS E2E_MARK STEWARD_COMPOSITOR BUILD_CACHE E2E_JOBS E2E_GPU
$(foreach v,$(FROM_ENV),$(if $(filter environment,$(origin $(v))),$(eval SAVED_$(v) := $($(v)))))
-include .env
$(foreach v,$(FROM_ENV),$(if $(SAVED_$(v)),$(eval $(v) := $(SAVED_$(v)))))

# Development targets Ubuntu 26.10 for now. 24.04 and 26.04 still build
# (UBUNTU_VERSION=24.04 make check) and join the gate once the project is
# complete (ADR 0007).
UBUNTU_VERSION ?= 26.10
SUPPORTED_RELEASES := 26.10
LATER_RELEASES := 24.04 26.04
HOST_UID := $(shell id -u)
HOST_GID := $(shell id -g)
UBUNTU_IMAGE := $(UBUNTU_IMAGE_$(subst .,_,$(UBUNTU_VERSION)))
ifeq ($(UBUNTU_IMAGE),)
$(error Unsupported UBUNTU_VERSION=$(UBUNTU_VERSION); use one of: $(SUPPORTED_RELEASES) $(LATER_RELEASES))
endif

# Docker Desktop runs containers in a VM that cannot reach the host's Wayland
# socket, so `make app` serves the window over VNC instead (ADR 0004, 0009).
DOCKER_OS := $(shell docker info --format '{{.OperatingSystem}}' 2>/dev/null)
ifneq ($(findstring Docker Desktop,$(DOCKER_OS)),)
APP_SERVICE := app-vnc
else
APP_SERVICE := app
endif

# The build cache: one per Ubuntu release, and one per work copy when .env
# names it (BUILD_CACHE), so git worktrees don't rebuild each other's crates.
TARGET_VOLUME := steward-target-$(UBUNTU_VERSION)$(if $(BUILD_CACHE),-$(BUILD_CACHE))
export UBUNTU_VERSION UBUNTU_IMAGE HOST_UID HOST_GID TARGET_VOLUME
export NEXTEST_VERSION NEXTEST_SHA256 WATCHEXEC_VERSION WATCHEXEC_SHA256 CARGO_DEB_VERSION CADDY_IMAGE NODE_IMAGE PLAYWRIGHT_IMAGE

# CI_CACHE=1 (set in CI): image layers come from GitHub Actions' cache, so an
# image is only rebuilt when something it is built from changes. Only jobs
# that also set CI_CACHE_WRITE=1 (one per image, on main) write it: caches
# written by a pull request serve only that pull request, and every writer
# adds to the repository's 10 GB, which GitHub enforces by evicting the
# oldest caches. Local builds never use either.
comma := ,
# The Compose files live in docker/; paths inside them are from the top folder.
DC := docker compose --project-directory .
COMPOSE := $(DC) -f docker/compose.desktop.yaml $(if $(CI_CACHE),-f docker/compose.ci.yaml) \
	$(if $(CI_CACHE_WRITE),-f docker/compose.ci-write.yaml)
CI_CACHE_FROM = $(if $(CI_CACHE),--cache-from type=gha$(comma)scope=$(1)-$(UBUNTU_VERSION))
CI_CACHE_TO = $(if $(CI_CACHE_WRITE),--cache-to type=gha$(comma)mode=max$(comma)scope=$(1)-$(UBUNTU_VERSION))
RUN := $(COMPOSE) run --rm


.PHONY: observe observe-down qml-profile
.PHONY: deb-base help init images fixture app shell test e2e lint lint-host check check-all lockfile down clean i18n deb deb-dev deb-test flatpak-test arch-test flatpak-e2e-build flatpak-e2e keys apt-e2e publish-apt perf shots demo flatpak site site-test site-preview store-images

help: ## Show this help
	@grep -hE '^[a-z-]+:.*## ' $(MAKEFILE_LIST) | awk -F':.*## ' '{printf "  make %-11s %s\n", $$1, $$2}'
	@echo "  Variables: UBUNTU_VERSION=26.10 (default) or 24.04|26.04  k=<test filter for make e2e>"

.env:
	cp .env.example .env

init: .env images fixture keys ## First-time setup: images, the fake home, the dev signing key

images: ## Build the dev image for UBUNTU_VERSION
	$(COMPOSE) --profile build build dev-image

fixture: images ## (Re)create the fake home folder the app runs against
	$(RUN) fixture

app: images ## Run the app against the fake home (restarts on save)
	@if [ "$(APP_SERVICE)" = app-vnc ]; then \
	  echo "Docker Desktop detected: connect a VNC viewer to 127.0.0.1:5900"; fi
	$(RUN) --service-ports $(APP_SERVICE)

shell: images ## A shell with the full toolchain
	$(RUN) shell

lockfile: images ## Create or update Cargo.lock
	$(RUN) shell cargo generate-lockfile

test: images ## Unit and integration tests
	$(RUN) test

# How the end-to-end tests run on this machine (tests/README.md): parts side
# by side (jobs=4 or auto) and drawn on a GPU (gpu=auto, intel, amd, nvidia).
# Both default to off, as on CI; set E2E_JOBS and E2E_GPU in .env to keep them.
jobs ?= $(or $(E2E_JOBS),1)
gpu ?= $(or $(E2E_GPU),off)

e2e: images ## End-to-end tests (k=E0_03 for one, shard=2/4 for a part, jobs=auto gpu=auto for speed)
	E2E_COMPOSE="$(COMPOSE)" E2E_JOBS="$(jobs)" E2E_GPU="$(gpu)" E2E_SHARD="$(shard)" docker/scripts/e2e-run \
	  -e E2E_K="$(k)" -e E2E_SHARD="$(shard)" -e STEWARD_MONKEY_STEPS="$(steps)" -e STEWARD_MONKEY_SEED="$(seed)" \
	  -e STEWARD_MODEL_EXAMPLES="$(examples)" -e STEWARD_MODEL_STEPS="$(model_steps)" -e STEWARD_MODEL_RANDOM="$(random)"

# Packaging (P6-T08). One .deb per Ubuntu release, built and tested in Docker.
# CI uses buildx's own builder (docker-container driver): Docker's built-in
# driver cannot export layers to GitHub Actions' cache.
DEB_BUILD = docker $(if $(CI_CACHE),buildx )build -f docker/desktop.Dockerfile \
	--build-arg UBUNTU_IMAGE=$(UBUNTU_IMAGE) --build-arg UBUNTU_VERSION=$(UBUNTU_VERSION) \
	--build-arg CARGO_DEB_VERSION=$(CARGO_DEB_VERSION) \
	--build-arg STEWARD_ONEDRIVE_CLIENT_ID=$(STEWARD_ONEDRIVE_CLIENT_ID) \
	$(if $(DEB_FEATURES),--build-arg STEWARD_FEATURES=$(DEB_FEATURES)) \
	--build-arg STEWARD_ONEDRIVE_TENANT=$(STEWARD_ONEDRIVE_TENANT)

# In CI the toolchain stages (Ubuntu packages, Rust, lintian, cargo-deb) are
# cached on their own: they change rarely, while the compiled stages change
# with every commit and would crowd them out of the cache. Downloaded crates
# and compiled dependencies live in cache mounts, which CI keeps separately
# (.github/workflows, buildkit-cache-dance).
deb-base:
	$(if $(CI_CACHE_WRITE),$(DEB_BUILD) $(call CI_CACHE_FROM,debtools) $(call CI_CACHE_TO,debtools) --target debtools .,@true)
	$(if $(CI_CACHE_WRITE),$(DEB_BUILD) $(call CI_CACHE_FROM,install) $(call CI_CACHE_TO,install) --target install-base .,@true)

deb: deb-base ## Build the .deb for UBUNTU_VERSION into dist/
	$(DEB_BUILD) $(call CI_CACHE_FROM,debtools) --target artifact --output type=local,dest=dist/$(UBUNTU_VERSION) .
	@ls -l dist/$(UBUNTU_VERSION)

deb-dev: ## A .deb for testing: Pivot inside (with Pivot's own .deb installed) and traces to make observe (STEWARD_OTLP); never for release
	$(MAKE) deb DEB_FEATURES=steward/observe,steward/pivot
	@echo "Not for release: built with steward/observe and steward/pivot, in dist/$(UBUNTU_VERSION)"

deb-test: ## Install the .deb in a clean Ubuntu and run the smoke scenarios (deb=FILE: one you have)
	$(if $(deb),rm -rf dist/given && mkdir -p dist/given && cp "$(deb)" dist/given/)
	$(DEB_BUILD) $(call CI_CACHE_FROM,debtools) $(call CI_CACHE_FROM,install) \
	  $(if $(deb),--build-arg DEB_SOURCE=given --build-context given=dist/given) \
	  --target install-test $(if $(CI_CACHE),--load) -t steward-install-test:$(UBUNTU_VERSION) .
	docker run --rm --security-opt seccomp=unconfined --tmpfs /tmp:exec,mode=1777 \
	  -v $(CURDIR)/artifacts:/workspace/artifacts steward-install-test:$(UBUNTU_VERSION)

flatpak: ## Build the Flatpak bundle into dist/flatpak/ (runtimes cached in a volume)
	$(COMPOSE) --profile flatpak build flatpak
	$(COMPOSE) --profile flatpak run --rm flatpak

# The Arch package's test container is capped (ARCH_CPUS, ARCH_MEMORY) so a
# release build beside other work can't take the whole machine. Local runs
# keep Arch's downloaded packages in a volume (steward-arch-pkgs), so only the
# first run downloads Qt and Rust; CI always starts empty.
ARCH_CPUS ?= 4
ARCH_MEMORY ?= 6g
arch-test: ## Build the Arch package from this tree in a clean Arch Linux, install it and start the app (dist/arch/)
	rm -rf dist/given-arch dist/arch && mkdir -p dist/given-arch dist/arch
	v=$$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1); t=$$(git stash create); \
	  git archive --prefix=steward-$$v/ -o dist/given-arch/steward.tar.gz $${t:-HEAD}
	docker run --rm --cpus=$(ARCH_CPUS) --memory=$(ARCH_MEMORY) --memory-swap=$(ARCH_MEMORY) \
	  -v $(CURDIR):/src:ro -v $(CURDIR)/dist/given-arch:/given:ro -v $(CURDIR)/dist/arch:/out \
	  $(if $(CI),,-v steward-arch-pkgs:/var/cache/pacman/pkg) \
	  -e CARGO_BUILD_JOBS=$(ARCH_CPUS) \
	  -e STEWARD_ONEDRIVE_CLIENT_ID="$(STEWARD_ONEDRIVE_CLIENT_ID)" -e STEWARD_ONEDRIVE_TENANT="$(STEWARD_ONEDRIVE_TENANT)" \
	  archlinux:latest /src/packaging/arch/test

flatpak-test: ## Install a Flatpak bundle on a plain Ubuntu and run the smoke scenarios (flatpak=FILE; default dist/flatpak/)
	rm -rf dist/given-flatpak && mkdir -p dist/given-flatpak
	cp "$(or $(flatpak),$(firstword $(wildcard dist/flatpak/*.flatpak)))" dist/given-flatpak/
	$(DEB_BUILD) --target flatpak-test -t steward-flatpak-test:$(UBUNTU_VERSION) .
	docker run --rm --security-opt seccomp=unconfined --security-opt apparmor=unconfined \
	  --security-opt systempaths=unconfined --tmpfs /tmp:exec,mode=1777 \
	  -v steward-flatpak-system:/var/lib/flatpak -v $(CURDIR)/dist/given-flatpak:/given:ro \
	  -v $(CURDIR)/artifacts:/workspace/artifacts $(if $(k),-e FLATPAK_K="$(k)") \
	  steward-flatpak-test:$(UBUNTU_VERSION)

flatpak-e2e-build: ## Build a test Flatpak with the test hooks into dist/flatpak-e2e/ (never published)
	$(COMPOSE) --profile flatpak build flatpak
	$(COMPOSE) --profile flatpak run --rm -e STEWARD_FLATPAK_E2E=1 flatpak

flatpak-e2e: images ## End-to-end scenarios with the app run from the test Flatpak (k=, shard=)
	docker build -f docker/flatpak-e2e.Dockerfile --build-arg UBUNTU_VERSION=$(UBUNTU_VERSION) \
	  -t steward-flatpak-e2e:$(UBUNTU_VERSION) docker
	docker run --rm --init --security-opt seccomp=unconfined --security-opt apparmor=unconfined \
	  --security-opt systempaths=unconfined \
	  --tmpfs /home/dev:uid=$(HOST_UID),gid=$(HOST_GID) --tmpfs /tmp:mode=1777,exec \
	  -v $(CURDIR):/workspace -v $(TARGET_VOLUME):/var/cache/cargo-target \
	  -v steward-flatpak-system:/var/lib/flatpak -v $(CURDIR)/dist/flatpak-e2e:/given:ro \
	  -e LANG=C.UTF-8 -e HOST_UID=$(HOST_UID) -e HOST_GID=$(HOST_GID) \
	  -e E2E_K="$(k)" -e E2E_SHARD="$(shard)" -e E2E_MARK="$(mark)" \
	  steward-flatpak-e2e:$(UBUNTU_VERSION)

keys: ## Throwaway development key for the apt repository (secrets/, git-ignored)
	@test -s secrets/apt_signing_key.asc || docker build -q -f docker/aptrepo.Dockerfile \
	  --build-arg UBUNTU_IMAGE=$(UBUNTU_IMAGE) -t steward-aptrepo:dev . >/dev/null
	@test -s secrets/apt_signing_key.asc || docker run --rm --entrypoint bash -u $(HOST_UID):$(HOST_GID) \
	  -v $(CURDIR):/w -w /w steward-aptrepo:dev docker/scripts/make-dev-key secrets

publish-apt: keys ## Publish dist/*/ to the local repository (APT_SUITE=dev by default)
	$(DC) -f docker/compose.yaml --profile publish run --rm aptrepo

apt-e2e: keys ## E6-06: install with apt from the local repository, then upgrade
	docker/scripts/apt-e2e

# The website (P6-T10, ADR 0018), built and tested in the pinned Node and
# Playwright images as GitHub Pages will serve it, under /steward/.
SITE_RUN = docker run --rm -u $$(id -u):$$(id -g) -e HOME=/tmp -e ASTRO_TELEMETRY_DISABLED=1 \
	-e BASE_PATH=/steward/ -v "$(CURDIR)":/w -w /w/site

# npm's downloads are kept between runs (NPM_CACHE), and the packages are
# installed again only when package-lock.json changes: site/node_modules
# remembers the lock file it came from (.lock-sha).
NPM_CACHE ?= $(HOME)/.cache/steward-npm
site: ## Build the website into site/dist and check every link
	@mkdir -p "$(NPM_CACHE)"
	$(SITE_RUN) -v "$(NPM_CACHE)":/tmp/.npm $(NODE_IMAGE) sh -c '\
	  want=$$(sha256sum package-lock.json | cut -c1-64); \
	  if [ "$$(cat node_modules/.lock-sha 2>/dev/null)" = "$$want" ]; then echo "site: packages unchanged, not reinstalled"; \
	  else npm ci --no-audit --no-fund --prefer-offline && echo "$$want" > node_modules/.lock-sha; fi \
	  && npm run check'

site-test: site ## E6-08 and E6-14: the website's browser tests, then every page on every screen
	$(SITE_RUN) -e CI=1 --ipc=host $(PLAYWRIGHT_IMAGE) sh -c '\
	  npx playwright test --project=chromium && npx playwright test --project=display --project=display-webkit --project=crawl'

store-images: ## The App Center and README images, from the captures of `make shots` (docs/screenshots/)
	$(SITE_RUN) $(PLAYWRIGHT_IMAGE) sh -c 'npm ci --silent && node scripts/store-images.mjs'

site-preview: site ## Serve the built website at http://127.0.0.1:4321/steward/ (host=0.0.0.0: to phones on the network)
	$(SITE_RUN) -p $(or $(host),127.0.0.1):4321:4321 $(NODE_IMAGE) npx astro preview --host 0.0.0.0 --port 4321

shots: images ## Light and dark screenshots for the site and AppStream (artifacts/shots/; k= for some)
	$(RUN) -e E2E_MARK=shots -e E2E_K="$(k)" e2e

demo: images ## The site's click-through demo, captured from the app (site/public/demo/); only="a b" for some screens
	$(RUN) e2e docker/scripts/run-e2e python3 tests/tools/capture_demo.py $(only)

readme-gif: images ## The README's animated Tidy demo, from the app (docs/screenshots/tidy-demo-*.gif)
	$(RUN) e2e docker/scripts/run-e2e python3 tests/tools/capture_readme_gif.py

perf: images ## Performance pass (DESIGN.md §8.4): optimised build, timings in artifacts/perf/
	$(RUN) e2e bash -c 'export CARGO_TARGET_DIR=$$CARGO_TARGET_DIR/perf && \
	  cargo build --release --locked -p steward -p steward-indexer --features steward/e2e,steward/observe,steward-indexer/e2e && \
	  cargo test --release --locked -p steward-core --test index e3_10 -- --nocapture | grep E3-10 && \
	  STEWARD_BIN=$$CARGO_TARGET_DIR/release/steward python3 tests/tools/perf.py'

qml-profile: images ## Start-up cost per QML component (Qt's QML profiler), in artifacts/qml-profile/
	$(RUN) e2e bash -c 'export CARGO_TARGET_DIR=$$CARGO_TARGET_DIR/perf && \
	  cargo build --release --locked -p steward -p steward-indexer --features steward/e2e,steward/observe,steward-indexer/e2e && \
	  STEWARD_BIN=$$CARGO_TARGET_DIR/release/steward python3 tests/tools/qml_profile.py'

i18n: images ## Extract messages to po/steward.pot, merge into po/*.po, remake the pseudo-locale
	$(RUN) shell bash -c 'docker/scripts/i18n extract && docker/scripts/i18n update && docker/scripts/i18n pseudo && docker/scripts/i18n check'

lint: images lint-host ## Formatting, clippy, Dockerfile and Compose checks
	$(RUN) lint

lint-host:
	docker run --rm -i $(HADOLINT_IMAGE) hadolint --ignore DL3008 --ignore DL3059 - < docker/desktop.Dockerfile
	docker run --rm -i $(HADOLINT_IMAGE) hadolint --ignore DL3008 - < docker/aptrepo.Dockerfile
	docker run --rm -i $(HADOLINT_IMAGE) hadolint --ignore DL3008 - < docker/flatpak.Dockerfile
	docker run --rm -i $(HADOLINT_IMAGE) hadolint --ignore DL3008 - < docker/flatpak-e2e.Dockerfile
	$(DC) -f docker/compose.yaml -f docker/compose.test.yaml config -q
	$(COMPOSE) config -q
	E2E_RENDER_GID=0 $(COMPOSE) -f docker/compose.gpu.yaml -f docker/compose.gpu-nvidia.yaml config -q
	$(COMPOSE) --profile build config -q
	$(DC) -f docker/compose.observe.yaml config -q

check: lint test e2e ## The gate on UBUNTU_VERSION
	@echo "check: all green on Ubuntu $(UBUNTU_VERSION)"

check-all: ## The gate on every supported Ubuntu release
	@set -e; for v in $(SUPPORTED_RELEASES); do $(MAKE) --no-print-directory check UBUNTU_VERSION=$$v; done
	@echo "check-all: all green on $(SUPPORTED_RELEASES)"

observe: ## Development traces and metrics: Jaeger :16686, Grafana :3000, Prometheus :9090 (then STEWARD_OTLP=http://localhost:4318)
	$(DC) -f docker/compose.observe.yaml up -d
	@echo "Collector: http://localhost:4318 (in the dev containers: http://host.docker.internal:4318)"
	@echo "Jaeger:    http://127.0.0.1:16686   Grafana: http://127.0.0.1:3000   Prometheus: http://127.0.0.1:9090"

observe-down: ## Stop the observability stack (its data volumes are kept)
	$(DC) -f docker/compose.observe.yaml down

down: ## Stop containers
	$(COMPOSE) down --remove-orphans

clean: ## Stop containers and delete build caches and the fake home
	$(COMPOSE) down --remove-orphans --volumes
	-docker volume ls -q --filter name=steward-target- | xargs -r docker volume rm
	-docker volume rm steward-arch-pkgs
