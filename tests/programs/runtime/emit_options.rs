// SPDX-License-Identifier: GPL-3.0-only
//! Compare the independent Rust seed with RustV's option reader.
use std::ffi::OsString;
type Result<T> = std::result::Result<T, String>;
#[allow(unused, nonstandard_style)]
#[path = "../../../build/scanner.rs"]
mod scanner;
#[path = "../../../bootstrap/emit_options.rs"]
mod emit_options;

fn compare(args: &[OsString]) {
    let mut rest = args.to_vec();
    let seed = emit_options::take(&mut rest);
    let mode = args.first().and_then(|s| s.to_str()).unwrap_or_default();
    let mut actual = args.to_vec();
    let plan = scanner::rv_emit_plan(
        mode.into(), args.len().saturating_sub(1) as u64,
        |i| args[i as usize + 1].to_str().unwrap_or_default().to_owned(),
    ).map(|p| {
        if p.p_consumed > 0 {
            actual.drain(1..=p.p_consumed as usize);
        }
        emit_options::Options {
            sdk_module: p.p_sdk_module,
            source_map: p.p_source_map,
            for_cargo: p.p_for_cargo,
            inline: p.p_inline,
            slices: p.p_slices,
            export_runtime: p.p_export_runtime,
            runtime_owner: p.p_runtime_owner,
        }
    });
    assert_eq!(seed, plan, "{args:?}");
    if seed.is_ok() {
        assert_eq!(rest, actual, "{args:?}");
    }
}

#[test]
fn compare_option_prefixes() {
    let flags = ["--source-map", "--for-cargo", "--export-runtime", "--inline", "--slices",
        "--use-root-runtime", "--use-runtime", "--sdk-module", "crate::a::B", "crate::gen",
        "value_1", "a.rv", "-o", ""];
    compare(&[]);
    for mode in ["emit-sync", "emit-module", "build"] {
        compare(&[mode.into()]);
        for a in flags {
            compare(&[mode.into(), a.into()]);
            for b in flags {
                compare(&[mode.into(), a.into(), b.into()]);
                for c in flags {
                    compare(&[mode.into(), a.into(), b.into(), c.into()]);
                }
            }
        }
    }
}

#[cfg(unix)]
#[test]
fn preserve_os_strings() {
    use std::os::unix::ffi::OsStringExt;
    let raw = OsString::from_vec(vec![b'f', 255, b'.', b'r', b'v']);
    for (mode, flag) in [("emit-sync", "--inline"), ("emit-sync", "--use-runtime"),
                         ("emit-module", "--sdk-module"), ("build", "--sdk-only")] {
        compare_build(&[mode.into(), flag.into(), raw.clone(), "-o".into(), raw.clone()]);
        compare(&[mode.into(), flag.into(), raw.clone(), "-o".into(), raw.clone()]);
    }
}

fn compare_build(args: &[OsString]) {
    let mode = args.first().and_then(|s| s.to_str()).unwrap_or_default();
    for buffered in [false, true] {
        let mut expected = args.to_vec();
        let flags = emit_options::take_build(&mut expected, buffered);
        let mut rest = args.to_vec();
        if mode == "build" {
            let prefix = scanner::rv_build_prefix((args.len() - 1) as u64, buffered,
                |i| args[i as usize + 1].to_str().unwrap_or_default().to_owned());
            assert_eq!(flags, (prefix.p_optimized, prefix.p_sdk_only), "{args:?}");
            rest.drain(1..1 + prefix.p_consumed as usize - usize::from(prefix.p_locked));
            if prefix.p_locked {
                rest[1] = "--locked".into();
            }
        } else {
            assert_eq!(flags, (false, buffered));
        }
        assert_eq!(expected, rest, "{args:?}");
        for (slices, host) in [(false, false), (mode == "emit-sync", mode == "build")] {
            let shape = scanner::rv_input_mode(mode.into(), rest.len() as u64, slices, host,
                |i| rest[i as usize].to_str().unwrap_or_default().to_owned())
                .map(|m| emit_options::Mode {
                    native: m.p_native, synchronous: m.p_synchronous, host_declarations: m.p_host_declarations,
                });
            assert_eq!(emit_options::input_mode(&expected, slices, host), shape, "{rest:?}");
        }
    }
}

#[test]
fn compare_build_inputs() {
    let words = ["--locked", "-O", "--optimize", "--sdk-only", "a.rv", "-o", "", "--other"];
    compare_build(&[]);
    for mode in ["build", "check", "build-lib", "emit-header", "emit-sync", "emit-module", "unknown"] {
        compare_build(&[mode.into()]);
        for a in words {
            compare_build(&[mode.into(), a.into()]);
            for b in words {
                compare_build(&[mode.into(), a.into(), b.into()]);
                for c in words {
                    compare_build(&[mode.into(), a.into(), b.into(), c.into()]);
                    compare_build(&[mode.into(), a.into(), b.into(), c.into(), "main.rv".into(), "-o".into(), a.into()]);
                }
            }
        }
    }
}
