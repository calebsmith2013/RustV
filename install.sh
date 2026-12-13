#!/bin/sh
# SPDX-License-Identifier: GPL-3.0-only
# Install the native portable SDK with its matching backend and offline manual.
set -eu

fail() {
    printf 'RustV installation failed. %s\n' "$*" >&2
    exit 1
}

install_rustv() {
    version=0.0.2
    base="https://github.com/ktheindifferent/RustV/releases/download/v$version"
    prefix="$HOME/.local"
    source_dir=
    update_path=yes
    while [ "$#" -gt 0 ]; do
        case "$1" in
            --from) [ "$#" -gt 1 ] || fail 'Expected --from DIRECTORY.'
                    source_dir=$2; shift 2 ;;
            --prefix) [ "$#" -gt 1 ] || fail 'Expected --prefix DIRECTORY.'
                      prefix=$2; update_path=no; shift 2 ;;
            --no-path) update_path=no; shift ;;
            -h|--help) printf '%s\n' 'Usage: sh install.sh [--from DIRECTORY] [--prefix DIRECTORY] [--no-path]'; return ;;
            *) fail "Unknown argument $1." ;;
        esac
    done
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
    link="$bin/rustv1"
    mkdir -p "$parent" "$bin"
    if [ -L "$link" ]; then
        case "$(readlink "$link")" in
            "$parent"/*/rustv1) ;;
            *) fail "An unrelated link already exists at $link." ;;
        esac
    elif [ -e "$link" ]; then
        fail "A file already exists at $link. Use --prefix to choose another location."
    fi
    if [ -e "$target" ] || [ -L "$target" ]; then
        if [ -L "$target" ] || [ ! -f "$target/.rustv-install" ] ||
            [ "$(cat "$target/.rustv-install")" != "$asset" ] ||
            [ ! -x "$target/rustv1" ] || [ ! -x "$target/toolchain/rust/bin/rustc" ] ||
            [ ! -f "$target/site/index.html" ] ||
            [ "$("$target/rustv1" --version)" != "rustv $version" ]; then
            fail "Check the existing directory $target before installing."
        fi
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
                curl --proto '=https' --proto-redir '=https' --tlsv1.2 -fsSL --retry 3 \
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
        tar -xzf "$work/$asset" -C "$work/kit"
        if [ ! -x "$work/kit/rustv1" ] || [ ! -x "$work/kit/toolchain/rust/bin/rustc" ] ||
            [ ! -f "$work/kit/site/index.html" ] ||
            [ "$("$work/kit/rustv1" --version)" != "rustv $version" ]; then
            fail 'The extracted SDK is incomplete or has the wrong version.'
        fi
        printf '%s\n' "$asset" > "$work/kit/.rustv-install"
        if [ -e "$target" ] || [ -L "$target" ]; then fail "Another installation created $target."; fi
        mv "$work/kit" "$target"
    fi
    ln -sfn "$target/rustv1" "$link"
    printf 'Installed RustV %s in %s\n' "$version" "$target"
    printf 'Open %s/site/index.html to try Lantern offline.\n' "$target"
    case ":$PATH:" in
        *":$bin:"*) ;;
        *)
            if [ "$update_path" = yes ]; then
                case "${SHELL:-}" in
                    zsh|*/zsh) profile="$HOME/.zshrc" ;;
                    bash|*/bash) profile="$HOME/.bashrc" ;;
                    *) profile="$HOME/.profile" ;;
                esac
                # Expand HOME and PATH in each new login shell.
                # shellcheck disable=SC2016
                line='export PATH="$HOME/.local/bin:$PATH"'
                if ! grep -Fqx "$line" "$profile" 2>/dev/null; then
                    printf '\n# RustV\n%s\n' "$line" >> "$profile"
                fi
                printf 'Added %s to PATH in %s. Open a new terminal.\n' "$bin" "$profile"
            else
                printf 'Add %s to PATH to run rustv1 from any directory.\n' "$bin"
            fi ;;
    esac
    if ! command -v cc >/dev/null 2>&1; then
        printf '%s\n' 'Install a C linker for native builds. The browser playground is ready to use.'
    fi
    "$link" --version
}

# A partial download must not start an installation.
install_rustv "$@"
