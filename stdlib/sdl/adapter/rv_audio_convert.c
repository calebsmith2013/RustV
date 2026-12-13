// RustV-SDL, an independent port based on SDL 3.4.14.
// Original SDL copyright (C) 1997-2026 Sam Lantinga <slouken@libsdl.org>.
// SPDX-License-Identifier: Zlib
// See ../LICENSE.txt.

#include "SDL_internal.h"
#include "audio/SDL_sysaudio.h"
#include "rustv_sdl.h"

// Select SDL's rounding convention. All arithmetic and sample loads run
// in RustV, including the direction of in-place expansion and contraction.
static SDL_AtomicInt rounding;

void SDL_ChooseAudioConverters(void)
{
    int mode = 0;
#ifdef SDL_SSE2_INTRINSICS
    if (SDL_HasSSE2()) {
        mode = 1;
    }
#endif
#ifdef SDL_NEON_INTRINSICS
    if (SDL_HasNEON()) {
        mode = 2;
    }
#endif
    SDL_SetAtomicInt(&rounding, mode);
}

static void convert_samples(void *dst, const void *src, int count, SDL_AudioFormat from, SDL_AudioFormat to)
{
    bool ok;
    if (count <= 0) {
        return;
    }
    const RustV_Buffer output = {(Uint8 *)dst, (Uint64)count * SDL_AUDIO_BYTESIZE(to)};
    const RustV_View input = {(const Uint8 *)src, (Uint64)count * SDL_AUDIO_BYTESIZE(from)};
    ok = rv_sdl_convert_samples(output, input, from, to, SDL_GetAtomicInt(&rounding));
    SDL_assert(ok);
    (void)ok;
}

void ConvertAudioToFloat(float *dst, const void *src, int count, SDL_AudioFormat from)
{
    convert_samples(dst, src, count, from, SDL_AUDIO_F32);
}

void ConvertAudioFromFloat(void *dst, const float *src, int count, SDL_AudioFormat to)
{
    convert_samples(dst, src, count, SDL_AUDIO_F32, to);
}

void ConvertAudioSwapEndian(void *dst, const void *src, int count, int bitsize)
{
    bool ok;
    if (count <= 0) {
        return;
    }
    const Uint64 width = (Uint64)bitsize / 8;
    const RustV_Buffer output = {(Uint8 *)dst, (Uint64)count * width};
    const RustV_View input = {(const Uint8 *)src, (Uint64)count * width};
    ok = rv_sdl_swap_audio(output, input, width);
    SDL_assert(ok);
    (void)ok;
}

SDL_COMPILE_TIME_ASSERT(audio_channel_map_int, sizeof(int) == 4);

static RustV_View channel_map(const int *map, int channels)
{
    const RustV_View view = {(const Uint8 *)map, map ? (Uint64)channels * sizeof(*map) : 0};
    return view;
}

bool SDL_ChannelMapIsBogus(const int *map, int channels)
{
    return map && channels > 0 && rv_sdl_channel_map(channel_map(map, channels), channels) == 0xffffffff;
}

bool SDL_ChannelMapIsDefault(const int *map, int channels)
{
    return !map || channels <= 0 || rv_sdl_default_channels(channel_map(map, channels), channels);
}

void ConvertAudio(int frames, const void *src, SDL_AudioFormat src_format, int src_channels, const int *src_map,
                  void *dst, SDL_AudioFormat dst_format, int dst_channels, const int *dst_map, void *scratch, float gain)
{
    bool sse3 = false;
    bool ok;
    if (frames <= 0) {
        return;
    }
#ifdef SDL_SSE3_INTRINSICS
    sse3 = SDL_HasSSE3();
#endif
    const rv_SdlChannels from = {src_format, (Uint64)src_channels};
    const rv_SdlChannels to = {dst_format, (Uint64)dst_channels};
    const RustV_View input = {(const Uint8 *)src, (Uint64)frames * src_channels * SDL_AUDIO_BYTESIZE(src_format)};
    const RustV_Buffer output = {(Uint8 *)dst, (Uint64)frames * dst_channels * SDL_AUDIO_BYTESIZE(dst_format)};
    // SDL supplies scratch or guarantees the output can hold every intermediate frame.
    // A direct copy or endian change only touches the actual destination range.
    const Uint64 work_size = (Uint64)frames * SDL_max(src_channels, dst_channels) * sizeof(float);
    const RustV_Buffer work = {(Uint8 *)(scratch ? scratch : dst), work_size};
    ok = rv_sdl_convert_audio(output, input, work, from, to, channel_map(src_map, src_channels),
                              channel_map(dst_map, dst_channels), gain, SDL_GetAtomicInt(&rounding), sse3);
    SDL_assert(ok);
    (void)ok;
}
