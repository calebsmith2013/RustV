// RustV-SDL, an independent port based on SDL 3.4.14.
// Original SDL copyright (C) 1997-2026 Sam Lantinga <slouken@libsdl.org>.
// SPDX-License-Identifier: Zlib
// See ../LICENSE.txt.

#include "rustv_sdl.h"

SDL_COMPILE_TIME_ASSERT(rv_queue_maps, sizeof(int) == 4 && SDL_MAX_CHANNELMAP_CHANNELS == 8);

// The original SDL pools own the links and invoke release callbacks. No
// pointer to a retired track can survive a call to DestroyAudioTrack.
static size_t WriteToAudioTrack(SDL_AudioTrack *track, const Uint8 *data, size_t len)
{
    const RustV_Buffer out = { track->data, track->capacity };
    const RustV_View input = { data, len };
    const size_t n = (size_t)rv_sdl_queue_append(out, track->tail, track->flushed, input);
    track->tail += n;
    return n;
}

// Do not enter a create-and-retry loop when even a single frame cannot
// fit in a chunk. Each allocation below must make forward progress.
bool SDL_WriteToAudioQueue(SDL_AudioQueue *queue, const SDL_AudioSpec *spec, const int *map,
                           const Uint8 *data, size_t len)
{
    if (!len) return true;
    if (!queue || !spec || !data || len > SDL_SIZE_MAX / 2) return SDL_SetError("Invalid audio write");
    const rv_SdlChannels layout = { spec->format, (Uint64)spec->channels };
    const size_t size = queue->chunk_pool.block_size;
    if (size < sizeof(void *) || size > SDL_SIZE_MAX / 2 || rv_sdl_queue_history_size(layout, 1, size) > size) {
        return SDL_SetError("Audio frame does not fit in a queue chunk");
    }
    SDL_AudioTrack *tail = queue->tail;
    if (tail && SDL_AudioSpecsEqual(&tail->spec, spec, tail->chmap, map)) {
        const size_t n = WriteToAudioTrack(tail, data, len);
        data += n;
        len -= n;
    }
    while (len) {
        SDL_AudioTrack *next = CreateChunkedAudioTrack(queue, spec, map);
        if (!next) return false;
        const size_t n = WriteToAudioTrack(next, data, len);
        if (!n) {
            DestroyAudioTrack(queue, next);
            return SDL_SetError("Could not append to audio queue");
        }
        SDL_AddTrackToAudioQueue(queue, next);
        data += n;
        len -= n;
    }
    return true;
}

size_t SDL_NextAudioQueueIter(SDL_AudioQueue *queue, void **cursor, SDL_AudioSpec *spec,
                              int **map, bool *flushed)
{
    SDL_AudioTrack *t = *cursor;
    size_t total = 0;
    (void)queue;
    SDL_assert(t);
    *spec = t->spec;
    *map = t->chmap;
    do {
        total = (size_t)rv_sdl_queue_count(total, t->head, t->tail, SDL_SIZE_MAX);
        *flushed = total != SDL_SIZE_MAX && t->flushed;
        t = t->next;
    } while (t && !*flushed && total != SDL_SIZE_MAX);
    *cursor = t;
    return total;
}

size_t SDL_GetAudioQueueQueued(SDL_AudioQueue *queue)
{
    size_t total = 0;
    for (const SDL_AudioTrack *t = queue->head; t && total < SDL_SIZE_MAX; t = t->next) {
        total = (size_t)rv_sdl_queue_count(total, t->head, t->tail, SDL_SIZE_MAX);
    }
    return total;
}

bool SDL_ResetAudioQueueHistory(SDL_AudioQueue *queue, int frames)
{
    if (!queue->head) return false;
    const SDL_AudioSpec spec = queue->head->spec;
    const rv_SdlChannels layout = { spec.format, (Uint64)spec.channels };
    const Uint64 size = rv_sdl_queue_history_size(layout, (Uint64)frames, SDL_SIZE_MAX / 2);
    if (size > SDL_SIZE_MAX / 2) return SDL_SetError("Invalid audio history size");
    if (size > queue->history_capacity) {
        Uint8 *memory = SDL_aligned_alloc(SDL_GetSIMDAlignment(), (size_t)size);
        if (!memory) return false;
        SDL_aligned_free(queue->history_buffer);
        queue->history_buffer = memory;
        queue->history_capacity = (size_t)size;
    }
    queue->history_length = (size_t)size;
    const RustV_Buffer history = { queue->history_buffer, size };
    return rv_sdl_queue_reset(history, spec.format);
}

static const Uint8 *rv_queue_error(const char *reason)
{
    SDL_SetError("%s", reason);
    return NULL;
}

// A future peek walks the same links as a read but cannot release chunks.
// Only the first part can lend its buffer to the caller without a copy.
static const Uint8 *rv_queue_take(SDL_AudioQueue *queue, Uint8 *scratch, size_t len, bool peek)
{
    SDL_AudioTrack *track = queue->head;
    size_t copied = 0;
    while (track) {
        const size_t head = track->head;
        const RustV_View src = { track->data, track->tail };
        const RustV_Buffer out = { scratch + copied, len - copied };
        const rv_SdlQueuePart step = rv_sdl_queue_part(out, src, head, track->spec.format,
                                                       track->flushed, peek, copied == 0);
        if (step.p_operation == 3) return rv_queue_error("Reading past end of flushed track");
        track->head = (size_t)step.p_head;
        if (step.p_operation == 0) return track->data + head;
        if (step.p_operation == 1) return scratch;

        copied += (size_t)step.p_count;
        SDL_AudioTrack *next = track->next;
        if (!next) break;
        if (!peek) {
            const RustV_Buffer history = { queue->history_buffer, queue->history_length };
            if (!rv_sdl_queue_remember(history, src)) return rv_queue_error("Invalid audio history");
            queue->head = next;
            DestroyAudioTrack(queue, track);
        }
        track = next;
    }
    return rv_queue_error(peek ? "Peeking past end of incomplete track" :
                                 "Reading past end of incomplete track");
}

const Uint8 *SDL_ReadFromAudioQueue(SDL_AudioQueue *queue, Uint8 *dst, SDL_AudioFormat format,
                                    int channels, const int *map, int past, int present, int future,
                                    Uint8 *scratch, float gain)
{
    SDL_AudioTrack *first = queue->head;
    if (!first) return NULL;
    const SDL_AudioSpec spec = first->spec;
    const rv_SdlChannels src = { spec.format, (Uint64)spec.channels };
    const rv_SdlChannels target = { format, (Uint64)channels };
    const rv_SdlQueueFrames frames = { (Uint64)past, (Uint64)present, (Uint64)future };
    const RustV_View inmap = { (const Uint8 *)first->chmap, first->chmap ? src.p_count * sizeof(int) : 0 };
    const RustV_View outmap = { (const Uint8 *)map, map ? target.p_count * sizeof(int) : 0 };
    const rv_SdlQueueWindow window = rv_sdl_queue_window(src, target, inmap, outmap, frames,
                                                         first->head, first->tail, gain, SDL_SIZE_MAX / 2);
    if (!window.p_frames) return rv_queue_error("Invalid audio queue window");

    if (!dst && window.p_convert) dst = scratch;
    if (window.p_direct) {
        const Uint8 *bytes = first->data + window.p_start;
        if (window.p_convert && !dst) return rv_queue_error("Missing audio conversion buffer");
        first->head += (size_t)window.p_present;
        if (!dst) return bytes;
        ConvertAudio((int)window.p_frames, bytes, spec.format, spec.channels, first->chmap,
                     dst, format, channels, map, scratch, gain);
        return dst;
    }

    if (!dst) dst = scratch;
    if (!window.p_convert) scratch = dst;
    if (!dst || !scratch) return rv_queue_error("Missing audio queue buffer");

    // A failed request must not advance or release earlier chunks. Most
    // reads fit the first track and can skip this walk entirely.
    if (window.p_present + window.p_future > first->tail - first->head) {
        Uint64 available = 0;
        for (SDL_AudioTrack *t = first; t; t = t->next) {
            available = rv_sdl_queue_count(available, t->head, t->tail, SDL_SIZE_MAX);
            const Uint64 status = rv_sdl_queue_ready(available, window.p_present,
                                                    window.p_future, t->flushed, t->next != NULL);
            if (status == 0) break;
            if (status == 2) return rv_queue_error("Reading past end of incomplete track");
            if (status == 3) return rv_queue_error("Reading past end of flushed track");
            if (status == 4) return rv_queue_error("Peeking past end of incomplete track");
        }
    }

    // Consuming the present can free the first chunk, including its map.
    int storage[SDL_MAX_CHANNELMAP_CHANNELS];
    const int *source_map = NULL;
    if (first->chmap) {
        SDL_memcpy(storage, first->chmap, (size_t)inmap.size);
        source_map = storage;
    }
    if (window.p_past) {
        const RustV_Buffer part = { scratch, window.p_past };
        const RustV_View history = { queue->history_buffer, queue->history_length };
        const RustV_View input = { first->data, first->tail };
        if (!rv_sdl_queue_past(part, history, input, first->head)) {
            return rv_queue_error("Not enough audio history");
        }
        ConvertAudio(past, scratch, spec.format, spec.channels, source_map,
                     dst, format, channels, map, scratch, gain);
    }
    if (window.p_present) {
        const Uint8 *input = rv_queue_take(queue, scratch + window.p_left, (size_t)window.p_present, false);
        if (!input) return NULL;
        ConvertAudio(present, input, spec.format, spec.channels, source_map,
                     dst + window.p_left, format, channels, map, scratch + window.p_left, gain);
    }
    if (window.p_future) {
        const Uint8 *input = rv_queue_take(queue, scratch + window.p_right, (size_t)window.p_future, true);
        if (!input) return NULL;
        ConvertAudio(future, input, spec.format, spec.channels, source_map,
                     dst + window.p_right, format, channels, map, scratch + window.p_right, gain);
    }
    return dst;
}
