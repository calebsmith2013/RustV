#!/bin/sh
# SPDX-License-Identifier: GPL-3.0-only
# Install the native portable SDK, Rust toolchain and offline manual.
set -eu

fail() {
    printf 'RustV installation failed. %s\n' "$*" >&2
    exit 1
}

check_rustv_kit() {
    [ -x "$1/rustv1" ] && [ -f "$1/site/index.html" ] &&
        [ "$("$1/rustv1" --version)" = "rustv $version" ] &&
        "$1/toolchain/rust/bin/rustc" --version >/dev/null &&
        "$1/toolchain/rust/bin/cargo" --version >/dev/null
}

install_lantern() {
    [ "$lantern" = yes ] || return 0
    if [ -n "$source_dir" ]; then
        "$1/rustv1" sdk add lantern --from "$source_dir"
    else
        "$1/rustv1" sdk add lantern
    fi
}

add_profile_line() {
    if ! grep -Fqx "$1" "$profile" 2>/dev/null; then
        printf '\n# RustV\n%s\n' "$1" >> "$profile"
    fi
}

install_rustv() {
    version=0.0.9
    release=
    prefix="$HOME/.local"
    source_dir=
    update_path=yes
    lantern=no
    while [ "$#" -gt 0 ]; do
        case "$1" in
            --from) [ "$#" -gt 1 ] || fail 'Expected --from DIRECTORY.'
                    source_dir=$2; shift 2 ;;
            --release) [ "$#" -gt 1 ] || fail 'Expected --release VERSION.'
                       release=$2; shift 2 ;;
            --prefix) [ "$#" -gt 1 ] || fail 'Expected --prefix DIRECTORY.'
                      prefix=$2; update_path=no; shift 2 ;;
            --lantern) lantern=yes; shift ;;
            --no-path) update_path=no; shift ;;
            -h|--help) printf '%s\n' 'Usage: sh install.sh [--release VERSION] [--from DIRECTORY] [--prefix DIRECTORY] [--no-path] [--lantern]'; return ;;
            *) fail "Unknown argument $1." ;;
        esac
    done
    if [ -n "$release" ]; then
        case "$release" in *[!0-9.dev-]*) fail 'Invalid release version.' ;; esac
        printf '%s\n' "$release" | grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+(-dev)?$' || fail 'Invalid release version.'
        version=$release
    fi
    base="https://github.com/ktheindifferent/RustV/releases/download/v$version"
    case "$prefix" in /*) ;; *) fail 'Choose an absolute installation prefix.' ;; esac
    case "$(uname -s)" in
        Linux) os=linux ;;
        Darwin) os=macos ;;
        *) fail 'The prebuilt Unix SDKs support Linux and macOS.' ;;
    esac
    case "$(uname -m)" in
        x86_64|amd64) arch=x86_64 ;;
        aarch64|arm64) arch=arm64 ;;
        *) fail 'Choose an x86-64 or ARM64 machine.' ;;
    esac
    asset="rustv-$os-$arch-portable-sdk.tar.gz"
    parent="$prefix/share/rustv"
    target="$parent/$version-$os-$arch"
    bin="$prefix/bin"
    mkdir -p "$parent" "$bin"
    for link in "$bin/rustv1" "$bin/rustv"; do
        if [ -L "$link" ]; then
            case "$(readlink "$link")" in
                "$parent"/*/rustv1) ;;
                *) fail "An unrelated link already exists at $link." ;;
            esac
        elif [ -e "$link" ]; then
            fail "A file already exists at $link. Use --prefix to choose another location."
        fi
    done
    if [ -e "$target" ] || [ -L "$target" ]; then
        if [ -L "$target" ] || [ ! -f "$target/.rustv-install" ] ||
            [ "$(cat "$target/.rustv-install")" != "$asset" ] ||
            ! check_rustv_kit "$target"; then
            fail "Check the existing directory $target before installing."
        fi
        install_lantern "$target"
    else
        # Keep the old SDK and the active link intact on download or validation errors.
        work=$(mktemp -d "$parent/.install.XXXXXXXX")
        trap 'rm -rf "$work"' EXIT
        trap 'exit 1' HUP INT TERM
        printf 'Getting %s\n' "$asset"
        for file in SHA256SUMS "$asset"; do
            if [ -n "$source_dir" ]; then
                cp "$source_dir/$file" "$work/$file"
            else
                curl -q --proto '=https' --proto-redir '=https' --tlsv1.2 -fsSL --retry 3 \
                    "$base/$file" -o "$work/$file"
            fi
        done
        expected=$(awk -v file="$asset" '$2 == file { print $1 }' "$work/SHA256SUMS")
        [ "${#expected}" -eq 64 ] || fail "Missing or ambiguous checksum for $asset."
        if command -v sha256sum >/dev/null 2>&1; then
            actual=$(sha256sum < "$work/$asset")
        else
            actual=$(shasum -a 256 < "$work/$asset")
        fi
        [ "${actual%% *}" = "$expected" ] || fail "Checksum mismatch for $asset."
        mkdir "$work/kit"
        (unset TAR_OPTIONS; tar -xzf "$work/$asset" -C "$work/kit")
        if ! check_rustv_kit "$work/kit"; then
            fail 'The extracted SDK is incomplete or has the wrong version.'
        fi
        printf '%s\n' "$asset" > "$work/kit/.rustv-install"
        install_lantern "$work/kit"
        if [ -e "$target" ] || [ -L "$target" ]; then fail "Another installation created $target."; fi
        mv "$work/kit" "$target"
    fi
    ln -sfn "$target/rustv1" "$bin/rustv1"
    ln -sfn "$target/rustv1" "$bin/rustv"
    printf 'Installed RustV %s in %s\n' "$version" "$target"
    printf 'Open %s/site/index.html to try Lantern offline.\n' "$target"
    case "${SHELL:-}" in
        zsh|*/zsh) profile="$HOME/.zshrc" ;;
        bash|*/bash) profile="$HOME/.bashrc" ;;
        *) profile="$HOME/.profile" ;;
    esac
    case ":$PATH:" in
        *":$bin:"*) ;;
        *) if [ "$update_path" = yes ]; then
               # Expand HOME and PATH in the user's next shell.
               # shellcheck disable=SC2016
               add_profile_line 'export PATH="$HOME/.local/bin:$PATH"'
               printf 'Added %s to PATH in %s. Open a new terminal.\n' "$bin" "$profile"
           else
               printf 'Add %s to PATH to run rustv1 from any directory.\n' "$bin"
           fi ;;
    esac
    # Preserve any working tools. A broken rustup proxy needs the bundled
    # directory first, while a missing command can use a fallback at the end.
    rust_path=none
    for tool in rustc cargo; do
        if ! command -v "$tool" >/dev/null 2>&1; then
            if [ "$rust_path" = none ]; then rust_path=last; fi
        elif ! "$tool" --version >/dev/null 2>&1; then
            rust_path=first
        fi
    done
    rust_bin="$target/toolchain/rust/bin"
    if [ "$rust_path" = none ]; then
        printf '%s\n' 'Using your existing rustc and Cargo.'
    elif [ "$update_path" = no ]; then
        printf 'Add %s to PATH to use the included rustc and Cargo.\n' "$rust_bin"
    else
        rust_dir="\$HOME/.local/share/rustv/$version-$os-$arch/toolchain/rust/bin"
        if [ "$rust_path" = first ]; then
            add_profile_line "export PATH=\"$rust_dir:\$PATH\""
        else
            add_profile_line "export PATH=\"\$PATH:$rust_dir\""
        fi
        printf 'Enabled the included rustc and Cargo in %s. Open a new terminal.\n' "$profile"
    fi
    if ! command -v cc >/dev/null 2>&1; then
        printf '%s\n' 'Install a C linker for native builds. The browser playground is ready to use.'
    fi
    "$bin/rustv" --version
}

# A partial download must not start an installation.
install_rustv "$@"
