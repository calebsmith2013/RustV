// RustV-SDL, an independent port based on SDL 3.4.14.
// Original SDL copyright (C) 1997-2026 Sam Lantinga <slouken@libsdl.org>.
// SPDX-License-Identifier: Zlib
// See ../LICENSE.txt.

// SDL owns the driver and command queue. RustV computes the output box,
// scale and offset from this view's logical and physical dimensions.
static void UpdateLogicalPresentation(SDL_Renderer *renderer)
{
    SDL_RenderViewState *view = renderer->view;
    const bool main_view = (view == &renderer->main_view);
    int width = 0, height = 0;

    if (main_view) {
        SDL_GetRenderOutputSize(renderer, &width, &height);
    } else {
        SDL_assert(renderer->target != NULL);
        width = renderer->target->w;
        height = renderer->target->h;
    }

    const rv_SdlPoint2 scale = {view->scale.x, view->scale.y};
    const rv_SdlPresentation result = rv_sdl_presentation(view->logical_presentation_mode,
        (float)view->logical_w, (float)view->logical_h, (float)width, (float)height, scale);
    const rv_SdlFRect r = result.p_bounds;
    const SDL_FRect src = {0.0f, 0.0f, (float)view->logical_w, (float)view->logical_h};
    const SDL_FRect dst = {r.p_x, r.p_y, r.p_w, r.p_h};
    view->logical_src_rect = src;
    view->logical_dst_rect = dst;
    view->logical_scale.x = result.p_ratio.p_x;
    view->logical_scale.y = result.p_ratio.p_y;
    view->current_scale.x = result.p_scale.p_x;
    view->current_scale.y = result.p_scale.p_y;
    view->logical_offset.x = r.p_x;
    view->logical_offset.y = r.p_y;
    if (main_view) {
        UpdateMainViewDimensions(renderer);
    }
    view->pixel_w = (int)r.p_w;
    view->pixel_h = (int)r.p_h;
    UpdatePixelViewport(renderer, view);
    UpdatePixelClipRect(renderer, view);
    QueueCmdSetViewport(renderer);
    QueueCmdSetClipRect(renderer);
}
