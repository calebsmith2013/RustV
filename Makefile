# SPDX-License-Identifier: GPL-3.0-only
# RustV build entry points. See mk/README.md for the rule groups.

.PHONY: bootstrap compiler sdk bench check-bootstrap FORCE
.DEFAULT_GOAL := bootstrap

SDK_HELPERS := build/cargo_build.py build/native_pack.py build/native_pack.rv build/native_libraries.py build/native_test.rv

# List the rules that affect generated source timestamps. Editing a test
# recipe leaves the compiler and library artifacts alone.
GENERATOR_RULES := Makefile mk/inputs.mk mk/compiler.mk mk/library.mk

include mk/inputs.mk
include mk/compiler.mk
include mk/embedded.mk
include mk/library.mk
include mk/standalone.mk
include mk/playground.mk
include mk/docs.mk

bootstrap: build/rustv0 build/rustv-import build/sdk.version $(SDK_HELPERS)
compiler: build/rustv build/rustv-import build/sdk.version $(SDK_HELPERS)

.PHONY: sdk-service-clients check-service-clients
sdk-service-clients: compiler
	python3 tools/build_service_clients.py

check-service-clients: sdk-service-clients
	build/clients-sdk/rustv1 check --fast tests/programs/service_clients/clients.rv
	build/clients-sdk/rustv1 build --sdk-only tests/programs/service_clients/clients.rv -o build/check-clients
	build/check-clients
	python3 tests/sdk/service_clients.py
	python3 tools/contract_services.py --report build/service-clients/coverage.json

sdk: compiler compiler-arduino compiler-os build/sdk-deps.list
	tar -C build -czf build/rustv-sdk.tar.gz rustv rustv1 rustv-import rustv-arduino rustv-os sdk.version $(notdir $(SDK_HELPERS)) $(SDK_LIBS) -T build/sdk-deps.list -C .. VERSION LICENSE README.md $(SDK_GUIDES) $(GITBOX_PORT_FILES)

bench: compiler
	python3 tools/bench.py

.PHONY: bench-native bench-updates bench-startup
bench-native: compiler
	python3 tools/bench_native.py

bench-updates: compiler
	python3 tools/bench_native.py --updates

bench-startup: compiler
	python3 tools/bench_native.py --startup

.PHONY: bench-frontend
bench-frontend: build/rustv2
	python3 tools/bench_frontend.py

.PHONY: check check-examples
check: check-bootstrap check-language check-contracts check-examples check-standard check-interop check-ports
ifeq ($(shell uname -s),Linux)
check: check-system
endif

include mk/check/bootstrap.mk
include mk/check/contracts.mk
include mk/check/suites.mk
include mk/check/standard.mk

include mk/gitbox.mk
include mk/linux.mk
include mk/lantern.mk
include mk/platform_http.mk
include mk/winldap.mk
include mk/windows.mk
