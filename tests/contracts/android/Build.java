// SPDX-License-Identifier: GPL-3.0-only
package android.os;

// Host tests run the two public overloads in separate checked VMs.
public final class Build {
    public static final class VERSION {
        public static final int SDK_INT = Integer.getInteger("rustv.api");
    }
}
