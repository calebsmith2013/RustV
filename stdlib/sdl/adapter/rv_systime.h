// RustV-SDL, an independent port based on SDL 3.4.14.
// Original SDL copyright (C) 1997-2026 Sam Lantinga <slouken@libsdl.org>.
// SPDX-License-Identifier: Zlib
// See ../LICENSE.txt.

#include "rustv_sdl.h"

// Loaded only in SDL's Unix time driver. UTC has no time_t dependency.
// Local dates use the host's timezone rules for the normalized second.
bool SDL_TimeToDateTime(SDL_Time ticks, SDL_DateTime *dt, bool localTime)
{
    CHECK_PARAM(!dt) {
        return SDL_InvalidParamError("dt");
    }
    if (!localTime) {
        const rv_SdlDateTime date = rv_sdl_utc(ticks);
        const rv_SdlDay day = rv_sdl_civil_day(date.p_year, date.p_month, date.p_day);
        dt->year = (int)date.p_year;
        dt->month = (int)date.p_month;
        dt->day = (int)date.p_day;
        dt->hour = (int)date.p_hour;
        dt->minute = (int)date.p_minute;
        dt->second = (int)date.p_second;
        dt->nanosecond = (int)date.p_nanosecond;
        dt->day_of_week = (int)day.p_weekday;
        dt->utc_offset = 0;
        return true;
    }

    const rv_SdlSecond split = rv_sdl_split_second(ticks);
    const time_t seconds = (time_t)split.p_seconds;
    if ((Sint64)seconds != split.p_seconds || (split.p_seconds < 0 && seconds > 0)) {
        return SDL_SetError("Date out of range for time_t");
    }
#ifdef HAVE_LOCALTIME_R
    struct tm storage;
    const struct tm *local = localtime_r(&seconds, &storage);
#else
    const struct tm *local = localtime(&seconds);
#endif
    if (!local) {
        return SDL_SetError("SDL_DateTime conversion failed (%i)", errno);
    }
    dt->year = local->tm_year + 1900;
    dt->month = local->tm_mon + 1;
    dt->day = local->tm_mday;
    dt->hour = local->tm_hour;
    dt->minute = local->tm_min;
    dt->second = local->tm_sec;
    dt->nanosecond = (int)split.p_fraction;
    dt->day_of_week = local->tm_wday;
    const Sint64 days = SDL_CivilToDays(dt->year, dt->month, dt->day, NULL, NULL);
    dt->utc_offset = (int)(days * SDL_SECONDS_PER_DAY + dt->hour * 3600 +
                           dt->minute * 60 + dt->second - split.p_seconds);
    return true;
}
