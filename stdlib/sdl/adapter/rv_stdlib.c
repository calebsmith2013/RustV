// RustV-SDL, an independent port based on SDL 3.4.14.
// Original SDL copyright (C) 1997-2026 Sam Lantinga <slouken@libsdl.org>.
// SPDX-License-Identifier: Zlib
// See ../LICENSE.txt.

#include "SDL_internal.h"
#include "rustv_sdl.h"

/* Preserve the original lazy seed and performance counter behavior. */
static Uint64 default_state;
static bool initialized;

void SDLCALL SDL_srand(Uint64 seed)
{
    default_state = seed ? seed : SDL_GetPerformanceCounter();
    initialized = true;
}

static Uint64 *default_stream(void)
{
    if (!initialized) {
        SDL_srand(0);
    }
    return &default_state;
}

Uint32 SDLCALL SDL_rand_bits_r(Uint64 *state)
{
    if (!state) {
        return 0;
    }
    const rv_SdlRandom next = rv_sdl_rand_bits(*state);
    *state = next.p_state;
    return (Uint32)next.p_word;
}

Sint32 SDLCALL SDL_rand_r(Uint64 *state, Sint32 n)
{
    if (!state) {
        return 0;
    }
    const rv_SdlRandom next = rv_sdl_rand(*state, n);
    *state = next.p_state;
    return (Sint32)next.p_word;
}

float SDLCALL SDL_randf_r(Uint64 *state)
{
    if (!state) {
        return 0.0f;
    }
    const rv_SdlRandomFloat next = rv_sdl_randf(*state);
    *state = next.p_state;
    return next.p_value;
}

Uint32 SDLCALL SDL_rand_bits(void)
{
    return SDL_rand_bits_r(default_stream());
}

Sint32 SDLCALL SDL_rand(Sint32 n)
{
    return SDL_rand_r(default_stream(), n);
}

float SDLCALL SDL_randf(void)
{
    return SDL_randf_r(default_stream());
}

Uint16 SDLCALL SDL_crc16(Uint16 crc, const void *data, size_t len)
{
    const RustV_View bytes = {(const Uint8 *)data, len};
    return (Uint16)rv_sdl_crc16(crc, bytes);
}

Uint32 SDLCALL SDL_crc32(Uint32 crc, const void *data, size_t len)
{
    const RustV_View bytes = {(const Uint8 *)data, len};
    return (Uint32)rv_sdl_crc32(crc, bytes);
}

Uint32 SDLCALL SDL_murmur3_32(const void *data, size_t len, Uint32 seed)
{
    const RustV_View bytes = {(const Uint8 *)data, len};
    return (Uint32)rv_sdl_murmur3(bytes, seed);
}
