SHELL := /usr/bin/env bash
.DEFAULT_GOAL := help

UNAME_S := $(shell uname -s)
VERSION ?= $(shell awk -F'"' '/^\[workspace\.package\]/{f=1} f && /^version/{print $$2; exit}' Cargo.toml)
CARGO_FLAGS ?=
ARGS ?= probe

ifneq ($(wildcard /opt/homebrew/opt/rustup/bin),)
export PATH := /opt/homebrew/opt/rustup/bin:$(PATH)
endif

.PHONY: help install audio-tap dev check test fmt cli dmg linux-pkg

help: ## Show common development commands
	@printf "Khairn v$(VERSION) development targets:\n\n"
	@awk 'BEGIN {FS = ":.*## "} /^[a-zA-Z0-9_-]+:.*## / {printf "  \033[36m%-12s\033[0m %s\n", $$1, $$2}' $(MAKEFILE_LIST)

install: ## Install desktop frontend dependencies with pnpm
	cd apps/desktop && pnpm install --frozen-lockfile

audio-tap: ## Build macOS CoreAudio Process Tap helper (macOS only)
ifeq ($(UNAME_S),Darwin)
	./scripts/build-macos-audio-tap.sh target/khairn-audio-tap
else
	@echo "Skipping audio-tap sidecar on $(UNAME_S) (PipeWire is used on Linux)."
endif

dev: ## Start Vite HMR + Khairn desktop window for fast local iteration
	@if [[ ! -d apps/desktop/node_modules ]]; then cd apps/desktop && pnpm install --frozen-lockfile; fi
	@mkdir -p apps/desktop/dist
ifeq ($(UNAME_S),Darwin)
	@if [[ ! -x target/khairn-audio-tap || crates/khairn-audio/macos/khairn_audio_tap.swift -nt target/khairn-audio-tap ]]; then \
		./scripts/build-macos-audio-tap.sh target/khairn-audio-tap; \
	fi
endif
	@set -e; \
	(cd apps/desktop && pnpm dev) & \
	VITE_PID=$$!; \
	trap 'kill $$VITE_PID 2>/dev/null || true' EXIT INT TERM; \
	for _ in $$(seq 1 30); do \
		if nc -z 127.0.0.1 5173 2>/dev/null; then break; fi; \
		sleep 0.25; \
	done; \
	KHAIRN_AUDIO_TAP_BIN="$(CURDIR)/target/khairn-audio-tap" cargo run $(CARGO_FLAGS) -p khairn-desktop

check: ## Run boundary checks, packaging checks, fmt, clippy, tests, and UI build
	./scripts/check-boundaries.sh
	./scripts/verify-linux-packaging.sh
	./scripts/verify-macos-packaging.sh
	@mkdir -p apps/desktop/dist
	cargo fmt --all -- --check
	cargo clippy --workspace --all-targets $(CARGO_FLAGS) -- -D warnings
	cargo test --workspace $(CARGO_FLAGS)
	cd apps/desktop && pnpm typecheck && pnpm test && pnpm build

test: ## Run fast Rust and frontend unit tests without full bundle build
	@mkdir -p apps/desktop/dist
	cargo test --workspace $(CARGO_FLAGS)
	cd apps/desktop && pnpm typecheck && pnpm test

fmt: ## Format all Rust crates
	cargo fmt --all

cli: ## Run khairn-cli (example: make cli ARGS="probe-audio")
	@mkdir -p apps/desktop/dist
	cargo run $(CARGO_FLAGS) -p khairn-cli -- $(ARGS)

dmg: ## Build signed macOS Khairn.app, styled .dmg, and CLI archive
	./scripts/build-macos-packages.sh $(VERSION)

linux-pkg: ## Build Linux .deb and AppImage packages
	./scripts/build-linux-packages.sh
