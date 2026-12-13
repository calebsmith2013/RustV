// RustV-SDL, an independent port based on SDL 3.4.14.
// Original SDL copyright (C) 1997-2026 Sam Lantinga <slouken@libsdl.org>.
// SPDX-License-Identifier: Zlib
// See ../LICENSE.txt.

#include "SDL_internal.h"
#include "rustv_sdl.h"

static bool wave_error(Uint64 code)
{
    const RustV_View text = rv_sdl_wave_message(code);
    return SDL_SetError("%.*s", (int)text.size, (const char *)text.data);
}

static RustV_View wave_hint(const char *name)
{
    const char *value = SDL_GetHint(name);
    const RustV_View view = { (const Uint8 *)value, value ? SDL_strlen(value) : 0 };
    return view;
}

// SDL_IOStream can supply part of a request without reaching EOF.
// A stalled or failed reader must never produce a successful short clip.
static bool wave_read(SDL_IOStream *src, Uint8 *dest, size_t wanted, size_t *got)
{
    *got = 0;
    while (*got < wanted) {
        const size_t count = SDL_ReadIO(src, dest + *got, wanted - *got);
        const SDL_IOStatus status = SDL_GetIOStatus(src);
        if (count > wanted - *got) return SDL_SetError("Invalid WAVE read length");
        *got += count;
        if (status == SDL_IO_STATUS_EOF) break;
        if (status != SDL_IO_STATUS_READY || !count) {
            if (!SDL_GetError()[0]) SDL_SetError("Could not read WAVE stream");
            return false;
        }
    }
    return true;
}

// A stream may not know its own length. Grow in proportion to bytes read
// instead of immediately reserving a declared, possibly absent, data chunk.
static bool wave_samples(SDL_IOStream *src, const rv_SdlWaveScan *scan, Uint8 **input, size_t *size)
{
    const size_t wanted = (size_t)scan->p_size;
    size_t capacity = 0;
    if (wanted && SDL_SeekIO(src, (Sint64)scan->p_data, SDL_IO_SEEK_SET) != (Sint64)scan->p_data) {
        return SDL_SetError("Could not seek to WAVE data");
    }
    while (*size < wanted) {
        size_t request = wanted - *size;
        if (!scan->p_total) {
            const size_t step = SDL_max(capacity, 65536);
            request = SDL_min(step, request);
        }
        capacity = *size + request;
        Uint8 *buffer = (Uint8 *)SDL_realloc(*input, capacity);
        if (!buffer) return false;
        *input = buffer;
        size_t got;
        if (!wave_read(src, buffer + *size, request, &got)) return false;
        *size += got;
        if (got < request) break;
    }
    return true;
}

static bool wave_stream(SDL_IOStream *src, SDL_AudioSpec *spec, Uint8 **audio_buf,
                        Uint32 *audio_len, Sint64 *resume)
{
    unsigned int limit = 10000;
    const char *hint = SDL_GetHint(SDL_HINT_WAVE_CHUNK_LIMIT);
    if (hint && SDL_sscanf(hint, "%u", &limit) != 1) limit = 10000;
    const Uint64 policy = rv_sdl_wave_hints(wave_hint(SDL_HINT_WAVE_RIFF_CHUNK_SIZE),
                                           wave_hint(SDL_HINT_WAVE_TRUNCATION),
                                           wave_hint(SDL_HINT_WAVE_FACT_CHUNK));
    const Sint64 total = SDL_GetIOSize(src);
    const Sint64 start = SDL_TellIO(src);
    if (start < 0) return SDL_SetError("Could not seek in WAVE stream");

    *resume = start;
    rv_SdlWaveScan scan = rv_sdl_wave_begin((Uint64)start, total > 0 ? (Uint64)total : 0, limit, policy);
    while (scan.p_want) {
        Uint8 header[8];
        RustV_View part = { header, 0 };
        if (scan.p_want > sizeof(header)) return wave_error(1);
        if (SDL_SeekIO(src, (Sint64)scan.p_at, SDL_IO_SEEK_SET) == (Sint64)scan.p_at) {
            size_t got;
            if (!wave_read(src, header, (size_t)scan.p_want, &got)) return false;
            part.size = got;
        }
        scan = rv_sdl_wave_step(scan, part);
    }
    *resume = (Sint64)scan.p_position;
    if (scan.p_error) return wave_error(scan.p_error);

    // A WAVE format holds at most 256 addressable predictors.
    Uint8 format[1046];
    RustV_View fmt = { format, 0 };
    *resume = (Sint64)scan.p_fmt;
    if (scan.p_fmt_size > sizeof(format)) return wave_error(1);
    if (SDL_SeekIO(src, *resume, SDL_IO_SEEK_SET) == *resume) {
        size_t got;
        if (!wave_read(src, format, (size_t)scan.p_fmt_size, &got)) return false;
        fmt.size = got;
    }
    rv_SdlWave plan = rv_sdl_wave_plan(scan, fmt, scan.p_size);
    if (plan.p_error) return wave_error(plan.p_error);

    Uint8 *input = NULL;
    size_t got = 0;
    *resume = (Sint64)scan.p_data;
    if (!wave_samples(src, &scan, &input, &got)) {
        SDL_free(input);
        return false;
    }
    if (got != scan.p_size) {
        plan = rv_sdl_wave_plan(scan, fmt, got);
        if (plan.p_error) {
            SDL_free(input);
            return wave_error(plan.p_error);
        }
    }
    Uint8 *samples = NULL;
    if (plan.p_size) {
        if (!plan.p_per) {
            // PCM and companded samples can expand in place, back to front.
            if (plan.p_size > got) {
                Uint8 *larger = (Uint8 *)SDL_realloc(input, (size_t)plan.p_size);
                if (!larger) {
                    SDL_free(input);
                    return false;
                }
                input = larger;
            }
            samples = input;
        } else {
            samples = (Uint8 *)SDL_malloc((size_t)plan.p_size);
            if (!samples) {
                SDL_free(input);
                return false;
            }
        }
        const RustV_View source = { input, got };
        const RustV_Buffer output = { samples, plan.p_size };
        const Uint64 error = rv_sdl_wave_decode(output, scan, fmt, source);
        if (samples == input) input = NULL;
        if (error) {
            SDL_free(input);
            SDL_free(samples);
            return wave_error(error);
        }
    }
    SDL_free(input);
    *resume = (Sint64)scan.p_resume;
    spec->format = (SDL_AudioFormat)plan.p_format;
    spec->channels = (int)plan.p_channels;
    spec->freq = (int)plan.p_rate;
    *audio_buf = samples;
    *audio_len = (Uint32)plan.p_size;
    return true;
}

static void wave_clear(SDL_AudioSpec *spec, Uint8 **buf, Uint32 *length)
{
    if (spec) SDL_zerop(spec);
    if (buf) *buf = NULL;
    if (length) *length = 0;
}

bool SDL_LoadWAV_IO(SDL_IOStream *src, bool closeio, SDL_AudioSpec *spec, Uint8 **audio_buf, Uint32 *audio_len)
{
    bool ok = false;
    wave_clear(spec, audio_buf, audio_len);
    if (!src) {
        SDL_InvalidParamError("src");
    } else if (!spec) {
        SDL_InvalidParamError("spec");
    } else if (!audio_buf) {
        SDL_InvalidParamError("audio_buf");
    } else if (!audio_len) {
        SDL_InvalidParamError("audio_len");
    } else {
        Sint64 resume = -1;
        ok = wave_stream(src, spec, audio_buf, audio_len, &resume);
        if (!closeio && resume >= 0) SDL_SeekIO(src, resume, SDL_IO_SEEK_SET);
    }
    if (closeio && src) SDL_CloseIO(src);
    return ok;
}

bool SDL_LoadWAV(const char *path, SDL_AudioSpec *spec, Uint8 **audio_buf, Uint32 *audio_len)
{
    SDL_IOStream *src = SDL_IOFromFile(path, "rb");
    if (src) return SDL_LoadWAV_IO(src, true, spec, audio_buf, audio_len);
    wave_clear(spec, audio_buf, audio_len);
    return false;
}
