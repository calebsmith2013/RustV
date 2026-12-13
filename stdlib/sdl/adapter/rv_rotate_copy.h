// RustV-SDL, an independent port based on SDL 3.4.14.
// Original SDL copyright (C) 1997-2026 Sam Lantinga <slouken@libsdl.org>.
// SPDX-License-Identifier: Zlib
// See ../LICENSE.txt.

// Altered SDL_gfx rotation bridge. See ../LICENSE.rotate.txt.
    angle90 = (int)rv_sdl_quadrant(angle);
    if (!RustV_Rotate(src, rz_dst, is8bit ? 1 : 4, angle90, cangle, sangle, rect_dest, center,
                      flipx != 0, flipy != 0, smooth != 0)) {
        if (SDL_MUSTLOCK(src)) {
            SDL_UnlockSurface(src);
        }
        SDL_DestroySurface(rz_dst);
        return NULL;
    }
