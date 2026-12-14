// SPDX-License-Identifier: GPL-3.0-only
// Included only in the disposable executable produced by RustV's test runner.
std::thread_local! {
    static __RUSTV_ASSERT_SITE: std::cell::Cell<Option<&'static str>> = const { std::cell::Cell::new(None) };
}

// Set the site only while polling an assertion. Its arguments have already
// been evaluated. A suspended future must never label another task's panic.
async fn __rustv_assert(site: &'static str, call: impl std::future::Future<Output = ()>) {
    struct Reset<'a>(
        &'a std::cell::Cell<Option<&'static str>>,
        Option<&'static str>,
    );
    impl Drop for Reset<'_> {
        fn drop(&mut self) {
            self.0.set(self.1);
        }
    }
    let mut call = std::pin::pin!(call);
    std::future::poll_fn(|cx| {
        __RUSTV_ASSERT_SITE.with(|slot| {
            let _reset = Reset(slot, slot.replace(Some(site)));
            call.as_mut().poll(cx)
        })
    })
    .await
}

fn __rustv_assertion_diagnostics() {
    if std::env::var_os("RUSTV_RAW_ERRORS").as_deref() == Some(std::ffi::OsStr::new("1")) {
        return;
    }
    let fallback = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let site = __RUSTV_ASSERT_SITE
            .try_with(|slot| slot.get())
            .ok()
            .flatten();
        if let (Some(site), Some(message)) = (site, info.payload_as_str()) {
            eprintln!("{site}: {message}");
        } else {
            fallback(info);
        }
    }));
}
