// RustV-SDL, an independent port based on SDL 3.4.14.
// Original SDL copyright (C) 1997-2026 Sam Lantinga <slouken@libsdl.org>.
// SPDX-License-Identifier: Zlib
// See ../LICENSE.txt.

void SDL_InitTicks(void)
{
    if (tick_start) {
        return;
    }
    SDL_AddHintCallback(SDL_HINT_TIMER_RESOLUTION, SDL_TimerResolutionChanged, NULL);
    const Uint64 frequency = SDL_GetPerformanceFrequency();
    SDL_assert(frequency > 0 && frequency <= SDL_MAX_UINT32);
#ifdef USE_128BIT_MATH
    const bool fixed = true;
#else
    const bool fixed = false;
#endif
    tick_ns = rv_sdl_tick_rate(frequency, false, fixed);
    tick_ms = rv_sdl_tick_rate(frequency, true, fixed);
    tick_start = SDL_GetPerformanceCounter();
    if (!tick_start) {
        tick_start = SDL_MAX_UINT64;
    }
}

void SDL_QuitTicks(void)
{
    SDL_RemoveHintCallback(SDL_HINT_TIMER_RESOLUTION, SDL_TimerResolutionChanged, NULL);
    SDL_SetSystemTimerResolutionMS(0);
    tick_start = 0;
}

Uint64 SDL_GetTicksNS(void)
{
    if (!tick_start) {
        SDL_InitTicks();
    }
    return rv_sdl_ticks(tick_start, SDL_GetPerformanceCounter(), tick_ns);
}

Uint64 SDL_GetTicks(void)
{
    if (!tick_start) {
        SDL_InitTicks();
    }
    return rv_sdl_ticks(tick_start, SDL_GetPerformanceCounter(), tick_ms);
}

void SDL_Delay(Uint32 ms)
{
    SDL_SYS_DelayNS(SDL_MS_TO_NS(ms));
}

void SDL_DelayNS(Uint64 ns)
{
    SDL_SYS_DelayNS(ns);
}

void SDL_DelayPrecise(Uint64 ns)
{
    const Uint64 start = SDL_GetTicksNS();
    Uint64 elapsed = 0;
    Uint64 longest = SDL_NS_PER_MS;
    bool tail = false;
    while (elapsed < ns) {
        const rv_SdlWait step = rv_sdl_precise_wait(ns - elapsed, longest, tail);
        if (!step.p_nanos) {
            break;
        }
        SDL_SYS_DelayNS(step.p_nanos);
        const Uint64 now = SDL_GetTicksNS() - start;
        if (!step.p_tail && now - elapsed > longest) {
            longest = now - elapsed;
        }
        tail = step.p_tail;
        elapsed = now;
    }
    while (elapsed < ns) {
        SDL_CPUPauseInstruction();
        elapsed = SDL_GetTicksNS() - start;
    }
}
