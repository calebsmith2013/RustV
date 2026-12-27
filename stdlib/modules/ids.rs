// SPDX-License-Identifier: GPL-3.0-only
//! Typed sortable identifiers and short text identifiers.
mod objects {
    #![allow(
        dead_code,
        unused_braces,
        unused_parens,
        non_snake_case,
        non_camel_case_types
    )]
    use crate as rustv_modules;
    use rustv_std::prelude::*;
    mod host {
        use crate::task;
        use std::sync::OnceLock;

        pub(super) async fn rv_object_state() -> task::Slot<(u64, u64)> {
            static STATE: OnceLock<task::Slot<(u64, u64)>> = OnceLock::new();
            STATE.get_or_init(task::Slot::default).clone()
        }
    }
    include!(concat!(env!("RUSTV_CORE_DIR"), "/object_id.rs"));
}
pub type ObjectId = objects::rv_ObjectId;
pub use objects::{
    rv_object_bytes, rv_object_from_bytes, rv_object_id, rv_object_ms, rv_object_text,
    rv_parse_object,
};

mod generated {
    #![allow(
        dead_code,
        unused_braces,
        unused_parens,
        non_snake_case,
        non_camel_case_types
    )]
    use crate as rustv_modules;
    use rustv_std::prelude::*;
    include!(concat!(env!("RUSTV_CORE_DIR"), "/ids.rs"));
}
pub type Ulid = generated::rv_Ulid;
pub type Sequence = generated::rv_Sequence;
pub use generated::{
    rv_nanoid, rv_nanoid_with, rv_next, rv_parse_ulid, rv_sequence, rv_ulid, rv_ulid_bytes,
    rv_ulid_from_bytes, rv_ulid_from_parts, rv_ulid_ms, rv_ulid_text,
};

mod cuid {
    // The compiler re-exports helpers shared by the three RustV sources.
    #![allow(
        dead_code,
        unused_imports,
        unused_braces,
        unused_parens,
        non_snake_case,
        non_camel_case_types
    )]
    use crate as rustv_modules;
    use rustv_std::prelude::*;
    mod host {
        use crate::task;
        use std::hash::{DefaultHasher, Hash, Hasher};
        use std::sync::OnceLock;

        type Counter = task::Slot<(u64, u64, String)>;

        pub(super) async fn rv_process_counter() -> Counter {
            static STATE: OnceLock<Counter> = OnceLock::new();
            STATE.get_or_init(Counter::default).clone()
        }

        pub(super) async fn rv_thread_counter() -> (Counter, u64) {
            thread_local! {
                static LOCAL: (Counter, u64) = {
                    let mut id = DefaultHasher::new();
                    std::thread::current().id().hash(&mut id);
                    (Counter::default(), id.finish())
                };
            }
            LOCAL.with(Clone::clone)
        }

        #[cfg(unix)]
        pub(super) async fn rv_machine_name() -> Option<String> {
            Some(
                rustix::system::uname()
                    .nodename()
                    .to_string_lossy()
                    .into_owned(),
            )
        }

        #[cfg(windows)]
        pub(super) async fn rv_machine_name() -> Option<String> {
            const PHYSICAL_DNS_HOSTNAME: i32 = 5;
            #[link(name = "kernel32")]
            unsafe extern "system" {
                fn GetComputerNameExW(kind: i32, name: *mut u16, size: *mut u32) -> i32;
            }
            let mut name = [0u16; 256];
            let mut size = name.len() as u32;
            // SAFETY: Windows receives the writable capacity in UTF-16 units
            // and returns a count excluding the terminator on success.
            let ok = unsafe {
                GetComputerNameExW(PHYSICAL_DNS_HOSTNAME, name.as_mut_ptr(), &mut size)
            };
            if ok == 0 {
                return None;
            }
            Some(String::from_utf16_lossy(name.get(..size as usize)?))
        }

        #[cfg(not(any(unix, windows)))]
        pub(super) async fn rv_machine_name() -> Option<String> {
            None
        }
    }
    include!(concat!(env!("RUSTV_CORE_DIR"), "/cuid.rs"));
}
pub use cuid::{rv_cuid1, rv_cuid2, rv_is_cuid1, rv_is_cuid2};
