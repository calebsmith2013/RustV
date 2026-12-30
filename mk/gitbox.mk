# SPDX-License-Identifier: GPL-3.0-only
# Gitbox binaries, integration tests and optional reference comparison.

GITBOX_SOURCES := $(wildcard ports/gitbox/*.rv)
.PHONY: gitbox check-gitbox
gitbox: build/gitbox build/gitbox-gtk
build/gitbox-gtk: $(wildcard ports/gitbox/gui/*.rv) ports/gitbox/desktop_shared.rv build/rustv1 build/sdk.version
	build/rustv1 build $(wildcard ports/gitbox/gui/*.rv) ports/gitbox/desktop_shared.rv -o $@
build/gitbox: $(GITBOX_SOURCES) build/rustv1 build/sdk.version
	build/rustv1 build $(GITBOX_SOURCES) -o $@

GITBOX_EXPORT_SOURCES := $(addprefix ports/gitbox/,archive.rv archive_policy.rv dataset.rv document_failure.rv \
    imported_export.rv research.rv training_text.rv filtered_receipt.rv)
build/gitbox-research-export: ports/gitbox/examples/research_export.rv $(GITBOX_EXPORT_SOURCES) build/rustv1 \
    build/sdk.version
	build/rustv1 build $< $(GITBOX_EXPORT_SOURCES) -o $@

# Prebuilt workers can be used by standalone Rust clients without a RustV compiler.
# Compare the client root and the three interfaces shared with the storage SDK.
build/gitbox_client.rs: ports/gitbox/compat/client.rv build/rustv-import $(GENERATOR_RULES)
	$(call emit_source,"build/rustv-import" --project lower $<,,,stdout)

GITBOX_DIGEST_SOURCES := core/hash/digest_blocks.rv core/hash/sha1.rv core/hash/sha256.rv
build/gitbox_digests.rs: $(GITBOX_DIGEST_SOURCES) build/rustv0 $(GENERATOR_RULES)
	$(call emit_source,build/rustv0 emit-sync $(GITBOX_DIGEST_SOURCES))

# The bootstrap is only needed to enter a Rust consumer's Cargo build. SDK
# assembly already has a seed and a native builder, so it can use them directly.
build/gitbox_seed.rs: ports/gitbox/compat/seed.rv build/rustv-native $(GENERATOR_RULES)
	$(call emit_source,build/rustv-native $<,,,stdout)

build/gitbox-client: build/gitbox_seed.rs bootstrap/gitbox.rs build/toolchain.id mk/gitbox.mk
	cmp $< bootstrap/gitbox.rs
	$(call compile_staged,rustc --edition=2024 -Dwarnings $<)

.PHONY: gitbox-client check-gitbox-storage-sources
GITBOX_CLIENT_OUT ?= build/gitbox-compat
gitbox-client: build/gitbox-client build/rustv0 build/rustv-native
	build/gitbox-client --export build/rustv0 build/rustv-native "$(GITBOX_CLIENT_OUT)"

check-gitbox-storage-sources: $(GITBOX_HOST_RS) build/gitbox_storage.rs build/gitbox_client.rs \
    build/gitbox_digests.rs build/gitbox-client temporary-sources
	@set -eu; tmp=$$(mktemp -d build/.gitbox-client.XXXXXXXX); \
	trap 'rm -rf "$$tmp"' EXIT; trap 'exit 1' HUP INT TERM; \
	build/gitbox-client --export build/rustv0 build/rustv-native "$$tmp/client"; \
	cmp build/gitbox_digests.rs "$$tmp/client/src/digests.rs"; \
	cmp build/gitbox_client.rs "$$tmp/client/src/lib.rs"; \
	for src in build/file_identity.rs $(TEMP_HOST) build/rustv_temp_tests.rs; do \
		cmp "$$src" "$$tmp/client/src/$${src##*/}"; \
	done; \
	for module in $(GITBOX_CLIENT_MODULES); do \
		cmp build/gitbox_host_$$module.rs "$$tmp/client/src/$$module.rs"; \
	done; \
	for src in ports/gitbox/compat/seed.rv ports/gitbox/compat/build.rv ports/gitbox/compat/src/*.rv ports/gitbox/compat/tests/*.rv; do \
		rel=$${src#ports/gitbox/compat/}; output="$$tmp/client/$${rel%.rv}.rs"; \
		if test "$$rel" = seed.rv; then output=bootstrap/gitbox.rs; fi; \
		build/rustv-import --project lower "$$src" > "$$tmp/lowered.rs"; \
		cmp "$$tmp/lowered.rs" "$$output"; \
	done

check-gitbox: gitbox build/gitbox-research-export check-gitbox-storage-sources
	python3 tests/stages/archive_writer.py
	python3 tests/sdk/git_fetch_update.py build/rustv1
	python3 tests/gitbox/gitbox_export_api.py build/gitbox-research-export
	python3 tests/gitbox/gitbox.py build/gitbox
	python3 tests/gitbox/gitbox_cli.py build/gitbox
	python3 tests/gitbox/gitbox_pagination.py build/gitbox
	python3 tests/gitbox/gitbox_admin.py build/gitbox
	python3 tests/gitbox/gitbox_discovery.py build/gitbox
	python3 tests/gitbox/gitbox_metadata.py build/gitbox
	python3 tests/gitbox/gitbox_dataset.py build/gitbox
	python3 tests/gitbox/gitbox_binary.py build/gitbox
	python3 tests/gitbox/gitbox_receipts.py build/gitbox
	python3 tests/gitbox/git_export.py build/rustv1
	python3 tests/gitbox/gitbox_retirement.py build/gitbox
	python3 tests/gitbox/gitbox_prune.py build/gitbox
	python3 tests/gitbox/gitbox_shard_recovery.py build/gitbox
	python3 tests/gitbox/gitbox_head_probe.py build/gitbox
	python3 tests/gitbox/gitbox_resume.py build/gitbox
	python3 tests/gitbox/gitbox_sync.py build/gitbox

MCP_TESTS := $(sort $(wildcard tests/gitbox/mcp/gitbox_mcp_*.py))
.PHONY: check-gitbox-mcp
check-gitbox-mcp: gitbox build/rustv2 $(if $(RUSTV_SDK),,build/rustv-linux-full-sdk.tar.gz)
	$(if $(MCP_TESTS),,$(error No Gitbox MCP suites under tests/gitbox/mcp/))
	@set -eu; sdk="$${RUSTV_SDK:-}"; \
	if [ -z "$$sdk" ]; then \
	    sdk=$$(mktemp -d); trap 'rm -rf "$$sdk"' EXIT; \
	    tar -xzf build/rustv-linux-full-sdk.tar.gz -C "$$sdk" engines; \
	fi; \
	python3 tests/gitbox/git_history.py build/rustv2 "$$sdk"; \
	for suite in $(MCP_TESTS); do RUSTV_SDK="$$sdk" python3 "$$suite" build/gitbox; done

check: check-gitbox check-gitbox-mcp

GITBOX_REFERENCE_CHECKOUT ?= build/gitbox-validation/main-ff387de
GITBOX_REFERENCE_CLI ?= $(GITBOX_REFERENCE_CHECKOUT)/target/debug/gitbox
GITBOX_PARITY_CLI ?= build/gitbox
GITBOX_PARITY_REQUIRE ?= all
GITBOX_PARITY_PORT ?= 41837
.PHONY: check-gitbox-parity
ifeq ($(GITBOX_PARITY_CLI),build/gitbox)
check-gitbox-parity: build/gitbox
endif
check-gitbox-parity:
	@test -x "$(GITBOX_REFERENCE_CLI)" || { echo "Set GITBOX_REFERENCE_CLI to the reference executable" >&2; exit 1; }
	@test -x "$(GITBOX_PARITY_CLI)" || { echo "Missing RustV executable: $(GITBOX_PARITY_CLI)" >&2; exit 1; }
	@mkdir -p build/gitbox-validation
	@if [ "$(GITBOX_PARITY_REQUIRE)" != "executable" ]; then \
	    GITBOX_REFERENCE_CLI="$(GITBOX_REFERENCE_CLI)" python3 tests/gitbox/gitbox_cli.py "$(GITBOX_PARITY_CLI)" build/gitbox-validation/help-comparison.json && \
	    GITBOX_REFERENCE_CLI="$(GITBOX_REFERENCE_CLI)" python3 tests/gitbox/gitbox_pagination.py "$(GITBOX_PARITY_CLI)" && \
	    GITBOX_REFERENCE_CLI="$(GITBOX_REFERENCE_CLI)" python3 tests/gitbox/gitbox_head_probe.py "$(GITBOX_PARITY_CLI)" && \
	    GITBOX_REFERENCE_CLI="$(GITBOX_REFERENCE_CLI)" python3 tests/gitbox/gitbox_prune.py "$(GITBOX_PARITY_CLI)" && \
	    GITBOX_REFERENCE_CLI="$(GITBOX_REFERENCE_CLI)" python3 tests/gitbox/gitbox_receipts.py "$(GITBOX_PARITY_CLI)" && \
	    GITBOX_REFERENCE_CLI="$(GITBOX_REFERENCE_CLI)" python3 tests/gitbox/gitbox_retirement.py "$(GITBOX_PARITY_CLI)" && \
	    GITBOX_REFERENCE_CLI="$(GITBOX_REFERENCE_CLI)" python3 tests/gitbox/gitbox_shard_recovery.py "$(GITBOX_PARITY_CLI)" && \
	    GITBOX_REFERENCE_CLI="$(GITBOX_REFERENCE_CLI)" python3 tests/gitbox/gitbox_resume.py "$(GITBOX_PARITY_CLI)"; \
	fi
	@status=0; for scenario in fresh reuse migration compressed sharded sharded-reuse sharded-migration research-filtered; do \
		python3 tools/gitbox_parity.py "$(GITBOX_REFERENCE_CHECKOUT)" "$(GITBOX_REFERENCE_CLI)" "$(GITBOX_PARITY_CLI)" \
		    --port "$(GITBOX_PARITY_PORT)" --scenario "$$scenario" --require "$(GITBOX_PARITY_REQUIRE)" \
		    > "build/gitbox-validation/$$scenario.json" || status=1; \
	done; exit $$status
