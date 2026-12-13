// RustV-SDL, an independent port based on SDL 3.4.14.
// Original SDL copyright (C) 1997-2026 Sam Lantinga <slouken@libsdl.org>.
// SPDX-License-Identifier: Zlib
// See ../LICENSE.txt.

#include "SDL_internal.h"
#include "time/SDL_time_c.h"
#include "rustv_sdl.h"

// Locale preferences still come from SDL's platform implementation.
bool SDL_GetDateTimeLocalePreferences(SDL_DateFormat *date, SDL_TimeFormat *time)
{
    if (date) {
        *date = SDL_DATE_FORMAT_YYYYMMDD;
    }
    if (time) {
        *time = SDL_TIME_FORMAT_24HR;
    }
    SDL_GetSystemTimeLocalePreferences(date, time);
    return true;
}

Sint64 SDL_CivilToDays(int year, int month, int day, int *weekday, int *ordinal)
{
    const rv_SdlDay value = rv_sdl_civil_day(year, month, day);
    if (weekday) {
        *weekday = (int)value.p_weekday;
    }
    if (ordinal) {
        *ordinal = (int)value.p_ordinal;
    }
    return value.p_days;
}

int SDL_GetDaysInMonth(int year, int month)
{
    const int days = (int)rv_sdl_month_days(year, month);
    if (!days) {
        SDL_SetError("Month out of range [1-12], requested: %i", month);
        return -1;
    }
    return days;
}

static int GetCalendarIndex(int year, int month, int day, bool weekday)
{
    const rv_SdlDay value = rv_sdl_civil_day(year, month, day);
    if (!value.p_length) {
        SDL_SetError("Month out of range [1-12], requested: %i", month);
    } else if (value.p_ordinal < 0) {
        SDL_SetError("Day out of range [1-%i], requested: %i", (int)value.p_length, day);
    }
    return (int)(weekday ? value.p_weekday : value.p_ordinal);
}

int SDL_GetDayOfYear(int year, int month, int day)
{
    return GetCalendarIndex(year, month, day, false);
}

int SDL_GetDayOfWeek(int year, int month, int day)
{
    return GetCalendarIndex(year, month, day, true);
}

bool SDL_DateTimeToTime(const SDL_DateTime *dt, SDL_Time *ticks)
{
    CHECK_PARAM(!dt) {
        return SDL_InvalidParamError("dt");
    }
    CHECK_PARAM(!ticks) {
        return SDL_InvalidParamError("ticks");
    }
    const rv_SdlDateTime value = {dt->year, dt->month, dt->day, dt->hour, dt->minute,
                                  dt->second, dt->nanosecond, dt->utc_offset};
    const rv_SdlStamp stamp = rv_sdl_timestamp(value);
    // Errors in the input fields leave the output untouched.
    switch (stamp.p_error) {
    case 0:
        *ticks = stamp.p_nanos;
        return true;
    case 1:
        return SDL_SetError("Malformed SDL_DateTime: month out of range [1-12], current: %i", dt->month);
    case 2:
        return SDL_SetError("Malformed SDL_DateTime: day of month out of range [1-%i], current: %i",
                            SDL_GetDaysInMonth(dt->year, dt->month), dt->day);
    case 3:
        return SDL_SetError("Malformed SDL_DateTime: hour out of range [0-23], current: %i", dt->hour);
    case 4:
        return SDL_SetError("Malformed SDL_DateTime: minute out of range [0-59], current: %i", dt->minute);
    case 5:
        return SDL_SetError("Malformed SDL_DateTime: second out of range [0-60], current: %i", dt->second);
    case 6:
        return SDL_SetError("Malformed SDL_DateTime: nanosecond out of range [0-999999999], current: %i",
                            dt->nanosecond);
    case 8:
        *ticks = stamp.p_nanos;
        return SDL_SetError("Date out of range for SDL_Time representation; SDL_Time value clamped");
    default:
        return SDL_InvalidParamError("dt");
    }
}

void SDL_TimeToWindows(SDL_Time ticks, Uint32 *low, Uint32 *high)
{
    const Uint64 value = rv_sdl_to_filetime(ticks);
    if (low) {
        *low = (Uint32)value;
    }
    if (high) {
        *high = (Uint32)(value >> 32);
    }
}

SDL_Time SDL_TimeFromWindows(Uint32 low, Uint32 high)
{
    return rv_sdl_from_filetime(((Uint64)high << 32) | low);
}
