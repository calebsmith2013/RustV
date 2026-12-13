// RustV-SDL, an independent port based on SDL 3.4.14.
// Original SDL copyright (C) 1997-2026 Sam Lantinga <slouken@libsdl.org>.
// SPDX-License-Identifier: Zlib
// See ../LICENSE.txt.


#include "rustv_sdl.h"

// Only SDL traverses links, copies the ABI union and transfers ownership
// from removed entries. The queue lock also protects the poll boundary.
static int SDL_PeepEventsInternal(SDL_Event *events, int numevents, SDL_EventAction action,
                                  Uint32 minType, Uint32 maxType, bool include_sentinel)
{
    int used = 0;
    SDL_LockMutex(SDL_EventQ.lock);
    if (!SDL_EventQ.active) {
        if (action == SDL_GETEVENT) {
            SDL_SetError("The event system has been shut down");
        }
        SDL_UnlockMutex(SDL_EventQ.lock);
        return -1;
    }
    if (action == SDL_ADDEVENT) {
        if (!events) {
            SDL_UnlockMutex(SDL_EventQ.lock);
            SDL_InvalidParamError("events");
            return -1;
        }
        for (int i = 0; i < numevents; ++i) {
            used += SDL_AddEvent(&events[i]);
        }
    } else {
        const rv_SdlEventQuery query = { minType, maxType, events != NULL,
                                         action == SDL_GETEVENT, include_sentinel };
        Uint64 skipped = 0;
        SDL_EventEntry *entry = SDL_EventQ.head;
        while (entry && (!events || used < numevents)) {
            SDL_EventEntry *next = entry->next;
            const Uint32 type = entry->event.type;
            const Uint32 pending = (include_sentinel && type == SDL_EVENT_POLL_SENTINEL)
                ? (Uint32)SDL_GetAtomicInt(&SDL_sentinel_pending) : 0;
            const rv_SdlEventRead step = rv_sdl_event_read(query, type, pending, skipped);
            // SDL_copyp expands to a static assertion and a separate copy.
            if (step.p_write) {
                SDL_copyp(&events[used], &entry->event);
            }
            if (step.p_cut) {
                SDL_CutEvent(entry);
            }
            if (step.p_count) {
                ++used;
            }
            skipped = step.p_skipped;
            entry = next;
        }
    }
    SDL_UnlockMutex(SDL_EventQ.lock);
    if (used && action == SDL_ADDEVENT) {
        SDL_SendWakeupEvent();
    }
    return used;
}
