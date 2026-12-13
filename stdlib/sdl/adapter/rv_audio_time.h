// RustV-SDL, an independent port based on SDL 3.4.14.
// Original SDL copyright (C) 1997-2026 Sam Lantinga <slouken@libsdl.org>.
// SPDX-License-Identifier: Zlib
// See ../LICENSE.txt.

#include "rustv_sdl.h"

static Sint64 GetAudioStreamResampleRate(SDL_AudioStream *stream, int from, Sint64 phase)
{
    return rv_sdl_queue_rate((Uint64)from, (Uint64)stream->dst_spec.freq, stream->freq_ratio, phase);
}

// Keep queue traversal under SDL's stream lock. Only advance the caller's
// local phase here. A later read updates the real playback position.
static Sint64 NextAudioStreamIter(SDL_AudioStream *stream, void **iter, Sint64 *phase,
                                  SDL_AudioSpec *spec, int **map, bool *flushed)
{
    SDL_AudioSpec source;
    int *mapping;
    bool end;
    const size_t size = SDL_NextAudioQueueIter(stream->queue, iter, &source, &mapping, &end);
    if (spec) *spec = source;
    if (map) *map = mapping;
    if (flushed) *flushed = end;
    const rv_SdlChannels input = { source.format, (Uint64)source.channels };
    const Sint64 rate = GetAudioStreamResampleRate(stream, source.freq, *phase);
    const rv_SdlResampled next = rv_sdl_queue_output(input, size == SDL_SIZE_MAX ? SDL_MAX_UINT64 : (Uint64)size,
                                                     end, rate, *phase, (Uint64)SDL_GetResamplerPaddingFrames(rate));
    *phase = next.p_offset;
    return next.p_frames;
}
