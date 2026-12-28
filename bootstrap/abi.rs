// SPDX-License-Identifier: GPL-3.0-only
//! A typed C interface for RustV libraries. Build the declarations from the
//! parsed signatures so comments, string literals and function bodies cannot
//! inject C or Rust code into the interface.
use super::Result;
#[cfg(rv_scanner)]
use super::scanner;
use std::collections::BTreeMap;
#[cfg(not(rv_scanner))]
use std::collections::BTreeSet;
#[cfg(not(rv_scanner))]
use std::fmt::Write;

type Fields = Vec<(String, String)>;
#[cfg(not(rv_scanner))]
const VIEW: &str = "rustv_modules::native::View";
#[cfg(not(rv_scanner))]
const BUFFER: &str = "rustv_modules::native::Buffer";

// C and borrowed-slice interfaces cannot depend on a string allocator.
const SCALAR_MATH: &str = include_str!("values/bounds_host.rs");

// Match a lowered identifier, never a longer function or field name.
fn uses_square_root(items: &str) -> bool {
    items.match_indices("rv_sqrt").any(|(at, name)| {
        let ident = |ch: char| ch.is_alphanumeric() || ch == '_';
        !items[..at].ends_with(ident) && !items[at + name.len()..].starts_with(ident)
    })
}

#[cfg(not(rv_scanner))]
// Both native interfaces use core alone. Include the RustV square root
// for calls and function references, even without an explicit math import.
fn scalar_prelude(code: &mut String, items: &str) -> bool {
    let (portable, _) = include_str!("scalar.rs")
        .split_once("// Floating-point operations provided by std or libm.")
        .expect("missing hosted math boundary");
    code.push_str(&portable.replace("pub async fn ", "pub fn "));
    let uses_root = uses_square_root(items);
    if uses_root {
        code.push_str("\nuse self::rustv_modules::math::rv__sqrt_single as rv_sqrt;\n");
    }
    uses_root || items.contains("rustv_modules::math::")
}

#[cfg(not(rv_scanner))]
struct Array {
    view: &'static str,
    buffer: &'static str,
    scalar: &'static str,
    c_scalar: &'static str,
    c_view: &'static str,
    c_buffer: &'static str,
}

#[cfg(not(rv_scanner))]
macro_rules! array {
    ($name:literal, $scalar:literal, $c:literal) => {
        Array {
            view: concat!("rustv_modules::native::", $name, "View"),
            buffer: concat!("rustv_modules::native::", $name, "Buffer"),
            scalar: $scalar,
            c_scalar: $c,
            c_view: concat!("RustV_", $name, "View"),
            c_buffer: concat!("RustV_", $name, "Buffer"),
        }
    };
}
#[cfg(not(rv_scanner))]
const ARRAYS: &[Array] = &[
    array!("F32", "f32", "float"),
    array!("F64", "f64", "double"),
    array!("U32", "u32", "uint32_t"),
];

#[cfg(not(rv_scanner))]
fn array(ty: &str) -> Option<&'static Array> {
    ARRAYS.iter().find(|a| a.view == ty || a.buffer == ty)
}

#[cfg(not(rv_scanner))]
fn windows() -> impl Iterator<Item = &'static str> {
    [VIEW, BUFFER].into_iter().chain(ARRAYS.iter().flat_map(|a| [a.view, a.buffer]))
}

#[derive(Default)]
pub(super) struct Interface {
    slices: bool,
    records: BTreeMap<String, Fields>,
    functions: BTreeMap<String, (Fields, String)>,
}

impl Interface {
    pub fn new(slices: bool) -> Self {
        Self { slices, ..Self::default() }
    }

    pub fn uses_slices(&self) -> bool {
        self.slices
    }

    #[cfg(rv_scanner)]
    pub fn slice_borrows(params: &mut [String], result: &mut String) -> Option<&'static str> {
        if !result.contains("rustv_modules::native::") {
            return None;
        }
        let plan = scanner::rv_native_borrows(scanner::RvList::new(params.to_vec()), result.clone())?;
        for (param, ty) in params.iter_mut().zip(plan.p_params.into_vec()) {
            *param = ty;
        }
        *result = plan.p_output;
        plan.p_shared.then_some("'rv")
    }

    /// A helper may return a view into any of its arguments. A single
    /// call-scoped borrow covers the shortest of them. With no input
    /// windows the only backing storage available is a byte literal.
    /// Rewrite parsed types only, leaving the function body untouched.
    #[cfg(not(rv_scanner))]
    pub fn slice_borrows(params: &mut [String], result: &mut String) -> Option<&'static str> {
        let window = |ty: &str| windows().any(|kind| ty.contains(kind));
        if !window(result) {
            return None;
        }
        let (lifetime, generic) = if params.iter().any(|p| window(p)) {
            ("<'rv>", Some("'rv"))
        } else {
            ("<'static>", None)
        };
        for ty in params.iter_mut().chain([result]) {
            for kind in windows() {
                if ty.contains(kind) {
                    *ty = ty.replace(kind, &format!("{kind}{lifetime}"));
                }
            }
        }
        generic
    }

    #[cfg(rv_scanner)]
    fn native_name(&self, name: &str, fields: Fields) -> Result<String> {
        let key = format!("rv_{name}");
        let taken = self.records.contains_key(&key) || self.functions.contains_key(&key);
        scanner::rv_native_name(name.into(), scanner::RvList::new(fields), taken)
    }

    #[cfg(rv_scanner)]
    pub fn record(&mut self, name: &str, fields: Fields) -> Result<()> {
        self.records.insert(self.native_name(name, fields.clone())?, fields);
        Ok(())
    }

    #[cfg(rv_scanner)]
    pub fn export(&mut self, name: &str, args: Fields, output: &str) -> Result<()> {
        self.functions.insert(self.native_name(name, Vec::new())?, (args, output.into()));
        Ok(())
    }

    #[cfg(rv_scanner)]
    fn exports(&self) -> scanner::RvList<scanner::rv_NativeExport> {
        scanner::RvList::new(
            self.functions.iter().map(|(name, (params, output))| {
                scanner::rv_NativeExport(name.clone(), scanner::RvList::new(params.clone()), output.clone())
            }).collect(),
        )
    }

    #[cfg(rv_scanner)]
    fn declarations(&self) -> Result<(String, Vec<String>)> {
        let header = scanner::rv_native_header(self.exports(), |ty| {
            self.records.get(&ty).cloned().map(scanner::RvList::new)
        })?;
        Ok((header.p_source, header.p_records.into_vec()))
    }

    #[cfg(not(rv_scanner))]
    pub fn record(&mut self, name: &str, fields: Fields) -> Result<()> {
        let mut names = BTreeSet::new();
        for (field, _) in &fields {
            if !names.insert(field) {
                return Err(format!("duplicate field {field} in native record {name}"));
            }
        }
        let key = format!("rv_{name}");
        if self.functions.contains_key(&key) || self.records.insert(key, fields).is_some() {
            return Err(format!("duplicate native name {name}"));
        }
        Ok(())
    }

    #[cfg(not(rv_scanner))]
    pub fn export(&mut self, name: &str, args: Fields, output: &str) -> Result<()> {
        let key = format!("rv_{name}");
        if self.records.contains_key(&key)
            || self.functions.insert(key, (args, output.into())).is_some()
        {
            return Err(format!("duplicate native name {name}"));
        }
        Ok(())
    }

    #[cfg(not(rv_scanner))]
    fn declare(
        &self,
        ty: &str,
        header: &mut String,
        done: &mut BTreeSet<String>,
        stack: &mut BTreeSet<String>,
    ) -> Result<()> {
        if scalar(ty).is_some() || done.contains(ty) {
            return Ok(());
        }
        let fields = self.records.get(ty).ok_or_else(|| format!(
            "unsupported native type {ty}. Use int, i64, f32, f64, bool, a fixed-width integer or a copy struct of these types"
        ))?;
        if fields.is_empty() {
            return Err(format!("empty native record {ty} has no portable C layout"));
        }
        if stack.len() >= 128 {
            return Err(format!("native record nesting exceeds 128 at {ty}"));
        }
        if !stack.insert(ty.into()) {
            return Err(format!("recursive native record {ty}"));
        }
        for (_, field) in fields {
            self.declare(field, header, done, stack)?;
        }
        stack.remove(ty);
        writeln!(header, "typedef struct {ty} {{").unwrap();
        for (field, value) in fields {
            writeln!(header, "    {} {field};", c_type(value)).unwrap();
        }
        writeln!(header, "}} {ty};\n").unwrap();
        done.insert(ty.into());
        Ok(())
    }

    pub fn header(&self) -> Result<String> {
        self.declarations().map(|(header, _)| header)
    }

    #[cfg(not(rv_scanner))]
    fn declarations(&self) -> Result<(String, BTreeSet<String>)> {
        if self.functions.is_empty() {
            return Err("a native library needs at least one export fn".into());
        }
        let mut header = String::from(
            "/* Generated from RustV. Include this file from C99 or C++. */\n\
             #pragma once\n#include <stdbool.h>\n#include <stdint.h>\n\n\
             #ifdef __cplusplus\nextern \"C\" {\n#endif\n\n",
        );
        let mut done = BTreeSet::new();
        let mut stack = BTreeSet::new();
        let mut memory = false;
        let mut arrays = false;
        for (name, (params, output)) in &self.functions {
            for (_, ty) in params {
                if array(ty).is_some() {
                    arrays = true;
                    continue;
                }
                if matches!(ty.as_str(), VIEW | BUFFER) {
                    memory = true;
                    continue;
                }
                self.declare(ty, &mut header, &mut done, &mut stack)
                    .map_err(|error| format!("{name}: {error}"))?;
            }
            // With no borrowed inputs (including inside value records) a
            // read-only result can only point into static literal storage.
            // Writable windows and records containing windows never escape.
            if output == VIEW {
                if memory_input(params) {
                    return Err(format!(
                        "{name}: unsupported native type native.View as a result with borrowed inputs"
                    ));
                }
                memory = true;
            } else if output != "()" {
                self.declare(output, &mut header, &mut done, &mut stack)
                    .map_err(|error| format!("{name}: {error}"))?;
            }
        }
        if memory {
            header.push_str(
                "/* Input windows are borrowed for one call. Pass valid initialized storage.\n\
                 * Buffers must be writable. No concurrent mutation during a call.\n\
                 * Returned views are read-only and valid until the library unloads. */\n\
                 #ifndef RUSTV_MEMORY_V1\n#define RUSTV_MEMORY_V1\n\
                 typedef struct { const uint8_t *data; uint64_t size; } RustV_View;\n\
                 typedef struct { uint8_t *data; uint64_t size; } RustV_Buffer;\n\
                 #endif\n\n",
            );
        }
        if arrays {
            header.push_str(
                "/* Array counts measure initialized elements. The caller owns the\n\
                 * storage and grants exclusive write access to mutable buffers. */\n\
                 #ifndef RUSTV_ARRAYS_V1\n#define RUSTV_ARRAYS_V1\n",
            );
            for a in ARRAYS {
                writeln!(header, "typedef struct {{ const {} *data; uint64_t count; }} {};",
                         a.c_scalar, a.c_view).unwrap();
                writeln!(header, "typedef struct {{ {} *data; uint64_t count; }} {};",
                         a.c_scalar, a.c_buffer).unwrap();
            }
            header.push_str("#endif\n\n");
        }
        for (name, (params, output)) in &self.functions {
            let args = if params.is_empty() {
                "void".into()
            } else {
                params
                    .iter()
                    .map(|(param, ty)| format!("{} {param}", c_type(ty)))
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            let result = if output == "bool" {
                "uint8_t"
            } else {
                c_type(output)
            };
            writeln!(header, "{result} {name}({args});").unwrap();
        }
        header.push_str("\n#ifdef __cplusplus\n}\n#endif\n");
        Ok((header, done))
    }

    /// A Rust caller can supply slices instead of using a C ABI. Only the
    /// exported functions and their value records cross the module boundary.
    #[cfg(rv_scanner)]
    pub fn slices(&self, items: &str) -> Result<String> {
        self.program(items, true)
    }

    #[cfg(rv_scanner)]
    fn program(&self, items: &str, slices: bool) -> Result<String> {
        use scanner::rv_NativePart as Part;
        let (_, records) = self.declarations()?;
        let parts = scanner::rv_native_layout(
            slices, items.contains("rustv_modules::native::"), uses_square_root(items),
            items.contains("rustv_modules::math::"), scanner::RvList::new(records),
            include_str!("scalar.rs").into(), SCALAR_MATH.into(),
        )?;
        let mut code = String::with_capacity(items.len());
        for part in parts.into_vec() {
            match part {
                Part::v_Code(source) => code.push_str(&source),
                Part::v_Runtime => code.push_str(include_str!("abi_runtime.rs")),
                Part::v_Memory => code.push_str(include_str!("abi_memory.rs")),
                Part::v_Slices => code.push_str(include_str!("abi_slices.rs")),
                Part::v_Bytes => code.push_str(include_str!("abi_bytes.rs")),
                Part::v_Arrays => code.push_str(include_str!("abi_arrays.rs")),
                Part::v_Kernels => code.push_str(&super::synchronous::native_algorithms(slices, items)?),
                Part::v_Math => code.push_str(&super::synchronous::math_algorithms(false)?),
                Part::v_Program => code.push_str(items),
                Part::v_Bindings => code.push_str(&scanner::rv_native_bindings(self.exports(), slices)),
            }
        }
        Ok(code)
    }

    #[cfg(not(rv_scanner))]
    pub fn slices(&self, items: &str) -> Result<String> {
        let (_, records) = self.declarations()?;
        // Preserve the RustV expression tree and explicit returns just as
        // the other synchronous backend does. Keep host lints independent.
        let mut code = String::from(
            "#[forbid(unsafe_code)]\n#[allow(unused, nonstandard_style)]\n\
             #[allow(clippy::style, clippy::complexity, clippy::excessive_precision)]\n\
             pub mod rustv {\nmod inner {\n",
        );
        // Shared expression lowering spells range and result paths as std.
        code.push_str("use core as std;\nuse core::convert::{TryFrom as _, TryInto as _};\n");
        let math = scalar_prelude(&mut code, items);
        code.push_str("\npub mod rustv_modules { pub mod native {\nuse core as std;\n");
        code.push_str("use core::convert::TryFrom as _;\n");
        code.push_str(include_str!("abi_slices.rs"));
        code.push_str(include_str!("abi_bytes.rs"));
        code.push_str(include_str!("abi_arrays.rs"));
        if items.contains("rustv_modules::native::") {
            code.push_str(&super::synchronous::native_algorithms(true, items)?);
        }
        code.push_str("\n} pub mod math {\n");
        code.push_str(&SCALAR_MATH.replace("async fn ", "fn "));
        if math {
            code.push_str(&super::synchronous::math_algorithms(false)?);
        }
        code.push_str("\nuse core::convert::TryFrom as _;\n} }\n");
        code.push_str(items);
        code.push_str("\n}\nuse inner::rustv_modules::native;\n");
        for name in records {
            writeln!(code, "pub use inner::{name};").unwrap();
        }
        for (name, (params, output)) in &self.functions {
            let mut signature = Vec::new();
            let mut args = Vec::new();
            for (param, ty) in params {
                if let Some(a) = array(ty) {
                    let (borrow, wrapper) = if ty == a.view {
                        ("&", "ArrayView::Read")
                    } else {
                        ("&mut ", "ArrayBuffer::new")
                    };
                    signature.push(format!("{param}: {borrow}[{}]", a.scalar));
                    args.push(format!("native::{wrapper}({param})"));
                    continue;
                }
                let (decl, arg) = match ty.as_str() {
                    VIEW => ("&[u8]", format!("native::View::Read({param})")),
                    BUFFER => ("&mut [u8]", format!("native::Buffer::new({param})")),
                    other => (other, param.clone()),
                };
                signature.push(format!("{param}: {decl}"));
                args.push(arg);
            }
            let call = format!("inner::{name}({})", args.join(", "));
            let (ret, body) = if output == VIEW {
                ("&'static [u8]", format!("native::static_bytes({call})"))
            } else {
                (output.as_str(), call)
            };
            writeln!(code, "#[inline] pub fn {name}({}) -> {ret} {{ {body} }}", signature.join(", ")).unwrap();
        }
        code.push_str("}\n");
        Ok(code)
    }

    /// Interface validation must precede emitting externally visible symbols.
    /// Host memory crosses the boundary only in explicit native parameters.
    /// These wrappers are unsafe to invoke without the C memory contract.
    #[cfg(rv_scanner)]
    pub fn library(&self, items: &str) -> Result<String> {
        self.program(items, false)
    }

    #[cfg(not(rv_scanner))]
    pub fn library(&self, items: &str) -> Result<String> {
        self.header()?;
        let mut code = include_str!("abi_runtime.rs").to_owned();
        code.push_str(include_str!("abi_memory.rs"));
        code.push_str(
            "\n#[forbid(unsafe_code)]\nmod rustv {\nuse core as std;\n",
        );
        let math = scalar_prelude(&mut code, items);
        code.push_str("\nmod rustv_modules { pub mod native { pub use crate::memory::*;\nuse core as std;\n");
        code.push_str(include_str!("abi_bytes.rs"));
        code.push_str(include_str!("abi_arrays.rs"));
        if items.contains("rustv_modules::native::") {
            code.push_str(&super::synchronous::native_algorithms(false, items)?);
        }
        code.push_str("\n} pub mod math {\n");
        code.push_str(&SCALAR_MATH.replace("async fn ", "fn "));
        if math {
            code.push_str(&super::synchronous::math_algorithms(false)?);
        }
        code.push_str("\nuse core as std;\n} }\n");
        code.push_str(items);
        code.push_str("\n}\n");
        for (name, (params, output)) in &self.functions {
            let declarations = params
                .iter()
                .map(|(param, ty)| format!("{param}: {}", rust_type(ty)))
                .collect::<Vec<_>>()
                .join(", ");
            let values = params
                .iter()
                .map(|(param, _)| param.as_str())
                .collect::<Vec<_>>()
                .join(", ");
            let qualifier = if memory_input(params) {
                "unsafe "
            } else {
                ""
            };
            // An optimized floating-point comparison can leave all bits
            // set in the return register. Some C compilers consume all 8
            // bits of a _Bool. Return a full byte with a specified value.
            let call = format!("rustv::{name}({values})");
            let (ty, body) = if output == "bool" {
                ("u8".into(), format!("u8::from({call})"))
            } else {
                (rust_type(output), call)
            };
            writeln!(code, "#[unsafe(no_mangle)]\npub {qualifier}extern \"C\" fn {name}({declarations}) -> {ty} {{ {body} }}").unwrap();
        }
        Ok(code)
    }
}

#[cfg(not(rv_scanner))]
fn memory_input(params: &Fields) -> bool {
    params.iter().any(|(_, ty)| windows().any(|window| ty == window))
}

#[cfg(not(rv_scanner))]
fn scalar(ty: &str) -> Option<&'static str> {
    Some(match ty {
        "u64" => "uint64_t",
        "i64" => "int64_t",
        "u8" => "uint8_t",
        "i8" => "int8_t",
        "u16" => "uint16_t",
        "i16" => "int16_t",
        "u32" => "uint32_t",
        "i32" => "int32_t",
        "bool" => "bool",
        "f32" => "float",
        "f64" => "double",
        _ => return None,
    })
}

#[cfg(not(rv_scanner))]
fn c_type(ty: &str) -> &str {
    if let Some(a) = array(ty) {
        return if ty == a.view { a.c_view } else { a.c_buffer };
    }
    match ty {
        "()" => "void",
        VIEW => "RustV_View",
        BUFFER => "RustV_Buffer",
        _ => scalar(ty).unwrap_or(ty),
    }
}

#[cfg(not(rv_scanner))]
fn rust_type(ty: &str) -> String {
    if array(ty).is_some() {
        return ty.replacen("rustv_modules::native", "memory", 1);
    }
    match ty {
        VIEW => "memory::View".into(),
        BUFFER => "memory::Buffer".into(),
        _ if ty == "()" || scalar(ty).is_some() => ty.to_owned(),
        _ => format!("rustv::{ty}"),
    }
}
