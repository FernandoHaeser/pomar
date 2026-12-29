ifeq ($(OS),Windows_NT)
IS_WINDOWS := 1
else
IS_WINDOWS :=
endif

override TEST_DIR := $(subst \,/,$(LOCALAPPDATA))/pomar-teste
override TEST_CONFIG := $(TEST_DIR)/config.json

export POMAR_REQUIRE_NODE := 1

empty :=
space := $(empty) $(empty)
ROOT_PROGRAM_FILES := $(if $(ProgramFiles),$(subst $(space),?,$(subst \,/,$(ProgramFiles)))/Git)
ROOT_PROGRAM_W6432 := $(if $(ProgramW6432),$(subst $(space),?,$(subst \,/,$(ProgramW6432)))/Git)
ROOT_LOCAL_PROGRAMS := $(if $(LOCALAPPDATA),$(subst $(space),?,$(subst \,/,$(LOCALAPPDATA)))/Programs/Git)
GIT_FOR_WINDOWS_ROOTS := $(ROOT_PROGRAM_FILES) $(ROOT_PROGRAM_W6432) $(ROOT_LOCAL_PROGRAMS)
SH_RELATIVE_PATHS := bin/sh.exe usr/bin/sh.exe

ifeq ($(IS_WINDOWS),1)
SYSTEM_ROOT := $(if $(SystemRoot),$(subst \,/,$(SystemRoot)),C:/Windows)
SHELL := $(SYSTEM_ROOT)/System32/cmd.exe
.SHELLFLAGS := /c
SH_CANDIDATES := $(foreach root,$(GIT_FOR_WINDOWS_ROOTS),$(addprefix $(root)/,$(SH_RELATIVE_PATHS)))
SH_FOUND := $(firstword $(foreach candidate,$(SH_CANDIDATES),$(if $(wildcard $(candidate)),$(candidate))))
ifneq ($(POMAR_GIT_SH),)
POMAR_GIT_SH_PATH := $(subst $(space),?,$(subst \,/,$(POMAR_GIT_SH)))
SH_FOUND := $(if $(wildcard $(POMAR_GIT_SH_PATH)),$(POMAR_GIT_SH_PATH),$(error POMAR_GIT_SH is set to '$(POMAR_GIT_SH)' but that file does not exist))
endif
SH_BIN := $(subst ?, ,$(SH_FOUND))
require_sh = $(if $(SH_BIN),,$(error Git for Windows (sh.exe) not found in the standard folders. Install it from https://git-scm.com/download/win or set POMAR_GIT_SH to the full path of its sh.exe))
else
require_sh =
endif

ifeq ($(IS_WINDOWS),1)
define windows_only
endef
else
define windows_only
@echo "make $@ is Windows-only: it needs the Windows 11 PC. On macOS use 'make check'." >&2; exit 1
endef
endif

HELP_TARGETS := help dev check build restore test-config try try-main clean-test
HELP.help := List the available targets
HELP.dev := Windows: run with the test config and --keep-taskbar. Mac: explains, runs check
HELP.check := Mac: tools/mac/check.sh. Windows: fmt, clippy -D warnings, cargo test, node tests
HELP.build := Windows: cargo build --release --locked -p pomar
HELP.restore := Windows: pomar.exe --restore-taskbar (built or downloaded exe)
HELP.test-config := Create the test folder and config.json only if missing
HELP.try := Windows: run the CI exe of PR=<n> after checking its SHA256 (needs gh)
HELP.try-main := Windows: run the exe of the latest green CI push on main, same checks as try
HELP.clean-test := Delete only %LOCALAPPDATA%/pomar-teste (asks first)

print_help = $(info Pomar test commands (GNU make):)$(foreach target,$(HELP_TARGETS),$(info $(space)$(space)make $(target): $(HELP.$(target))))

.DEFAULT_GOAL := help
ifneq ($(filter help,$(if $(MAKECMDGOALS),$(MAKECMDGOALS),help)),)
$(print_help)
$(info Test config: %LOCALAPPDATA%/pomar-teste/config.json - the installed Pomar config is never touched)
endif
.PHONY: help dev check build test-config try try-main restore clean-test

Makefile: ;

help: ;

%:
	$(print_help)
	$(error Unknown target '$@'. See the list above)

dev:
ifeq ($(IS_WINDOWS),1)
	$(require_sh)
	"$(SH_BIN)" tools/win/test-config.sh
	cargo run --release --locked -p pomar -- --config "$(TEST_CONFIG)" --keep-taskbar
else
	@echo "make dev runs the app and is Windows-only. Running 'make check' instead." >&2
	@$(MAKE) --no-print-directory check
endif

check:
ifeq ($(IS_WINDOWS),1)
	$(require_sh)
	cargo fmt --check
	cargo clippy --workspace --all-targets --locked -- -D warnings
	cargo test --workspace --locked
	"$(SH_BIN)" tools/win/node-tests.sh
else
	tools/mac/check.sh
endif

build:
	$(windows_only)
ifeq ($(IS_WINDOWS),1)
	cargo build --release --locked -p pomar
endif

restore:
	$(windows_only)
ifeq ($(IS_WINDOWS),1)
	$(require_sh)
	"$(SH_BIN)" tools/win/restore.sh
endif

test-config:
	$(windows_only)
ifeq ($(IS_WINDOWS),1)
	$(require_sh)
	"$(SH_BIN)" tools/win/test-config.sh
endif

try:
	$(windows_only)
ifeq ($(IS_WINDOWS),1)
	$(require_sh)
	"$(SH_BIN)" tools/win/try-pr.sh
endif

try-main:
	$(windows_only)
ifeq ($(IS_WINDOWS),1)
	$(require_sh)
	"$(SH_BIN)" tools/win/try-pr.sh main
endif

clean-test:
	$(windows_only)
ifeq ($(IS_WINDOWS),1)
	$(require_sh)
	"$(SH_BIN)" tools/win/clean-test.sh
endif
