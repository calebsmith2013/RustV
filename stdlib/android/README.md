# Android JSON client

Send a UTF-8 request from a native RustV-SDL app. The
[shared HTTP client](../platform_http/README.md) accepts the same
requests on Windows. Android uses
[HttpURLConnection](https://developer.android.com/reference/java/net/HttpURLConnection)
and [HttpsURLConnection](https://developer.android.com/reference/javax/net/ssl/HttpsURLConnection).
The host application's network security configuration and platform trust
settings apply. Grant the app the Internet permission and choose a fixed,
trusted service URL. Leave certificate and hostname checks enabled.

## Build and run

From a built RustV checkout, set `ANDROID_HTTP_BACKEND` to a backend
with the `aarch64-linux-android` standard library. The x86-64 emulator
build also needs `x86_64-linux-android`.

```sh
make compiler-android-http
make compiler-android-http ANDROID_HTTP_TARGET=x86_64-linux-android
```

Link `build/android/<target>/librustv_android_http.rlib` as
`rustv_android_http` and use RustV-SDL for the same ABI. The
[installed SDK instructions](../../docs/portable-sdk.md#call-a-json-service-from-android)
show how to build from sources in a relocated kit.

Create a client after SDL starts. Use a worker thread for blocking calls.
One client processes one active request with room for one waiting call.
The caller's timeout includes time spent in that queue. A request may
have reached its destination before a timeout. Decide whether a write is
safe to retry at the application level.

## Full SDK HTTPS

The full SDK's `http` module has a [separate trust adapter](trust.rv).
In the native host's existing `JNI_OnLoad`, register the process JavaVM
once with the SDK before starting any HTTP workers. Use Android API 17
or later. The SDK no longer needs the verifier AAR or its initializer.

`ok` below is the registration result for your host's error handling.
The call is unsafe because the SDK relies on a live, process-wide JavaVM.
Use the pointer passed to `JNI_OnLoad`, never a thread's `JNIEnv`.

```rust
let ok = unsafe { rustv_modules::http::install_android_vm(vm.cast()) };
```

Registration is idempotent for that VM. If registration fails, return
`JNI_ERR` from the host's initializer. Without the VM, HTTPS requests
fail when checking the peer. No Activity, application reference or
thread-local environment needs to outlive a request.

The [platform extension](https://developer.android.com/reference/android/net/http/X509TrustManagerExtensions)
checks the chain under the application's network security configuration.
On API 36 and later, the SDK also supplies stapled OCSP data when present.
Rustls checks the certificate name and the TLS handshake signatures.

## Files and tests

- [android.rv](android.rv) sets transport policy and checks the reply's
  declared length and encoding before reading its body.
- [jni.rv](jni.rv) runs each transfer inside one [local JNI frame](frame.rv).
  [SDL_GetAndroidJNIEnv](https://wiki.libsdl.org/SDL3/SDL_GetAndroidJNIEnv)
  obtains the calling worker's environment. Keep references on that thread.
  The [JNI specification](https://docs.oracle.com/en/java/javase/21/docs/specs/jni/functions.html)
  defines the table slots. The
  [Android JNI guidance](https://developer.android.com/training/articles/perf-jni)
  explains local reference lifetime and pending exceptions.
- [jvm_checks.rv](jvm_checks.rv) loads a Linux JDK for the host tests.
  Run `make check-android-http-host JAVA_HOME=/path/to/jdk` to exercise
  the Android transport with checked JNI and the
  [shared socket fixtures](../platform_http/checks.rv). Run
  `make check-android-http-contracts` for generated inputs and
  [Test Lab replay](../../docs/contract-tests.md#check-the-android-client-on-a-linux-jvm).

The Linux JDK exercises platform calls and HTTP framing. Also test the
application on Android to cover SDL thread attachment, lifecycle and
device-specific network policy.
