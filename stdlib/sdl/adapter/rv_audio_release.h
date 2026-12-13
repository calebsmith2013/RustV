// RustV-SDL, an independent port based on SDL 3.4.14.
// Original SDL copyright (C) 1997-2026 Sam Lantinga <slouken@libsdl.org>.
// SPDX-License-Identifier: Zlib
// See ../LICENSE.txt.

    // Inside SDL_DestroyAudioStream. Complete every borrowed buffer
    // callback before releasing the channel maps owned by this stream.
    SDL_DestroyAudioQueue(stream->queue);
    SDL_free(stream->src_chmap);
    SDL_free(stream->dst_chmap);
