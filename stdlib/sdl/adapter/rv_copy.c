// RustV-SDL, an independent port based on SDL 3.4.14.
// Original SDL copyright (C) 1997-2026 Sam Lantinga <slouken@libsdl.org>.
// SPDX-License-Identifier: Zlib
// See ../LICENSE.txt.

#include "SDL_internal.h"
#include "video/SDL_surface_c.h"
#include "video/SDL_blit_copy.h"
#include "rustv_sdl.h"

void SDL_BlitCopy(SDL_BlitInfo *info)
{
    if (info->dst_w <= 0 || info->dst_h <= 0) {
        return;
    }
    const Uint64 width = (Uint64)info->dst_w * info->dst_fmt->bytes_per_pixel;
    const Uint64 height = info->dst_h;
    const int sp = info->src_pitch;
    const int dp = info->dst_pitch;
    if (sp <= 0 || dp <= 0) {
        // A caller of SDL_ConvertPixels can walk a buffer backwards.
        for (int y = 0; y < info->dst_h; ++y) {
            const RustV_View row = { info->src + (ptrdiff_t)y * sp, width };
            const RustV_Buffer dest = { info->dst + (ptrdiff_t)y * dp, width };
            rv_sdl_copy_rows(row, dest, width, width, width, 1, false);
        }
        return;
    }
    const RustV_View input = { info->src, (height - 1) * sp + width };
    const RustV_Buffer output = { info->dst, (height - 1) * dp + width };
    const uintptr_t src = (uintptr_t)info->src;
    const uintptr_t dst = (uintptr_t)info->dst;
    const bool reverse = dst >= src && (Uint64)(dst - src) < height * sp;
    rv_sdl_copy_rows(input, output, sp, dp, width, height, reverse);
}
