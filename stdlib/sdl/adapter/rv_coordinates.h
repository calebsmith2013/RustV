// RustV-SDL, an independent port based on SDL 3.4.14.
// Original SDL copyright (C) 1997-2026 Sam Lantinga <slouken@libsdl.org>.
// SPDX-License-Identifier: Zlib
// See ../LICENSE.txt.

static rv_SdlWindowMap RustV_WindowMap(SDL_Renderer *renderer)
{
    const SDL_RenderViewState *view = &renderer->main_view;
    const SDL_FRect *from = &view->logical_src_rect;
    const SDL_FRect *to = &view->logical_dst_rect;
    const rv_SdlWindowMap map = {
        {from->x, from->y, from->w, from->h},
        {to->x, to->y, to->w, to->h},
        {renderer->dpi_scale.x, renderer->dpi_scale.y},
        {view->scale.x, view->scale.y},
        {(float)view->viewport.x, (float)view->viewport.y},
        view->logical_presentation_mode != SDL_LOGICAL_PRESENTATION_DISABLED
    };
    return map;
}

static bool RustV_WritePoint(rv_SdlPoint2 point, float *x, float *y)
{
    if (x) { *x = point.p_x; }
    if (y) { *y = point.p_y; }
    return true;
}

static bool SDL_RenderVectorFromWindow(SDL_Renderer *renderer, float dx, float dy, float *x, float *y)
{
    return RustV_WritePoint(rv_sdl_from_window(RustV_WindowMap(renderer), dx, dy, true), x, y);
}

bool SDL_RenderCoordinatesFromWindow(SDL_Renderer *renderer, float wx, float wy, float *x, float *y)
{
    CHECK_RENDERER_MAGIC(renderer, false);
    return RustV_WritePoint(rv_sdl_from_window(RustV_WindowMap(renderer), wx, wy, false), x, y);
}

bool SDL_RenderCoordinatesToWindow(SDL_Renderer *renderer, float x, float y, float *wx, float *wy)
{
    CHECK_RENDERER_MAGIC(renderer, false);
    return RustV_WritePoint(rv_sdl_to_window(RustV_WindowMap(renderer), x, y), wx, wy);
}
