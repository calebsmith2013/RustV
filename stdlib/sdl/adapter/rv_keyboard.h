// RustV-SDL, an independent port based on SDL 3.4.14.
// Original SDL copyright (C) 1997-2026 Sam Lantinga <slouken@libsdl.org>.
// SPDX-License-Identifier: Zlib
// See ../LICENSE.txt.

#include "rustv_sdl.h"

SDL_Keycode SDL_GetKeyFromScancode(SDL_Scancode scancode, SDL_Keymod modstate, bool key_event)
{
    SDL_Keyboard *keyboard = &SDL_keyboard;
    if (!key_event) {
        return SDL_GetKeymapKeycode(keyboard->keymap, scancode, modstate);
    }
    SDL_Keymap *keymap = SDL_GetCurrentKeymap(false);
    bool french = (keyboard->keycode_options & KEYCODE_OPTION_FRENCH_NUMBERS) && keymap && keymap->french_numbers;
    SDL_Keymod lookup = (SDL_Keymod)rv_sdl_key_event_modifiers(scancode, french);
    SDL_Keycode key = SDL_GetKeymapKeycode(keymap, scancode, lookup);
    if (keyboard->keycode_options & KEYCODE_OPTION_HIDE_NUMPAD) {
        key = (SDL_Keycode)rv_sdl_key_numpad(key, (modstate & SDL_KMOD_NUM) != 0);
    }
    return key;
}

static bool RV_UpdateKeySource(SDL_Keyboard *keyboard, SDL_Scancode scancode, Uint8 source, bool down, bool *repeat)
{
    rv_SdlKeyChange change = rv_sdl_key_transition(keyboard->keysource[scancode], source,
                                                  keyboard->keystate[scancode], down);
    if (down || change.p_send) {
        keyboard->keysource[scancode] = (Uint8)change.p_sources;
    }
    if (change.p_send) {
        keyboard->keystate[scancode] = down;
        *repeat = change.p_repeat;
    }
    return change.p_send;
}
