# SPDX-License-Identifier: GPL-3.0-only
# Source build for native Windows and Android clients. Reuse the standard Unicode and
# URL translations without linking the asynchronous SDK or Cargo packages.
WINHTTP_IMPORT ?= build/rustv-import
PLATFORM_HTTP_IMPORT ?= $(WINHTTP_IMPORT)
WINHTTP_BACKEND ?= rustc
WINHTTP_RUNNER ?= wine
WINHTTP_LINKER ?= x86_64-w64-mingw32-gcc
WINHTTP_FLAGS := --edition=2024 --crate-name rustv_winhttp -D warnings
WINHTTP_TARGET = --target=x86_64-pc-windows-gnu -Clinker=$(WINHTTP_LINKER)
PLATFORM_HTTP_INPUTS := build/platform_http/lib.rs build/unicode_text.rs build/url_scope.rs mk/platform_http.mk

.PHONY: compiler-winhttp check-winhttp-host check-winhttp
build/platform_http/lib.rs build/platform_http/checks.rs build/platform_http/build.rs: build/platform_http/%.rs: stdlib/platform_http/%.rv
build/platform_http/winhttp.rs build/platform_http/example.rs: build/platform_http/%.rs: stdlib/windows/%.rv
build/platform_http/android.rs build/platform_http/jni.rs build/platform_http/frame.rs build/platform_http/jvm_checks.rs: build/platform_http/%.rs: stdlib/android/%.rv
PLATFORM_HTTP_SOURCES := $(addprefix build/platform_http/,lib.rs checks.rs build.rs winhttp.rs example.rs android.rs jni.rs frame.rs jvm_checks.rs)
$(PLATFORM_HTTP_SOURCES): $(PLATFORM_HTTP_IMPORT) mk/platform_http.mk $(GENERATOR_RULES)
	@mkdir -p $(@D)
	$(call emit_source,"$(PLATFORM_HTTP_IMPORT)" --project lower $(filter %.rv,$^),,,stdout)

# Keep toolchain overrides and target files out of the normal SDK. Always
# ask the selected backend to link its own copy when switching compilers.
compiler-winhttp: $(PLATFORM_HTTP_INPUTS) build/platform_http/winhttp.rs
	@mkdir -p build/windows
	RUSTV_CORE_DIR="$(abspath build)" "$(WINHTTP_BACKEND)" $(WINHTTP_FLAGS) $(WINHTTP_TARGET) \
		--crate-type=rlib -Copt-level=2 -Coverflow-checks=yes $< -o build/windows/librustv_winhttp.rlib

check-winhttp-host: $(PLATFORM_HTTP_INPUTS) build/platform_http/checks.rs build/platform_http/winhttp.rs
	@mkdir -p build/windows
	RUSTV_CORE_DIR="$(abspath build)" "$(WINHTTP_BACKEND)" $(WINHTTP_FLAGS) \
		--test $< -o build/windows/host-tests
	build/windows/host-tests

check-winhttp: check-winhttp-host compiler-winhttp build/platform_http/example.rs
	"$(WINHTTP_BACKEND)" --edition=2024 $(WINHTTP_TARGET) -D warnings \
		--extern rustv_winhttp=build/windows/librustv_winhttp.rlib build/platform_http/example.rs -o build/windows/status.exe
	RUSTV_CORE_DIR="$(abspath build)" "$(WINHTTP_BACKEND)" $(WINHTTP_FLAGS) $(WINHTTP_TARGET) \
		--test build/platform_http/lib.rs -o build/windows/winhttp-tests.exe
	$(WINHTTP_RUNNER) build/windows/winhttp-tests.exe --test-threads=1

# Run the same HTTP fixtures through the local JVM, using real Java
# streams and checked JNI calls. Only this host test needs a JDK.
ANDROID_HTTP_BACKEND ?= rustc
ANDROID_HTTP_TARGET ?= aarch64-linux-android
ANDROID_HTTP_JAVAC = $(realpath $(shell command -v javac))
ANDROID_HTTP_JDK = $(if $(JAVA_HOME),$(JAVA_HOME),$(patsubst %/bin/javac,%,$(ANDROID_HTTP_JAVAC)))
ANDROID_HTTP_JVM ?= $(ANDROID_HTTP_JDK)/lib/server
ANDROID_HTTP_FLAGS := --edition=2024 --crate-name rustv_android_http -D warnings
ANDROID_HTTP_INPUTS := $(PLATFORM_HTTP_INPUTS) build/platform_http/android.rs build/platform_http/jni.rs build/platform_http/frame.rs

.PHONY: check-android-http-host compiler-android-http
check-android-http-host: $(ANDROID_HTTP_INPUTS) build/platform_http/checks.rs build/platform_http/jvm_checks.rs
	@mkdir -p build/android
	@test -f "$(ANDROID_HTTP_JVM)/libjvm.so" || { echo "Set JAVA_HOME to a Linux JDK with lib/server/libjvm.so" >&2; exit 1; }
	RUSTV_CORE_DIR="$(abspath build)" "$(ANDROID_HTTP_BACKEND)" $(ANDROID_HTTP_FLAGS) \
		--cfg rustv_test_jni --test $< -L "$(ANDROID_HTTP_JVM)" -o build/android/jvm-tests
	LD_LIBRARY_PATH="$(ANDROID_HTTP_JVM)$${LD_LIBRARY_PATH:+:$$LD_LIBRARY_PATH}" \
		build/android/jvm-tests --test-threads=1

compiler-android-http: $(ANDROID_HTTP_INPUTS)
	@case "$(ANDROID_HTTP_TARGET)" in aarch64-linux-android|x86_64-linux-android) ;; \
		*) echo "Choose aarch64-linux-android or x86_64-linux-android" >&2; exit 1;; esac
	@mkdir -p build/android/$(ANDROID_HTTP_TARGET)
	RUSTV_CORE_DIR="$(abspath build)" "$(ANDROID_HTTP_BACKEND)" $(ANDROID_HTTP_FLAGS) \
		--target=$(ANDROID_HTTP_TARGET) --crate-type=rlib -Copt-level=2 -Coverflow-checks=yes \
		$< -o build/android/$(ANDROID_HTTP_TARGET)/librustv_android_http.rlib

.PHONY: check-winhttp-contracts
check-winhttp-contracts: check-winhttp-host build/rustv2
	python3 tools/contract_winhttp.py --stage 2 --backend "$(WINHTTP_BACKEND)" --runner "$(WINHTTP_RUNNER)" \
		$(WINHTTP_CONTRACT_FLAGS) $(if $(WINHTTP_REPORT),--report "$(WINHTTP_REPORT)")

.PHONY: check-android-http-contracts
check-android-http-contracts: build/rustv2
	ANDROID_HTTP_JVM="$(ANDROID_HTTP_JVM)" python3 tools/contract_winhttp.py --stage 2 --mode jvm \
		--backend "$(ANDROID_HTTP_BACKEND)" $(ANDROID_HTTP_CONTRACT_FLAGS) \
		$(if $(ANDROID_HTTP_REPORT),--report "$(ANDROID_HTTP_REPORT)")
