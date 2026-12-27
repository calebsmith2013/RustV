// SPDX-License-Identifier: GPL-3.0-only
// Test the installed target headers. This file is never linked to the SDK.
#include <stddef.h>
#include <sys/timex.h>

_Static_assert(sizeof(struct timex) <= 256, "clock buffer too small");
_Static_assert(_Alignof(struct timex) <= 8, "clock buffer underaligned");
_Static_assert(offsetof(struct timex, modes) == 0, "missing query selector");
_Static_assert(sizeof(((struct timex *)0)->modes) == 4, "mode width changed");
_Static_assert(sizeof(((struct timex *)0)->status) == 4, "status width changed");
#if defined(__GLIBC__) && (defined(__x86_64__) || defined(__aarch64__) || (defined(__riscv) && __riscv_xlen == 32))
#define CLOCK_WORD 8
#else
#define CLOCK_WORD sizeof(long)
#endif
_Static_assert(offsetof(struct timex, status) == 5 * CLOCK_WORD, "status moved");
_Static_assert(TIME_OK == 0 && TIME_INS == 1 && TIME_DEL == 2, "leap states changed");
_Static_assert(TIME_OOP == 3 && TIME_WAIT == 4 && TIME_ERROR == 5, "clock states changed");
_Static_assert(STA_UNSYNC == 64, "unsynchronized bit moved");
