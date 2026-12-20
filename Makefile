# nbtscan-rs: scans networks for NetBIOS name information.
# Run `make` (or `make help`) to list targets.

CARGO ?= cargo
MDBOOK ?= mdbook
NAME ?= nbtscan-rs
ORIG ?= nbtscan
ASSETS ?= target/dist
# Target for `make compare`. Loopback addresses get the fake responder in a
# throwaway network namespace; anything else is scanned for real.
HOST ?= 127.0.0.1

# Set TARGET (e.g. x86_64-unknown-linux-musl) to build and package a static
# binary for that target instead of the host one.
TARGET ?=

# cargo's target directory, if CARGO_TARGET_DIR moves it.
TARGET_DIR ?= $(or $(CARGO_TARGET_DIR),target)

ifeq ($(TARGET),)
BIN := $(TARGET_DIR)/release/$(NAME)
TARGET_FLAG :=
else
BIN := $(TARGET_DIR)/$(TARGET)/release/$(NAME)
TARGET_FLAG := --target $(TARGET)
endif

.DEFAULT_GOAL := help
.PHONY: help build install test e2e cov fmt fmt-check lint check assets deb rpm compare docs clean

help: ## Show this help
	@grep -E '^[a-zA-Z0-9_-]+:.*?## .*$$' $(MAKEFILE_LIST) \
		| sort \
		| awk 'BEGIN {FS = ":.*?## "}; {printf "  \033[36m%-12s\033[0m %s\n", $$1, $$2}'

build: ## Build the release binary (TARGET=... for a static one)
	$(CARGO) build --release --locked $(TARGET_FLAG)

install: ## Install the binary into ~/.cargo/bin
	$(CARGO) install --path . --locked

test: ## Run the unit, integration and e2e tests
	$(CARGO) test --locked

e2e: ## Run only the end to end tests against a fake responder
	@test -f tests/e2e.rs || { echo "no tests/e2e.rs yet"; exit 1; }
	$(CARGO) test --locked --test e2e

cov: ## Line coverage summary (needs cargo-llvm-cov)
	$(CARGO) llvm-cov --locked --summary-only

fmt: ## Format the code
	$(CARGO) fmt --all

fmt-check: ## Check the formatting without changing anything
	$(CARGO) fmt --all -- --check

lint: ## Run clippy, denying warnings
	$(CARGO) clippy --all-targets --locked -- -D warnings

check: fmt-check lint test ## Run everything CI runs (fmt, clippy, tests)

assets: build ## Generate the man page and shell completions
	mkdir -p $(ASSETS)
	$(BIN) --man > $(ASSETS)/$(NAME).1
	$(BIN) --completions bash > $(ASSETS)/$(NAME).bash
	$(BIN) --completions zsh > $(ASSETS)/_$(NAME)
	$(BIN) --completions fish > $(ASSETS)/$(NAME).fish

deb: assets ## Build the .deb package (needs cargo-deb)
	$(CARGO) deb --no-build --locked $(TARGET_FLAG)

rpm: assets ## Build the .rpm package (needs cargo-generate-rpm)
	$(CARGO) generate-rpm $(TARGET_FLAG)

compare: build ## Compare the output with nbtscan (HOST=... for a real target)
	@command -v $(ORIG) >/dev/null || { echo "$(ORIG) is not installed"; exit 1; }
	@test -x scripts/compare.sh || { echo "no scripts/compare.sh yet"; exit 1; }
	scripts/compare.sh $(BIN) $(HOST)

docs: ## Build the docs site into target/book
	@test -d docs || { echo "no docs/ yet"; exit 1; }
	$(MDBOOK) build docs

clean: ## Remove build output
	$(CARGO) clean
	rm -rf $(ASSETS)
