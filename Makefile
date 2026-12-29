ifeq ($(OS),Windows_NT)
IS_WINDOWS := 1
SHELL := sh
else
IS_WINDOWS :=
endif

override TEST_DIR := C:/pomar-teste
override TEST_CONFIG := $(TEST_DIR)/config.json

export POMAR_REQUIRE_NODE := 1

ifeq ($(IS_WINDOWS),1)
define windows_only
@:
endef
else
define windows_only
@echo "make $@ is Windows-only: it needs the Windows 11 PC. On macOS use 'make check'." >&2; exit 1
endef
endif

.DEFAULT_GOAL := help
.PHONY: help dev check build test-config try restore clean-test

help: ## List the available targets
	@echo "Pomar test commands (GNU make):"
	@awk -F':.*## ' '/^[a-z][a-z-]*:.*## /{printf "  make %-12s %s\n", $$1, $$2}' '$(firstword $(MAKEFILE_LIST))'
	@echo ""
	@echo "Test config: $(TEST_CONFIG) (never touches %APPDATA%\\Pomar)"

dev: ## Windows: run with the test config and --keep-taskbar. Mac: explains, runs check
ifeq ($(IS_WINDOWS),1)
	@sh tools/win/test-config.sh
	cargo run --release --locked -p pomar -- --config "$(TEST_CONFIG)" --keep-taskbar
else
	@echo "make dev runs the app and is Windows-only. Running 'make check' instead." >&2
	@$(MAKE) --no-print-directory check
endif

check: ## Mac: tools/mac/check.sh. Windows: fmt, clippy -D warnings, cargo test, node tests
ifeq ($(IS_WINDOWS),1)
	cargo fmt --check
	cargo clippy --workspace --all-targets --locked -- -D warnings
	cargo test --workspace --locked
	node --test tests/*.test.mjs
else
	tools/mac/check.sh
endif

build: ## Windows: cargo build --release --locked -p pomar
	$(windows_only)
ifeq ($(IS_WINDOWS),1)
	cargo build --release --locked -p pomar
endif

restore: ## Windows: pomar.exe --restore-taskbar (built or downloaded exe)
	$(windows_only)
ifeq ($(IS_WINDOWS),1)
	@sh tools/win/restore.sh
endif

test-config: ## Create the test folder and config.json only if missing
	$(windows_only)
ifeq ($(IS_WINDOWS),1)
	@sh tools/win/test-config.sh
endif

try: ## Windows: run the CI exe of PR=<n> after checking its SHA256 (needs gh)
	$(windows_only)
ifeq ($(IS_WINDOWS),1)
	@sh tools/win/try-pr.sh
endif

clean-test: ## Delete only C:/pomar-teste (asks first)
	$(windows_only)
ifeq ($(IS_WINDOWS),1)
	@sh tools/win/clean-test.sh
endif
