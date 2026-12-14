// SPDX-License-Identifier: GPL-3.0-only
//! A single-use WebAssembly front end. The host copies UTF-8 bytes into the
//! exported linear memory, then calls compile and reads a length-delimited reply.
#![deny(unsafe_op_in_unsafe_fn)]

#[allow(dead_code)]
#[path = "../bootstrap/compiler.rs"]
mod compiler;

use std::cell::RefCell;

thread_local! {
    static SOURCE: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static RESPONSE: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

#[no_mangle]
pub extern "C" fn source(size: usize) -> *mut u8 {
    if size > 32768 {
        return std::ptr::null_mut();
    }
    project_source(size)
}

// Allow for JSON string escaping. The compiler also checks every individual
// source and the combined size before scanning.
#[no_mangle]
pub extern "C" fn project_source(size: usize) -> *mut u8 {
    if size > 850_000 { return std::ptr::null_mut(); }
    SOURCE.with_borrow_mut(|buffer| {
        buffer.resize(size, 0);
        buffer.as_mut_ptr()
    })
}

#[no_mangle]
pub extern "C" fn compile() -> usize {
    compile_input(Input::Program)
}

// The offline manual builds SDK fragments separately, like emit-module.
// Their host supplies additional types after the token streams are joined.
#[no_mangle]
pub extern "C" fn compile_module() -> usize {
    compile_input(Input::Module)
}

#[no_mangle]
pub extern "C" fn compile_project() -> usize {
    compile_input(Input::Project)
}

enum Input { Program, Module, Project }

fn compile_input(kind: Input) -> usize {
    let reply = SOURCE.with_borrow(|input| {
        if matches!(kind, Input::Project) { return compiler::browser_project(input); }
        let text = std::str::from_utf8(input).map_err(|_| "main.rv:1:1: expected UTF-8".to_owned())?;
        compiler::browser_module(text, matches!(kind, Input::Program))
    });
    RESPONSE.with_borrow_mut(|buffer| {
        *buffer = match reply {
            Ok(body) => body.into_bytes(),
            Err(reason) => format!("error\n{reason}").into_bytes(),
        };
        buffer.len()
    })
}

#[no_mangle]
pub extern "C" fn response() -> *const u8 {
    RESPONSE.with_borrow(|buffer| buffer.as_ptr())
}

// At run time the playground also knows which functions the target offers.
// Reuse the scanner's input buffer after compilation. Each name occupies one
// line, and a length of zero means there was no unambiguous match.
#[no_mangle]
pub extern "C" fn suggest_name() -> usize {
    SOURCE.with_borrow(|input| {
        let Ok(text) = std::str::from_utf8(input) else { return 0 };
        let mut lines = text.lines();
        let Some(word) = lines.next() else { return 0 };
        let Some(name) = compiler::spelling::closest(word, lines) else { return 0 };
        RESPONSE.with_borrow_mut(|buffer| {
            buffer.clear();
            buffer.extend_from_slice(name.as_bytes());
            buffer.len()
        })
    })
}
