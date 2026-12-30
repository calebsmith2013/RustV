# Android trust manager fixtures

[Build.java](Build.java) reads the simulated Android API level from a
JVM property. [X509TrustManagerExtensions.java](X509TrustManagerExtensions.java)
checks calls to the platform trust manager overloads.

Run `make check-android-http-contracts` to exercise the JNI adapter on
the host. Testing a device trust store still requires an Android device.
