ifeq ($(OS),Windows_NT)
IS_WINDOWS := 1
SHELL := sh
else
IS_WINDOWS :=
endif

TEST_DIR ?= C:/pomar-teste
TEST_CONFIG := $(TEST_DIR)/config.json
EXE := target/release/pomar.exe
RUN_FLAGS := --config $(TEST_CONFIG) --keep-taskbar
MAC_TARGET := x86_64-pc-windows-msvc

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
	@awk -F':.*## ' '/^[a-z][a-z-]*:.*## /{printf "  make %-12s %s\n", $$1, $$2}' $(MAKEFILE_LIST)
	@echo ""
	@echo "Test config: $(TEST_CONFIG) (never touches %APPDATA%\\Pomar)"

dev: ## Windows: run with the test config and --keep-taskbar. Mac: explains, runs check
ifeq ($(IS_WINDOWS),1)
	@$(MAKE) --no-print-directory test-config
	cargo run --release --locked -p pomar -- $(RUN_FLAGS)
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
	@exe=$$(ls -t "$(EXE)" $(TEST_DIR)/pr-*/pomar.exe 2>/dev/null | head -n 1); test -n "$$exe" || { echo "no pomar.exe found (looked in target/release and $(TEST_DIR)/pr-*). Run 'make build' or 'make try PR=<n>' first." >&2; exit 1; }; echo "using $$exe"; "$$exe" --restore-taskbar
endif

test-config: ## Create the test folder and config.json only if missing
	$(windows_only)
ifeq ($(IS_WINDOWS),1)
	@mkdir -p "$(TEST_DIR)"
	@if [ -f "$(TEST_CONFIG)" ]; then echo "test config already exists: $(TEST_CONFIG)"; else printf '%s\n' '{' '  "hide_windows_taskbar": false,' '  "dock": { "icon_style": "original" },' '  "icon_overrides": {}' '}' > "$(TEST_CONFIG)" && echo "created $(TEST_CONFIG)"; fi
endif

try: ## Windows: run the CI exe of PR=<n> after checking its SHA256 (needs gh)
	$(windows_only)
ifeq ($(IS_WINDOWS),1)
	@test -n "$(PR)" || { echo "usage: make try PR=<number>" >&2; exit 2; }
	@$(MAKE) --no-print-directory test-config
	@sh tools/win/try-pr.sh "$(PR)" "$(TEST_DIR)" "$(TEST_CONFIG)"
endif

clean-test: ## Delete only the test folder (asks first)
	$(windows_only)
ifeq ($(IS_WINDOWS),1)
	@test -d "$(TEST_DIR)" || { echo "nothing to remove: $(TEST_DIR) does not exist"; exit 0; }
	@printf 'Delete %s and everything inside? [y/N] ' "$(TEST_DIR)"; read answer; case "$$answer" in y|Y|yes|YES) rm -rf "$(TEST_DIR)" && echo "removed $(TEST_DIR)";; *) echo "kept";; esac
endif
