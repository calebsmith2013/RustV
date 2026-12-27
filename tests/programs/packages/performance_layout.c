// SPDX-License-Identifier: GPL-3.0-only
// Check the fixed double format selected by windows_metrics.
#ifndef _WIN32_WINNT
#define _WIN32_WINNT 0x0601
#endif
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <pdh.h>
#include <stddef.h>

_Static_assert(sizeof(PDH_STATUS) == 4 && sizeof(DWORD_PTR) == sizeof(void *), "PDH arguments changed");
_Static_assert(sizeof(PDH_HQUERY) == sizeof(void *) && sizeof(PDH_HCOUNTER) == sizeof(void *), "PDH handles changed");
_Static_assert(PDH_FMT_DOUBLE == 0x200 && PDH_FMT_NOCAP100 == 0x8000, "PDH format flags changed");
_Static_assert(sizeof(PDH_FMT_COUNTERVALUE) == 16 && _Alignof(PDH_FMT_COUNTERVALUE) <= 8, "PDH result size changed");
_Static_assert(offsetof(PDH_FMT_COUNTERVALUE, CStatus) == 0, "PDH status moved");
_Static_assert(offsetof(PDH_FMT_COUNTERVALUE, doubleValue) == 8, "PDH double moved");
