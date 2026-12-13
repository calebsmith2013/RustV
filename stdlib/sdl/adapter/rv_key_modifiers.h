// RustV-SDL, an independent port based on SDL 3.4.14.
// Original SDL copyright (C) 1997-2026 Sam Lantinga <slouken@libsdl.org>.
// SPDX-License-Identifier: Zlib
// See ../LICENSE.txt.

    if (!(flags & KEYBOARD_IGNOREMODIFIERS) && !repeat) {
        keyboard->modstate = (SDL_Keymod)rv_sdl_key_state(keyboard->modstate, keycode, down);
    }
