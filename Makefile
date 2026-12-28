# SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
# SPDX-License-Identifier: GPL-3.0-or-later

# Everything runs in Docker, as in Steward: no toolchain on the host.

IMAGE := pivot-dev:26.10
# seccomp and AppArmor unconfined let bubblewrap make its namespaces inside
# Docker, as Steward's containers do (Steward's ADR 0005); without them the
# sandbox cannot start and the engine tests fail.
RUN := docker run --rm -i --security-opt seccomp=unconfined --security-opt apparmor=unconfined \
	-u $(shell id -u):$(shell id -g) -e HOME=/tmp -e LANG=C.UTF-8 \
	-e PIVOT_REQUIRE_ENGINES=1 \
	-v $(CURDIR):/workspace -v pivot-cargo-target:/var/cache/cargo-target \
	-v pivot-cargo-registry:/usr/local/cargo/registry \
	$(IMAGE)

.PHONY: help image test lint fmt shell build dist install uninstall

help: ## This list
	@grep -E '^[a-z-]+:.*## ' $(MAKEFILE_LIST) | sed 's/:.*## /\t/'

image: ## Build the development image
	docker build -t $(IMAGE) -f docker/Dockerfile .

volumes:
	@docker volume create pivot-cargo-target >/dev/null
	@docker volume create pivot-cargo-registry >/dev/null
	@docker run --rm -v pivot-cargo-target:/t -v pivot-cargo-registry:/r $(IMAGE) chmod a+rwx /t /r

build: image volumes ## Build the pivot command
	$(RUN) cargo build --workspace

test: image volumes ## Unit and engine tests, sandbox on and forced off
	$(RUN) cargo test --workspace
	$(RUN) env PIVOT_NO_SANDBOX=1 cargo test --workspace --test engines

dist: image volumes ## Build an optimised pivot into dist/
	$(RUN) sh -c 'cargo build --release -p pivot-cli && mkdir -p dist && cp /var/cache/cargo-target/release/pivot dist/pivot'

PREFIX ?= $(HOME)/.local

install: dist ## Copy dist/pivot to $(PREFIX)/bin (no sudo; the binary only)
	install -D -m 0755 dist/pivot $(PREFIX)/bin/pivot

uninstall: ## Remove $(PREFIX)/bin/pivot
	rm -f $(PREFIX)/bin/pivot

lint: image volumes ## Formatting and clippy
	$(RUN) cargo fmt --all --check
	$(RUN) cargo clippy --workspace --all-targets -- -D warnings

fmt: image volumes ## Format the code
	$(RUN) cargo fmt --all

shell: image volumes ## A shell with the toolchain and the engines
	docker run --rm -it --security-opt seccomp=unconfined --security-opt apparmor=unconfined -u $(shell id -u):$(shell id -g) -e HOME=/tmp \
		-v $(CURDIR):/workspace -v pivot-cargo-target:/var/cache/cargo-target \
		-v pivot-cargo-registry:/usr/local/cargo/registry $(IMAGE) bash
