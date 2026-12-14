// SPDX-License-Identifier: GPL-3.0-only
use super::sample::Counters;
use std::ptr;
use windows_sys::Win32::System::Performance::{
    PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterValue,
    PdhOpenQueryW, PDH_FMT_COUNTERVALUE, PDH_FMT_DOUBLE, PDH_HCOUNTER, PDH_HQUERY,
};

// pdh.h. The bindings expose the output types but omit this format modifier.
const PDH_FMT_NOCAP100: u32 = 0x0000_8000;

pub(super) struct Query {
    handle: PDH_HQUERY,
    counters: Vec<PDH_HCOUNTER>,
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
    type Handle = usize;

    fn add(&mut self, path: &str) -> Option<Self::Handle> {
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

    fn formatted(&self, counter: Self::Handle) -> Option<(u32, f64)> {
        let counter = *self.counters.get(counter)?;
        let mut value = PDH_FMT_COUNTERVALUE::default();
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
        // SAFETY: the format requests a double and the call succeeded.
        Some((value.CStatus, unsafe { value.Anonymous.doubleValue }))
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
