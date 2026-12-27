// SPDX-License-Identifier: GPL-3.0-only
use super::sample::Counters;
use std::{ffi::c_void, ptr};

type Handle = *mut c_void;
const PDH_FMT_DOUBLE: u32 = 0x0000_0200;
const PDH_FMT_NOCAP100: u32 = 0x0000_8000;

// PDH_FMT_DOUBLE selects the double member of the result union.
// See tests/programs/packages/performance_layout.c for the Windows ABI.
#[repr(C, align(8))]
#[derive(Default)]
struct FormattedValue {
    status: u32,
    reserved: u32,
    value: f64,
}

#[link(name = "pdh")]
unsafe extern "system" {
    fn PdhOpenQueryW(source: *const u16, user: usize, query: *mut Handle) -> i32;
    fn PdhAddEnglishCounterW(query: Handle, name: *const u16, user: usize, counter: *mut Handle) -> i32;
    fn PdhCollectQueryData(query: Handle) -> i32;
    fn PdhGetFormattedCounterValue(
        counter: Handle,
        format: u32,
        kind: *mut u32,
        value: *mut FormattedValue,
    ) -> i32;
    fn PdhCloseQuery(query: Handle) -> i32;
}

pub(super) struct Query {
    handle: Handle,
    counters: Vec<Handle>,
}

impl Query {
    pub(super) fn open() -> Option<Self> {
        let mut handle = ptr::null_mut();
        // SAFETY: null selects real-time data. The out pointer is writable.
        let status = unsafe { PdhOpenQueryW(ptr::null(), 0, &mut handle) };
        if status != 0 || handle.is_null() {
            return None;
        }
        Some(Self {
            handle,
            counters: Vec::new(),
        })
    }
}

impl Counters for Query {
    fn add(&mut self, path: &str) -> Option<usize> {
        let name: Vec<_> = path.encode_utf16().chain([0]).collect();
        let mut counter = ptr::null_mut();
        // SAFETY: the query is open, name is NUL terminated and the counter
        // output remains writable until the call returns.
        let status = unsafe { PdhAddEnglishCounterW(self.handle, name.as_ptr(), 0, &mut counter) };
        if status != 0 || counter.is_null() {
            return None;
        }
        let index = self.counters.len();
        self.counters.push(counter);
        Some(index)
    }

    fn collect(&mut self) -> bool {
        // SAFETY: the query is owned by this thread for its entire lifetime.
        unsafe { PdhCollectQueryData(self.handle) == 0 }
    }

    fn formatted(&self, counter: usize) -> Option<(u32, f64)> {
        let counter = *self.counters.get(counter)?;
        let mut value = FormattedValue::default();
        // SAFETY: read only handles returned by this query while it is open.
        // The optional type pointer may be null. The result is initialized.
        let status = unsafe {
            PdhGetFormattedCounterValue(
                counter,
                PDH_FMT_DOUBLE | PDH_FMT_NOCAP100,
                ptr::null_mut(),
                &mut value,
            )
        };
        if status != 0 {
            return None;
        }
        Some((value.status, value.value))
    }
}

impl Drop for Query {
    fn drop(&mut self) {
        // SAFETY: a successful open transfers one query and its counters.
        // No handles are used after read returns.
        unsafe {
            PdhCloseQuery(self.handle);
        }
    }
}
