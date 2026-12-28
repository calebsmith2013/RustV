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
        compare(&[mode.into(), flag.into(), raw.clone(), "-o".into(), raw.clone()]);
    }
}
