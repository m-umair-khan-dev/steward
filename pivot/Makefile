# SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
# SPDX-License-Identifier: GPL-3.0-or-later

# Everything runs in Docker, as in Steward: no toolchain on the host.

# The Ubuntu release Pivot is built and packaged on (CI and releases set it).
UBUNTU_VERSION ?= 26.10
IMAGE := pivot-dev-qt:$(UBUNTU_VERSION)
# seccomp and AppArmor unconfined let bubblewrap make its namespaces inside
# Docker, as Steward's containers do (Steward's ADR 0005); without them the
# sandbox cannot start and the engine tests fail.
RUN := docker run --rm -i --security-opt seccomp=unconfined --security-opt apparmor=unconfined \
	-u $(shell id -u):$(shell id -g) -e HOME=/tmp -e CARGO_TARGET_DIR=/var/cache/cargo-target -e LANG=C.UTF-8 \
	-e PIVOT_REQUIRE_ENGINES=1 \
	-v $(CURDIR):/workspace -v pivot-cargo-target:/var/cache/cargo-target \
	-v pivot-cargo-registry:/usr/local/cargo/registry \
	$(IMAGE)

.PHONY: help image quality pdf-markdown-review test dbus-test lint fmt shell build dist deb install uninstall shell-install shell-pack shell-uninstall

help: ## This list
	@grep -E '^[a-z-]+:.*## ' $(MAKEFILE_LIST) | sed 's/:.*## /\t/'

image: ## Build the development image (Ubuntu UBUNTU_VERSION, Rust, Qt 6, the engines)
	docker build -t $(IMAGE) -f docker/Dockerfile --build-arg UBUNTU_IMAGE=ubuntu:$(UBUNTU_VERSION) \
	  --build-arg HOST_UID=$(shell id -u) --build-arg HOST_GID=$(shell id -g) .

volumes:
	@docker volume create pivot-cargo-target >/dev/null
	@docker volume create pivot-cargo-registry >/dev/null
	@docker run --rm -u 0 -v pivot-cargo-target:/t -v pivot-cargo-registry:/r $(IMAGE) chmod a+rwx /t /r

build: image volumes ## Build the pivot command
	$(RUN) cargo build --workspace

test: image volumes ## Unit and engine tests, sandbox on and forced off
	$(RUN) cargo build -p pivot-pdf-markdown
	$(RUN) cargo test --workspace
	$(RUN) env PIVOT_NO_SANDBOX=1 cargo test --workspace --test engines --test tools
	$(RUN) env PIVOT_PDF_MARKDOWN=builtin cargo test -p pivot-core --test engines -- pv6_08

dbus-test: build ## The Pivot1 D-Bus contract against a real pivot-app, on a private bus
	$(RUN) dbus-run-session -- python3 -m pytest -q -p no:cacheprovider tests/dbus
	$(RUN) env PIVOT_APP=/var/cache/cargo-target/debug/pivot-app dbus-run-session -- cargo test -p pivot-client --test live -- --test-threads=1

dist: image volumes ## Build optimised pivot, pivot-app and the PDF to Markdown helper into dist/
	$(RUN) sh -c 'cargo build --release -p pivot-cli -p pivot-app -p pivot-pdf-markdown && mkdir -p dist && cd /var/cache/cargo-target/release && cp pivot pivot-app pivot-pdf-markdown /workspace/dist/'

deb: dist ## Pivot's own .deb, into dist/ (it brings its engines as Recommends)
	$(RUN) packaging/build-deb dist

EXT_UUID := pivot@m-umair-khan-dev.github.io
EXT_DIR := shell/$(EXT_UUID)

shell-install: ## Install the GNOME Shell drag wheel extension for this user (log out and in on Wayland)
	install -D -m 0644 $(EXT_DIR)/metadata.json $(HOME)/.local/share/gnome-shell/extensions/$(EXT_UUID)/metadata.json
	install -D -m 0644 $(EXT_DIR)/extension.js $(HOME)/.local/share/gnome-shell/extensions/$(EXT_UUID)/extension.js

shell-uninstall: ## Remove the extension
	rm -rf $(HOME)/.local/share/gnome-shell/extensions/$(EXT_UUID)

shell-pack: image ## A zip for extensions.gnome.org, into dist/
	mkdir -p dist
	cd $(EXT_DIR) && zip -q -r ../../dist/$(EXT_UUID).shell-extension.zip metadata.json extension.js

PREFIX ?= $(HOME)/.local
DATA := $(PREFIX)/share
APP_ID := io.github.m_umair_khan_dev.pivot

# No sudo: everything goes under $(PREFIX) (~/.local by default), which the
# session bus and the desktop already read.
install: dist ## Install the command, the app, its desktop entry, D-Bus activation and file-manager entries
	install -D -m 0755 dist/pivot $(PREFIX)/bin/pivot
	install -D -m 0755 dist/pivot-app $(PREFIX)/bin/pivot-app
	install -D -m 0755 dist/pivot-pdf-markdown $(PREFIX)/libexec/pivot/pivot-pdf-markdown
	install -D -m 0644 data/$(APP_ID).desktop $(DATA)/applications/$(APP_ID).desktop
	cd data/icons && find hicolor -type f -exec install -D -m 0644 {} $(DATA)/icons/{} \;
	install -D -m 0644 -t $(DATA)/pivot/qml/Pivot/Screens data/screens/qmldir crates/pivot-ui/qml/*.qml
	-gtk-update-icon-cache -q -t $(DATA)/icons/hicolor 2>/dev/null
	install -d $(DATA)/dbus-1/services
	sed 's|@BINDIR@|$(PREFIX)/bin|' data/$(APP_ID).service.in > $(DATA)/dbus-1/services/$(APP_ID).service
	install -D -m 0755 "data/integrations/nautilus/Convert with Pivot" "$(DATA)/nautilus/scripts/Convert with Pivot"
	install -D -m 0644 data/integrations/dolphin/pivot.desktop $(DATA)/kio/servicemenus/pivot.desktop
	install -D -m 0644 data/integrations/nemo/pivot.nemo_action $(DATA)/nemo/actions/pivot.nemo_action
	-update-desktop-database $(DATA)/applications 2>/dev/null
	@missing=""; command -v ffmpeg >/dev/null || missing="$$missing ffmpeg"; \
	  command -v vips >/dev/null || missing="$$missing libvips-tools"; \
	  if [ -n "$$missing" ]; then \
	    echo "Pivot converts more formats with:$$missing (pictures such as HEIC and AVIF need libvips-tools)."; \
	    echo "Install them with: sudo apt install$$missing"; fi

uninstall: ## Remove everything install put in place
	rm -f $(PREFIX)/bin/pivot $(PREFIX)/bin/pivot-app $(PREFIX)/libexec/pivot/pivot-pdf-markdown
	-rmdir $(PREFIX)/libexec/pivot 2>/dev/null
	rm -f $(DATA)/applications/$(APP_ID).desktop $(DATA)/dbus-1/services/$(APP_ID).service
	cd data/icons && find hicolor -type f -exec rm -f $(DATA)/icons/{} \;
	rm -rf $(DATA)/pivot/qml/Pivot/Screens
	rm -f "$(DATA)/nautilus/scripts/Convert with Pivot" $(DATA)/kio/servicemenus/pivot.desktop $(DATA)/nemo/actions/pivot.nemo_action
	-update-desktop-database $(DATA)/applications 2>/dev/null

quality: build ## P6's quality review on a fixed set of real documents (downloads them), into tests/quality/results.md
	$(RUN) python3 tests/quality/review.py

pdf-markdown-review: build ## PDF to Markdown: Pivot's converter against pdf_oxide and unpdf, into tests/quality/pdf-markdown.md
	$(RUN) sh -c 'cd spikes/pdf-markdown-candidates && CARGO_TARGET_DIR=/var/cache/cargo-target/spike cargo build --release'
	$(RUN) python3 tests/quality/pdf_markdown.py

lint: image volumes ## Formatting and clippy
	$(RUN) cargo fmt --all --check
	$(RUN) cargo clippy --workspace --all-targets -- -D warnings
	$(RUN) sh -c 'desktop-file-validate data/*.desktop && shellcheck data/integrations/nautilus/* packaging/build-deb'
	$(RUN) python3 -m pyflakes tests/dbus
	$(RUN) sh -c 'node --check $(EXT_DIR)/extension.js && python3 -m json.tool $(EXT_DIR)/metadata.json >/dev/null' 

fmt: image volumes ## Format the code
	$(RUN) cargo fmt --all

shell: image volumes ## A shell with the toolchain and the engines
	docker run --rm -it --security-opt seccomp=unconfined --security-opt apparmor=unconfined -u $(shell id -u):$(shell id -g) -e HOME=/tmp -e CARGO_TARGET_DIR=/var/cache/cargo-target \
		-v $(CURDIR):/workspace -v pivot-cargo-target:/var/cache/cargo-target \
		-v pivot-cargo-registry:/usr/local/cargo/registry $(IMAGE) bash
