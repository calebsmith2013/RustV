// RustV-SDL, an independent port based on SDL 3.4.14.
// Original SDL copyright (C) 1997-2026 Sam Lantinga <slouken@libsdl.org>.
// SPDX-License-Identifier: Zlib
// See ../LICENSE.txt.

#include "SDL_internal.h"
#include "video/SDL_rect_c.h"
#include "rustv_sdl.h"

// Input arrays are borrowed by RustV. Check the offsets it reads.
SDL_COMPILE_TIME_ASSERT(rv_int, sizeof(int) == 4);
SDL_COMPILE_TIME_ASSERT(rv_float, sizeof(float) == 4);
SDL_COMPILE_TIME_ASSERT(rv_point, sizeof(SDL_Point) == 8 && offsetof(SDL_Point, y) == 4);
SDL_COMPILE_TIME_ASSERT(rv_fpoint, sizeof(SDL_FPoint) == 8 && offsetof(SDL_FPoint, y) == 4);
SDL_COMPILE_TIME_ASSERT(rv_rect, sizeof(SDL_Rect) == 16 && offsetof(SDL_Rect, y) == 4 && offsetof(SDL_Rect, h) == 12);

#define RV_JOIN_1(a, b) a##b
#define RV_JOIN(a, b) RV_JOIN_1(a, b)

#define COORD int
#define RECT SDL_Rect
#define POINT SDL_Point
#define VALUE rv_SdlRect
#define BOUNDS rv_SdlBounds
#define LINE rv_SdlLine
#define PORT(name) RV_JOIN(rv_sdl_rect_, name)
#define API(name) name
#include "rect_api.h"

#define COORD float
#define RECT SDL_FRect
#define POINT SDL_FPoint
#define VALUE rv_SdlFRect
#define BOUNDS rv_SdlFBounds
#define LINE rv_SdlFLine
#define PORT(name) RV_JOIN(rv_sdl_frect_, name)
#define API(name) name##Float
#include "rect_api.h"

bool SDL_GetSpanEnclosingRect(int width, int height, int count, const SDL_Rect *rects, SDL_Rect *span)
{
    RustV_View source;
    rv_SdlBounds output;

    CHECK_PARAM(width < 1) { return SDL_InvalidParamError("width"); }
    CHECK_PARAM(height < 1) { return SDL_InvalidParamError("height"); }
    CHECK_PARAM(!rects) { return SDL_InvalidParamError("rects"); }
    CHECK_PARAM(!span) { return SDL_InvalidParamError("span"); }
    CHECK_PARAM(count < 1) { return SDL_InvalidParamError("numrects"); }

    source.data = (const Uint8 *)rects;
    source.size = (Uint64)count * sizeof(*rects);
    output = rv_sdl_span(source, width, height);
    if (output.p_found) {
        rv_sdl_rect_store(span, output.p_value);
    }
    return output.p_found;
}
