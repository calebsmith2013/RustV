// RustV-SDL, an independent port based on SDL 3.4.14.
// Original SDL copyright (C) 1997-2026 Sam Lantinga <slouken@libsdl.org>.
// SPDX-License-Identifier: Zlib
// See ../LICENSE.txt.

        if (!RV_UpdateKeySource(keyboard, scancode, source, down, &repeat)) {
            return false;
        }
