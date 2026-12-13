// RustV-SDL, an independent port based on SDL 3.4.14.
// Original SDL copyright (C) 1997-2026 Sam Lantinga <slouken@libsdl.org>.
// SPDX-License-Identifier: Zlib
// See ../LICENSE.txt.

SDL_Keycode SDL_GetKeyFromName(const char *name)
{
    if (!name) {
        return SDLK_UNKNOWN;
    }
    RustV_View view = { (const Uint8 *)name, SDL_strlen(name) };
    SDL_Keycode key = (SDL_Keycode)rv_sdl_key_character(view);
    if (key != SDLK_UNKNOWN) {
        SDL_Keymap *keymap = SDL_GetCurrentKeymap(false);
        SDL_Keymod modifiers;
        SDL_Scancode code = SDL_GetKeymapScancode(keymap, key, &modifiers);
        if (code != SDL_SCANCODE_UNKNOWN && (modifiers & (SDL_KMOD_SHIFT | SDL_KMOD_CAPS))) {
            return SDL_GetKeymapKeycode(keymap, code, SDL_KMOD_NONE);
        }
        return key;
    }
    for (SDL_Keycode i = 0; i < SDL_arraysize(SDL_extended_key_names); ++i) {
        if (SDL_strcasecmp(name, SDL_extended_key_names[i]) == 0) {
            return (i + 1) | SDLK_EXTENDED_MASK;
        }
    }
    return SDL_GetKeyFromScancode(SDL_GetScancodeFromName(name), SDL_KMOD_NONE, false);
}
