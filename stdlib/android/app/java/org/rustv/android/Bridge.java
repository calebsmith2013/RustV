// SPDX-License-Identifier: GPL-3.0-only
package org.rustv.android;

import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;

/** An ordinary RustV android_event(text, text) callback. No Android classes required. */
public final class Bridge {
    static { System.loadLibrary("rustv_app"); }

    private Bridge() {}

    // JNI checks the byte counts independently. A null reply signals a failed call.
    static native byte[] event(byte[] action, byte[] value);

    public static String dispatch(String action, String value) {
        if (action.length() > 128 || value.length() > 65536) {
            throw new IllegalArgumentException("RustV event exceeds the character limit");
        }
        byte[] raw = event(action.getBytes(StandardCharsets.UTF_8), value.getBytes(StandardCharsets.UTF_8));
        if (raw == null) throw new IllegalStateException("RustV event failed or exceeded its byte budget");
        return new String(raw, StandardCharsets.UTF_8);
    }

    static final class Line {
        final String kind, key, label, detail;

        Line(String text) {
            String[] fields = text.split("\t", -1);
            if (fields.length != 4) throw new IllegalArgumentException("Malformed RustV control");
            kind = fields[0];
            key = decode(fields[1]);
            label = decode(fields[2]);
            detail = decode(fields[3]);
        }

        private static String decode(String value) {
            return value.replace("%09", "\t").replace("%0D", "\r").replace("%0A", "\n").replace("%25", "%");
        }
    }

    static List<Line> parse(String screen) {
        if (!screen.endsWith("\n")) throw new IllegalArgumentException("Incomplete RustV reply");
        String[] rows = screen.substring(0, screen.length() - 1).split("\n", 129);
        if (rows.length > 128) throw new IllegalArgumentException("Too many RustV controls");
        List<Line> result = new ArrayList<>(rows.length);
        for (String row : rows) result.add(new Line(row));
        Line first = result.get(0);
        if (!first.kind.equals("screen") && !(first.kind.equals("effect") && rows.length == 1)) {
            throw new IllegalArgumentException("Expected one RustV screen or effect");
        }
        return Collections.unmodifiableList(result);
    }
}
