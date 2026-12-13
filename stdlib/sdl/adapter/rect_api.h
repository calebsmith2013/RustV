// RustV-SDL, an independent port based on SDL 3.4.14.
// Original SDL copyright (C) 1997-2026 Sam Lantinga <slouken@libsdl.org>.
// SPDX-License-Identifier: Zlib
// See ../LICENSE.txt.

// Included by rect.c once for each of SDL's integer and float entry points.
// The adapter owns parameter errors and pointer writes. RustV owns geometry.
static VALUE PORT(load)(const RECT *r)
{
    const VALUE value = {r->x, r->y, r->w, r->h};
    return value;
}

static void PORT(store)(RECT *out, VALUE value)
{
    out->x = (COORD)value.p_x;
    out->y = (COORD)value.p_y;
    out->w = (COORD)value.p_w;
    out->h = (COORD)value.p_h;
}

static bool PORT(valid)(const RECT *a, const RECT *b)
{
    CHECK_PARAM(!a) { return SDL_InvalidParamError("A"); }
    CHECK_PARAM(!b) { return SDL_InvalidParamError("B"); }
    CHECK_PARAM(!PORT(safe)(PORT(load)(a)) || !PORT(safe)(PORT(load)(b))) {
        return SDL_SetError("Potential rect math overflow");
    }
    return true;
}

bool API(SDL_HasRectIntersection)(const RECT *a, const RECT *b)
{
    return PORT(valid)(a, b) && PORT(overlaps)(PORT(load)(a), PORT(load)(b));
}

bool API(SDL_GetRectIntersection)(const RECT *a, const RECT *b, RECT *out)
{
    BOUNDS answer;
    if (!PORT(valid)(a, b)) {
        return false;
    }
    CHECK_PARAM(!out) { return SDL_InvalidParamError("result"); }
    answer = PORT(intersection)(PORT(load)(a), PORT(load)(b));
    PORT(store)(out, answer.p_value);
    return answer.p_found;
}

bool API(SDL_GetRectUnion)(const RECT *a, const RECT *b, RECT *out)
{
    if (!PORT(valid)(a, b)) {
        return false;
    }
    CHECK_PARAM(!out) { return SDL_InvalidParamError("result"); }
    PORT(store)(out, PORT(union)(PORT(load)(a), PORT(load)(b)));
    return true;
}

bool API(SDL_GetRectEnclosingPoints)(const POINT *points, int count, const RECT *clip, RECT *out)
{
    VALUE area = {0, 0, 0, 0};
    RustV_View source;
    BOUNDS answer;
    CHECK_PARAM(!points) { return SDL_InvalidParamError("points"); }
    CHECK_PARAM(count < 1) { return SDL_InvalidParamError("count"); }
    if (!clip && !out) {
        return true;
    }
    if (clip) {
        area = PORT(load)(clip);
    }
    source.data = (const Uint8 *)points;
    source.size = (Uint64)count * sizeof(*points);
    answer = PORT(points)(source, clip != NULL, area, out != NULL);
    if (out && answer.p_found) {
        PORT(store)(out, answer.p_value);
    }
    return answer.p_found;
}

bool API(SDL_GetRectAndLineIntersection)(const RECT *r, COORD *x1, COORD *y1, COORD *x2, COORD *y2)
{
    LINE answer;
    CHECK_PARAM(!r) { return SDL_InvalidParamError("rect"); }
    CHECK_PARAM(!PORT(safe)(PORT(load)(r))) {
        return SDL_SetError("Potential rect math overflow");
    }
    CHECK_PARAM(!x1) { return SDL_InvalidParamError("X1"); }
    CHECK_PARAM(!y1) { return SDL_InvalidParamError("Y1"); }
    CHECK_PARAM(!x2) { return SDL_InvalidParamError("X2"); }
    CHECK_PARAM(!y2) { return SDL_InvalidParamError("Y2"); }
    answer = PORT(line)(PORT(load)(r), *x1, *y1, *x2, *y2);
    if (answer.p_hit) {
        *x1 = (COORD)answer.p_x1;
        *y1 = (COORD)answer.p_y1;
        *x2 = (COORD)answer.p_x2;
        *y2 = (COORD)answer.p_y2;
    }
    return answer.p_hit;
}

#undef COORD
#undef RECT
#undef POINT
#undef VALUE
#undef BOUNDS
#undef LINE
#undef PORT
#undef API
