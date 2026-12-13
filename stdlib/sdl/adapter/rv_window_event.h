// RustV-SDL, an independent port based on SDL 3.4.14.
// Original SDL copyright (C) 1997-2026 Sam Lantinga <slouken@libsdl.org>.
// SPDX-License-Identifier: Zlib
// See ../LICENSE.txt.


#include "rustv_sdl.h"

static bool SDLCALL RemoveSupersededWindowEvents(void *userdata, SDL_Event *event)
{
    const SDL_Event *latest = userdata;
    return event->type != latest->type || event->window.windowID != latest->window.windowID;
}

bool SDL_SendWindowEvent(SDL_Window *window, SDL_EventType windowevent, int data1, int data2)
{
    if (!window) return false;
    SDL_assert(SDL_ObjectValid(window, SDL_OBJECT_TYPE_WINDOW));

    const rv_SdlWindowState state = {
        window->flags, (Uint32)window->x, (Uint32)window->y, (Uint32)window->w, (Uint32)window->h,
        (Uint32)window->last_pixel_w, (Uint32)window->last_pixel_h, window->displayID,
        window->last_position_pending, window->pending_flags, window->tiled, window->is_destroying
    };
    const rv_SdlWindowChange change = rv_sdl_window_change(state, windowevent, (Uint32)data1, (Uint32)data2);
    window->flags = change.p_flags;
    if (change.p_position) {
        window->undefined_x = window->undefined_y = false;
        if (change.p_clear_display) window->pending_displayID = 0;
        window->last_position_pending = false;
        if (change.p_windowed) {
            window->windowed.x = data1;
            window->windowed.y = data2;
        }
        if (change.p_floating) {
            window->floating.x = data1;
            window->floating.y = data2;
        }
        window->x = data1;
        window->y = data2;
    } else if (change.p_size) {
        window->last_size_pending = false;
        if (change.p_windowed) {
            window->windowed.w = data1;
            window->windowed.h = data2;
        }
        if (change.p_floating) {
            window->floating.w = data1;
            window->floating.h = data2;
        }
        window->w = data1;
        window->h = data2;
        if (change.p_refresh) SDL_CheckWindowPixelSizeChanged(window);
    } else if (change.p_pixels) {
        window->last_pixel_w = data1;
        window->last_pixel_h = data2;
    } else if (change.p_display) {
        window->update_fullscreen_on_display_changed = true;
        window->displayID = (SDL_DisplayID)data1;
    }
    if (!change.p_dispatch) return false;

    // A watcher is allowed to destroy the window. Cache the parent state
    // now and leave the lookup after dispatch to the original SDL code.
    SDL_VideoDevice *_this = SDL_GetVideoDevice();
    const bool post = _this && !_this->is_quitting;
    const bool window_is_topmost = !window->parent;
    bool posted = false;
    SDL_Event event = {0};
    event.type = windowevent;
    event.window.windowID = window->id;
    event.window.data1 = data1;
    event.window.data2 = data2;
    SDL_DispatchEventWatchList(&SDL_window_event_watchers[SDL_WINDOW_EVENT_WATCH_EARLY], &event);
    SDL_DispatchEventWatchList(&SDL_window_event_watchers[SDL_WINDOW_EVENT_WATCH_NORMAL], &event);
    if (post && SDL_EventEnabled(windowevent)) {
        if (change.p_replace) SDL_FilterEvents(RemoveSupersededWindowEvents, &event);
        posted = SDL_PushEvent(&event);
    }
