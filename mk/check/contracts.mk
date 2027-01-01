# SPDX-License-Identifier: GPL-3.0-only
# RustV contract runner and Test Lab.

.PHONY: check-contracts test-lab
build/contracts/test-lab: $(wildcard tools/test_lab/*.rv) build/rustv1 build/sdk.version
	mkdir -p build/contracts
	build/rustv1 build tools/test_lab/*.rv -o $@

test-lab: compiler build/rustv2 build/contracts/test-lab
	build/contracts/test-lab

check-contracts: compiler build/rustv2 build/contracts/test-lab
ifneq ($(filter --require-all,$(CONTRACT_FLAGS)),)
	build/contracts/test-lab --verify-catalog
endif
	rustc --edition=2021 --test bootstrap/compiler.rs -o build/contracts/compiler-seed
	build/contracts/compiler-seed
	python3 tests/contract_runner.py
	build/rustv1 test tools/test_lab/model.rv tools/test_lab/directory.rv tools/test_lab/evidence.rv tools/test_lab/verify.rv tools/test_lab/domains.rv tools/test_lab/source_totals.rv tests/programs/runtime/test_lab_index.rv
	python3 tests/test_lab.py
	@set -eu; work=$$(mktemp -d build/contracts/.check-XXXXXXXX); \
	trap 'rm -f "$$work/result.json"; rmdir "$$work"' EXIT; \
	status=0; python3 tools/contracts.py --stage 2 --strict --timeout 420 $(CONTRACT_FLAGS) --report "$$work/result.json" || status=$$?; \
	if test -s "$$work/result.json"; then build/contracts/test-lab --export "$$work/result.json"; fi; \
	if test "$$status" -eq 0 && test -n "$(filter --require-all,$(CONTRACT_FLAGS))"; then \
		build/contracts/test-lab $(if $(filter 1,$(CONTRACT_RELEASE)),--verify-release,--verify-full) "$$work/result.json"; \
	fi; \
	exit "$$status"

# The combined run verifies both reports against the staged source kit,
# compiler stage, input streams and hit inventories.
.PHONY: check-release-contracts
check-release-contracts: build/rustv2
	@set -eu; mkdir -p build/contracts; work=$$(mktemp -d build/contracts/.platform-XXXXXXXX); \
	trap 'rm -f "$$work/winhttp.json" "$$work/android.json"; rmdir "$$work"' EXIT; \
	$(MAKE) --no-print-directory check-winhttp-contracts WINHTTP_REPORT="$$work/winhttp.json"; \
	$(MAKE) --no-print-directory check-android-http-contracts ANDROID_HTTP_REPORT="$$work/android.json"; \
	$(MAKE) --no-print-directory check-contracts CONTRACT_RELEASE=1 \
		CONTRACT_FLAGS="$(CONTRACT_FLAGS) --require-all --sdk-coverage --winhttp-report $$work/winhttp.json --android-http-report $$work/android.json"

.PHONY: check-winldap-host-coverage check-winldap-coverage
check-winldap-host-coverage: build/rustv0 build/rustv-native
	python3 tools/contract_winldap.py --backend "$(WINLDAP_BACKEND)" --report build/winldap-host-coverage.json

check-winldap-coverage: build/rustv0 build/rustv-native
	python3 tools/contract_winldap.py --backend "$(WINLDAP_BACKEND)" --win64 \
		--linker "$(WINLDAP_LINKER)" --runner "$(WINLDAP_RUNNER)" --report build/winldap-coverage.json
