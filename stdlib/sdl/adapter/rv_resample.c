// RustV-SDL, an independent port based on SDL 3.4.14.
// Original SDL copyright (C) 1997-2026 Sam Lantinga <slouken@libsdl.org>.
// SPDX-License-Identifier: Zlib
// See ../LICENSE.txt.

#include "SDL_internal.h"
#include "audio/SDL_sysaudio.h"
#include "audio/SDL_audioresample.h"
#include "rustv_sdl.h"

// Preserve the build's SDL history size even with CPU features disabled.
#if defined(SDL_SSE_INTRINSICS) || defined(SDL_NEON_INTRINSICS)
#define FILTER_WING 6
#else
#define FILTER_WING 5
#endif

static Uint8 table[FILTER_WING * 256];
static int order;

void SDL_SetupAudioResampler(void)
{
    static SDL_InitState init;
    if (SDL_ShouldInit(&init)) {
        const RustV_Buffer output = {table, sizeof(table)};
        const bool ok = rv_sdl_resample_filter(output, FILTER_WING);
#ifdef SDL_SSE_INTRINSICS
        if (SDL_HasSSE()) order = 1;
#endif
#ifdef SDL_NEON_INTRINSICS
        if (SDL_HasNEON()) order = 2;
#endif
        SDL_assert(ok);
        SDL_SetInitialized(&init, ok);
    }
}

Sint64 SDL_GetResampleRate(int from, int to)
{
    return rv_sdl_resample_rate(from, to);
}

int SDL_GetResamplerHistoryFrames(void)
{
    return FILTER_WING + 1;
}

int SDL_GetResamplerPaddingFrames(Sint64 rate)
{
    return rate ? SDL_GetResamplerHistoryFrames() : 0;
}

Sint64 SDL_GetResamplerInputFrames(Sint64 frames, Sint64 rate, Sint64 offset)
{
    return rv_sdl_resample_input(frames, rate, offset);
}

Sint64 SDL_GetResamplerOutputFrames(Sint64 frames, Sint64 rate, Sint64 *offset)
{
    const rv_SdlResampled result = rv_sdl_resample_output(frames, rate, *offset);
    *offset = result.p_offset;
    return result.p_frames;
}

void SDL_ResampleAudio(int channels, const float *src, int inframes, float *dst, int outframes,
                       Sint64 rate, Sint64 *offset)
{
    const Uint64 stride = (Uint64)channels * sizeof(float);
    const RustV_View filter = {table, sizeof(table)};
    const RustV_View input = {(const Uint8 *)(src - FILTER_WING * channels),
                              ((Uint64)inframes + 2 * FILTER_WING) * stride};
    const RustV_Buffer output = {(Uint8 *)dst, (Uint64)outframes * stride};
    const rv_SdlResampled result = rv_sdl_resample(output, input, filter, channels, rate, *offset, order);
    SDL_assert(result.p_frames == outframes);
    *offset = result.p_offset;
}
