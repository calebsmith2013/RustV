# Build a native Android app with RustV

Use a RustV function to describe each screen and respond to actions. The
included Java activity draws standard Android views and handles window
insets, text scaling, scrolling and Back. A small JNI library calls the
compiled function. The [example](example/main.rv) needs just a controller
and an [Android manifest](example/AndroidManifest.xml).

## Build the example

Use a Linux host with Python 3.11+, a JDK with `javac` and `jar` on
`PATH` (tested with 21), an installed RustV compiler, and a Rust backend
with the Android standard libraries. The Android SDK, NDK and cross-target
libraries are separate installations. The builder works offline with
SDK platform 35, Build Tools 35.0.1 and NDK r27d. The [Android build
tools](https://developer.android.com/tools) and the backend must be
executable on your host.

Set `ANDROID_HOME` to the SDK directory and `ANDROID_NDK_HOME` to a
specific NDK directory. Use a compatible `rustc` on `PATH` or set `RUSTC`.
With a rustup-managed backend, install the two target libraries with
`rustup target add aarch64-linux-android x86_64-linux-android`. In a
checkout, set `kit=stdlib/android/app`. With a relocated developer SDK,
use the commands below.

```sh
export RUSTV1="$RUSTV_SDK/rustv1"
kit="$RUSTV_SDK/sources/android-app"
python3 "$kit/build.py" "$kit/example" -o build/trail.apk \
  --abi arm64-v8a --abi x86_64
```

The default is `arm64-v8a`. Use `--abi x86_64` for an x86-64 emulator.
Use `--platform` and `--build-tools` for other installed SDK versions.
The builder links shared libraries for API 30 and aligns uncompressed
libraries for [16 KB pages](https://developer.android.com/guide/practices/page-sizes).
It checks alignment before replacing the output.

The APK is unsigned unless you supply **all three** signing options.
For local testing use a dedicated disposable key. The following commands
create one outside your checkout. Keep the directory private. For releases
use an established signing identity and a secure backup of the key. A
different key cannot update an installed app.

```sh
umask 077
keys=$(mktemp -d)
openssl rand -hex 24 >"$keys/pass"
keytool -genkeypair -keystore "$keys/test.p12" -alias test \
  -keyalg RSA -keysize 3072 -validity 30 -dname "CN=Local Android test" \
  -storepass:file "$keys/pass" -keypass:file "$keys/pass"
python3 "$kit/build.py" "$kit/example" -o build/test.apk --abi x86_64 \
  --keystore "$keys/test.p12" --alias test --password-file "$keys/pass"
adb -s "$SERIAL" install -r build/test.apk
adb -s "$SERIAL" shell am start -n org.rustv.trailbook/org.rustv.android.RustVActivity
```

Set `SERIAL` to your test emulator from `adb devices`. Enter a name,
choose **Say hello**, and check that Back returns to the first screen.
To update, reuse the key, alias and password file. The builder expects
the same password for the store and key. It passes the file path to
[apksigner](https://developer.android.com/tools/apksigner).

## Create your own project

Copy the example to a new folder. Change the package, label and version
in `AndroidManifest.xml` and declare a minimum SDK of at least 30.
Keep `android:extractNativeLibs="false"`. The builder takes every top-level
`*.rv` file in filename order, compiles optional `java/` sources, and
packages optional `res/` and `assets/` directories. Each build uses a
temporary directory beside the output APK. The builder supports a single
application manifest and Android platform APIs. It has no Gradle dependency
resolver or AAR merger.

Define exactly one ordinary synchronous entry point.

```rustv
fn android_event(text event, text value) -> text {
    if event == "back" {
        return android_effect("finish", "");
    }
    return android_screen("home", "Trail book") +
        android_heading("Today") +
        android_metric("Distance", "4 km") +
        android_metric("Stops", "3") +
        android_button("refresh", "Refresh");
}
```

The first event is `start` with an empty value. A button or row sends its
action and the current input text, or an empty string without an input.
Back sends `back` and the screen's state name. The default activity sends
`start` again on recreation. Keep state in the event value or restore it
in your host if you need it to survive recreation.

Start a screen with `android_screen(state, caption)` and concatenate
controls. Use the functions in [ui.rv](ui.rv) so arbitrary text, tabs,
percent signs and line breaks remain data.

| Control | Behavior |
| --- | --- |
| `android_heading(title)`, `android_section(title)` | Large or compact accessibility heading |
| `android_text(body)`, `android_note(title, detail)` | Paragraph or inset note |
| `android_code(value)` | Centered, fixed-width text |
| `android_metric(label, value)` | Pairs consecutive values side by side when space permits |
| `android_input(hint, initial)` | One single-line text field per screen, limited to 4,096 UTF-16 units |
| `android_button(action, label)`, `android_secondary(action, label)` | Primary or secondary action |
| `android_row(action, title, detail)` | Tappable row with a disclosure indicator |
| `android_progress(label)` | Indeterminate progress indicator |

A reply may instead be a single `android_effect(action, argument)`. The
default activity implements `finish`. Subclass `org.rustv.android.RustVActivity`
to implement additional platform operations. Override `onEffect` with
explicitly supported names, delegate the rest to `super`, and call
`send(action, value)` on the UI thread with the result. Use `palette()`
for colors and `rowIcon(action)` for optional local icons. Change the
manifest's activity name to your subclass. A worker can use
`Bridge.dispatch(action, value)` directly for a plain text reply.

## Runtime notices

The builder includes RustV's GPLv3 text, runtime exception and credits in
`assets/rustv-notices/` before alignment and optional signing. The source kit
includes the same files. See `RUNTIME-EXCEPTION.md` for the terms for
independent applications. Keep any third-party notices your app needs.

## Limits and verification

The controller uses the compiler's `emit-sync --inline` subset. Keep
blocking work off the UI thread. JNI receives UTF-8 byte arrays and
checks limits of 128 bytes for the action, 65,536 bytes for the value and
262,144 bytes for the reply. A screen contains at most 128 records
including its header. Invalid replies raise an exception. Never render an
untrusted string as a complete reply or turn an effect into a shell command.

In a source checkout, run `python3 tests/sdk/android_app.py` with `RUSTV1`
and `RUSTC` set. It stages and moves the kit, checks its files and runs a
host JVM test with checked JNI. Add `--apk` for both Android ABIs. The
tests run locally and do not install anything on a device.

## Check screens on Android

Run a trusted [screen script](example/checks/navigation.rv) against the
actual Android views. Use an unlocked test emulator or a dedicated test
device with API 30 or later. Provide the Android tools listed above and
put `adb` on your `PATH`. Select the exact device from `adb devices`.

```sh
python3 "$kit/test.py" "$kit/example" "$kit/example/checks/navigation.rv" \
  --serial "$SERIAL"
```

Keep scripts in a separate directory such as `checks/`. Put commands
inside a normal RustV `fn main()`. The driver runs the script on the
host first, then executes its steps in order on the Android UI thread.
Use fixtures for values and keep secrets out of test scripts. The first
failed check reports the step number.

| Command | Purpose |
| --- | --- |
| `expect_screen(state)` | Check the active RustV screen name |
| `expect_text(label)` | Find an exact text label in the rendered view tree |
| `enter_text(value)` | Fill the current text field |
| `tap_text(label)` | Activate the first matching button or row by label |
| `press_back()` | Invoke the activity's Back handler |
| `send_event(action, value)` | Simulate an incoming event or a platform callback |
| `expect_effect(action, value)` | Check and consume the recorded platform operation |

The driver builds a test-only APK under a random package name with a
disposable key. It uses only top-level RustV sources from the project
and a test activity with no requested permissions. It omits the project's
manifest, Java extensions, resources and release signing identity. Effects
are recorded, so a test can assert an operation such as opening a link
without performing it. Check real platform integration separately.

The script can produce up to 1,024 commands and 1 MiB of data. Avoid
unrelated standard output. The driver uses `adb install -R -t` to prohibit
replacement and tries to remove the temporary package after either success
or failure. Keep the device connected until removal finishes. If interrupted,
look for the generated `org.rustv.probe.p…` package on that test device.
