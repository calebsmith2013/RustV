// RustV-SDL, an independent port based on SDL 3.4.14.
// Original SDL copyright (C) 1997-2026 Sam Lantinga <slouken@libsdl.org>.
// SPDX-License-Identifier: Zlib
// See ../LICENSE.txt.

#include "SDL_internal.h"
#include "rustv_sdl.h"

bool SDL_MixAudio(Uint8 *dst, const Uint8 *src, SDL_AudioFormat format, Uint32 len, float volume)
{
    const RustV_Buffer output = {dst, len};
    const RustV_View input = {src, len};
    if (!rv_sdl_mix_audio(output, input, format, volume)) {
        return SDL_SetError("SDL_MixAudio(): unknown audio format");
    }
    return true;
}
