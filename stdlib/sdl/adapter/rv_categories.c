// RustV-SDL, an independent port based on SDL 3.4.14.
// Original SDL copyright (C) 1997-2026 Sam Lantinga <slouken@libsdl.org>.
// SPDX-License-Identifier: Zlib
// See ../LICENSE.txt.


#include "SDL_internal.h"
#include "events/SDL_categories_c.h"
#include "rustv_sdl.h"

// A change to the SDL union must fail the build before a window ID can
// be read at the wrong location. Finger and pinch use separate offsets.
#define RV_WINDOW_AT_HEADER(member) \
    SDL_COMPILE_TIME_ASSERT(event_##member, \
        offsetof(SDL_Event, member.windowID) == offsetof(SDL_Event, window.windowID))
RV_WINDOW_AT_HEADER(user);
RV_WINDOW_AT_HEADER(key);
RV_WINDOW_AT_HEADER(edit);
RV_WINDOW_AT_HEADER(edit_candidates);
RV_WINDOW_AT_HEADER(text);
RV_WINDOW_AT_HEADER(motion);
RV_WINDOW_AT_HEADER(button);
RV_WINDOW_AT_HEADER(wheel);
RV_WINDOW_AT_HEADER(pproximity);
RV_WINDOW_AT_HEADER(ptouch);
RV_WINDOW_AT_HEADER(pmotion);
RV_WINDOW_AT_HEADER(pbutton);
RV_WINDOW_AT_HEADER(paxis);
RV_WINDOW_AT_HEADER(drop);
RV_WINDOW_AT_HEADER(render);
#undef RV_WINDOW_AT_HEADER

SDL_EventCategory SDL_GetEventCategory(Uint32 type)
{
    const SDL_EventCategory category = (SDL_EventCategory)rv_sdl_event_category(type);
    if (category == SDL_EVENTCATEGORY_UNKNOWN) {
        SDL_SetError("Unknown event type");
    }
    return category;
}

SDL_Window *SDLCALL SDL_GetWindowFromEvent(const SDL_Event *event)
{
    SDL_WindowID id;
    if (!event) {
        SDL_InvalidParamError("event");
        return NULL;
    }
    switch (rv_sdl_event_window(event->type)) {
    case 0:
        return NULL;
    case 1:
        SDL_memcpy(&id, (const Uint8 *)event + offsetof(SDL_Event, window.windowID), sizeof(id));
        break;
    case 2:
        id = event->tfinger.windowID;
        break;
    case 3:
        id = event->pinch.windowID;
        break;
    default:
        SDL_SetError("Unknown event type");
        return NULL;
    }
    return SDL_GetWindowFromID(id);
}
