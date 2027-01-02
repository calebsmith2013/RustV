# JNI event checks

Run `python3 tests/sdk/android_app.py --rustv1 build/rustv1` from the repository root. It compiles [BridgeCheck](BridgeCheck.java) and the sample controller, then runs them with JVM checks enabled. Add `--apk` with the [Android toolchain](../../../stdlib/android/app/README.md) installed to check both ABIs.
