# SPDX-License-Identifier: GPL-3.0-only
# Studio is an ordinary RustV module with a native RustV desktop adapter.
# CLI-only builds stay independent of desktop libraries.
IDE_SOURCES := $(sort $(wildcard tools/ide/*.rv))
IDE_ADAPTER := $(sort $(wildcard tools/ide/linux/*.rv))
IDE_ASSETS := tools/ide/studio.css tools/ide/studio.xml tools/ide/rustv.lang tools/ide/form.lang tools/ide/rustv-studio.svg
IDE_LOGIC := $(addprefix tools/ide/,project.rv new_source.rv symbols.rv reviews.rv callouts.rv assistant.rv proposals.rv protocol.rv problems.rv lint.rv mcp.rv locator.rv activity.rv worklog.rv context.rv alignment.rv outbox.rv request_changes.rv replies.rv blocks.rv navigation.rv designer.rv form_layout.rv form_trial.rv search.rv replacements.rv restore.rv gallery.rv themes.rv preferences.rv settings_fields.rv shells.rv prompts.rv arguments.rv launch.rv reconcile.rv lines.rv workspace_edits.rv links.rv)
IDE_TESTS := $(sort $(wildcard tests/programs/ide/*.rv))

.PHONY: ide stage-ide stage-mcp check-ide
ide: developer-lantern
	$(MAKE) stage-ide STUDIO_KIT=$(DEVELOPER_GAME)

# Keep the order in sync with SERVER in bootstrap/project_tools.rs.
# This optional worker needs neither GTK nor a project directory.
MCP_SOURCES := tools/project/files.rv tools/project/mcp.rv tools/project/rpc.rv
stage-mcp: VERSION $(MCP_SOURCES)
	@set -eu; kit="$(STUDIO_KIT)"; \
	test -n "$$kit" && test -x "$$kit/rustv1" || { echo 'Set STUDIO_KIT to a built Linux SDK.' >&2; exit 1; }; \
	mkdir -p build; work=$$(mktemp -d build/.mcp.XXXXXXXX); \
	trap 'rm -rf "$$work"' EXIT; trap 'exit 1' HUP INT TERM; \
	"$$kit/rustv1" build --sdk-only -O $(MCP_SOURCES) -o "$$work/rustv-mcp"; \
	cat VERSION $(MCP_SOURCES) >"$$work/inputs"; \
	sha256sum "$$work/inputs" "$$work/rustv-mcp" >"$$work/digest"; \
	cut -d ' ' -f1 "$$work/digest" >"$$work/rustv-mcp.sha256"; \
	wc -c <"$$work/rustv-mcp" >>"$$work/rustv-mcp.sha256"; \
	mv -f "$$work/rustv-mcp" "$$kit/rustv-mcp"; \
	mv -f "$$work/rustv-mcp.sha256" "$$kit/rustv-mcp.sha256"

# Use the selected kit for both steps so the generated host is always
# linked to the matching libraries. Avoid a shared application.rs when
# the portable and developer packaging targets run concurrently.
stage-ide: stage-mcp $(IDE_SOURCES) $(IDE_ADAPTER) $(IDE_ASSETS)
	@set -eu; kit="$(STUDIO_KIT)"; \
	test -n "$$kit" && test -x "$$kit/rustv1" || { echo 'Set STUDIO_KIT to a built Linux SDK.' >&2; exit 1; }; \
	mkdir -p build; work=$$(mktemp -d build/.studio.XXXXXXXX); \
	trap 'rm -rf "$$work"' EXIT; trap 'exit 1' HUP INT TERM; \
	"$$kit/rustv1" emit-module $(IDE_SOURCES) -o "$$work/application.rs"; \
	RUSTV_IDE_MODULE="$$PWD/$$work/application.rs" "$$kit/rustv1" build -O --native-host tools/ide/linux -o "$$work/rustv-ide"; \
	"$$work/rustv-ide" --help; \
	mv -f "$$work/rustv-ide" "$$kit/rustv-ide"; \
	"$$kit/rustv1" ide --help

check-ide: ide
	@mkdir -p build/studio
	$(KIT_COMPILER) check --fast --lib $(IDE_SOURCES)
	$(KIT_COMPILER) test $(IDE_LOGIC) $(IDE_TESTS)
	$(KIT_COMPILER) emit-module $(IDE_SOURCES) -o build/studio/application.rs
	RUSTV_IDE_MODULE="$(abspath build/studio/application.rs)" $(KIT_COMPILER) build --native-host tools/ide/linux --test -o build/studio/adapter-tests
	build/studio/adapter-tests

# Exercise a private display with the production controls and event handlers.
# Only the entry point changes. The installed binary has no test mode.
# Unoptimized nested UI scenarios can retain several Studio values per
# call. Allow room on the test process stack without changing the kit.
IDE_DESKTOP := $(filter-out tools/ide/entry.rv,$(IDE_SOURCES)) tests/programs/ide/desktop/main.rv
.PHONY: check-ide-desktop
check-ide-desktop: check-ide
	$(KIT_COMPILER) emit-module $(IDE_DESKTOP) -o build/studio/desktop.rs
	RUSTV_IDE_MODULE="$(abspath build/studio/desktop.rs)" $(KIT_COMPILER) build --native-host tools/ide/linux -o build/studio/desktop-tests
	@set -e; stack=$$(ulimit -Ss); \
	if test "$$stack" != unlimited && test "$$stack" -lt 32768; then ulimit -Ss 32768; fi; \
	RUSTV_IDE_COMPILER="$(abspath $(KIT_COMPILER))" RUSTV_IDE_AGENT="$(abspath build/studio/desktop-tests)" \
	    GDK_BACKEND=x11 SDL_AUDIO_DRIVER=dummy \
	    GIO_USE_VFS=local GSETTINGS_BACKEND=memory NO_AT_BRIDGE=1 DBUS_SESSION_BUS_ADDRESS=disabled: \
	    xvfb-run -a -s '-screen 0 1600x1000x24 -nolisten tcp -noreset' build/studio/desktop-tests
