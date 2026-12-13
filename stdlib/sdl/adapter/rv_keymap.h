// RustV-SDL, an independent port based on SDL 3.4.14.
// Original SDL copyright (C) 1997-2026 Sam Lantinga <slouken@libsdl.org>.
// SPDX-License-Identifier: Zlib
// See ../LICENSE.txt.

#include "rustv_sdl.h"

SDL_COMPILE_TIME_ASSERT(rv_keymod, sizeof(SDL_Keymod) == 2);
SDL_COMPILE_TIME_ASSERT(rv_keycode, sizeof(SDL_Keycode) == 4 && SDLK_SCANCODE_MASK == 0x40000000);
SDL_COMPILE_TIME_ASSERT(rv_scancode, SDL_SCANCODE_COUNT == 512 && SDL_SCANCODE_A == 4 &&
                        SDL_SCANCODE_ENDCALL == 290);

static SDL_Keymod NormalizeModifierStateForKeymap(SDL_Keymod modstate)
{
    return (SDL_Keymod)rv_sdl_key_normalize(modstate);
}

static SDL_Keycode SDL_GetDefaultKeyFromScancode(SDL_Scancode scancode, SDL_Keymod modstate)
{
    CHECK_PARAM(((int)scancode) < SDL_SCANCODE_UNKNOWN || scancode >= SDL_SCANCODE_COUNT) {
        SDL_InvalidParamError("scancode");
        return SDLK_UNKNOWN;
    }
#ifdef SDL_PLATFORM_APPLE
    const bool apple = true;
#else
    const bool apple = false;
#endif
    return (SDL_Keycode)rv_sdl_key_default(scancode, modstate, apple);
}

static SDL_Scancode SDL_GetDefaultScancodeFromKey(SDL_Keycode key, SDL_Keymod *modstate)
{
    rv_SdlKeyStroke stroke = rv_sdl_key_reverse(key);
    if (modstate) {
        *modstate = (SDL_Keymod)stroke.p_modifiers;
    }
    return (SDL_Scancode)stroke.p_code;
}

SDL_Keycode SDL_GetKeymapKeycode(SDL_Keymap *keymap, SDL_Scancode scancode, SDL_Keymod modstate)
{
    if (keymap) {
        SDL_Keymod levels[11];
        RustV_Buffer out = { (Uint8 *)levels, sizeof(levels) };
        int count = (int)rv_sdl_key_candidates(out, modstate);
        for (int i = 0; i < count; ++i) {
            Uint32 key = ((Uint32)levels[i] << 16) | scancode;
            const void *value;
            if (SDL_FindInHashTable(keymap->scancode_to_keycode, (void *)(uintptr_t)key, &value)) {
                return (SDL_Keycode)(uintptr_t)value;
            }
        }
    }
    return SDL_GetDefaultKeyFromScancode(scancode, modstate);
}
