// RustV-SDL, an independent port based on SDL 3.4.14.
// Original SDL copyright (C) 1997-2026 Sam Lantinga <slouken@libsdl.org>.
// SPDX-License-Identifier: Zlib
// See ../LICENSE.txt.


void SDL_SetEventEnabled(Uint32 type, bool enabled)
{
    const rv_SdlEventBit bit = rv_sdl_event_bit(type);
    SDL_DisabledEventBlock **page = &SDL_disabled_events[bit.p_page];
    const Uint32 bits = *page ? (*page)->bits[bit.p_word] : 0;
    const rv_SdlEventToggle toggle = rv_sdl_event_toggle(type, bits, enabled);
    if (!toggle.p_changed) return;
    if (!*page) *page = SDL_calloc(1, sizeof(**page));
    if (*page) {
        (*page)->bits[bit.p_word] = (Uint32)toggle.p_bits;
        if (toggle.p_flush) SDL_FlushEvent(type);
        Uint32 sources = (Uint32)toggle.p_sources;
        for (Uint32 i = 0; sources; ++i, sources >>= 1) {
            if (sources & 1) SDL_SetEventEnabled(SDL_EVENT_JOYSTICK_AXIS_MOTION + i, true);
        }
    }
    if (toggle.p_drag) SDL_ToggleDragAndDropSupport();
}

bool SDL_EventEnabled(Uint32 type)
{
    const rv_SdlEventBit bit = rv_sdl_event_bit(type);
    const SDL_DisabledEventBlock *page = SDL_disabled_events[bit.p_page];
    return !page || !(page->bits[bit.p_word] & (Uint32)bit.p_mask);
}

Uint32 SDL_RegisterEvents(int numevents)
{
    // A competing reservation can advance the cursor after a successful
    // capacity check. Retry against the new cursor without consuming a
    // single ID when there isn't room for the whole requested range.
    for (;;) {
        const int used = SDL_GetAtomicInt(&SDL_userevents);
        const Uint32 base = (Uint32)rv_sdl_event_base((Uint32)used, (Uint32)numevents);
        if (!base) return 0;
        if (SDL_CompareAndSwapAtomicInt(&SDL_userevents, used, used + numevents)) return base;
    }
}
