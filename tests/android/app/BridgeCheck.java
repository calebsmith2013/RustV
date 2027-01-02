// SPDX-License-Identifier: GPL-3.0-only
package org.rustv.android;

import java.util.Arrays;
import java.util.List;
import java.util.concurrent.atomic.AtomicReference;

/** Exercise the same JNI slots as the APK with -Xcheck:jni on a host JVM. */
public final class BridgeCheck {
    static void require(boolean ok) {
        if (!ok) throw new AssertionError("unexpected bridge result");
    }

    static void check() {
        String name = "山 🌙 \u0000 %09 %0A %25 \r\t\nbutton\tinjected\ttext\t";
        List<Bridge.Line> view = Bridge.parse(Bridge.dispatch("greet", name));
        require(view.size() == 4);
        require(view.get(0).key.equals("welcome"));
        require(view.get(1).label.equals("Hello, " + name + "!"));
        require(view.get(3).key.equals("start"));
    }

    public static void main(String[] args) throws Exception {
        byte[] empty = new byte[0];
        require(Bridge.event(null, empty) == null);
        require(Bridge.event(empty, null) == null);
        require(Bridge.event(new byte[]{(byte) 0xff}, empty) == null);
        require(Bridge.event(new byte[129], empty) == null);
        require(Bridge.event(empty, new byte[65537]) == null);
        require(Bridge.event(new byte[128], new byte[65536]) != null);
        require(Bridge.parse(Bridge.dispatch("back", "home")).get(0).key.equals("finish"));
        require(Bridge.parse(Bridge.dispatch("greet", "")).get(1).label.equals("Hello, friend!"));
        for (String invalid : Arrays.asList("", "screen", "x\t\t\t\n",
                "effect\tfinish\t\t\nbutton\tx\ty\t\n", "screen\troot\t\t\n".repeat(129))) {
            try { Bridge.parse(invalid); throw new AssertionError("unexpected acceptance"); }
            catch (IllegalArgumentException expected) { /* invalid data */ }
        }
        AtomicReference<Throwable> problem = new AtomicReference<>();
        Thread[] workers = new Thread[4];
        for (int i = 0; i < workers.length; i++) {
            workers[i] = new Thread(() -> {
                try { for (int run = 0; run < 250; run++) check(); }
                catch (Throwable ex) { problem.set(ex); }
            });
            workers[i].start();
        }
        for (Thread worker : workers) worker.join();
        if (problem.get() != null) throw new AssertionError(problem.get());
        System.out.println("RustV Android event bridge passed");
    }
}
