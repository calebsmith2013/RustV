// SPDX-License-Identifier: GPL-3.0-only
// MinGW's 64-bit headers can request nanosleep64 while the prebuilt
// winpthreads library exports nanosleep. Give LLD a fallback only on
// the Windows x64 ABI where both arguments have the same layout.
#include <stddef.h>
#include <sys/timeb.h>

_Static_assert(sizeof(void *) == 8, "expected Win64");
_Static_assert(sizeof(time_t) == 8, "expected 64-bit time_t");
_Static_assert(sizeof(struct timespec) == sizeof(struct _timespec64), "mismatched timespec sizes");
_Static_assert(_Alignof(struct timespec) == _Alignof(struct _timespec64), "mismatched timespec alignment");
_Static_assert(offsetof(struct timespec, tv_nsec) == offsetof(struct _timespec64, tv_nsec),
               "mismatched timespec fields");

#pragma comment(linker, "/alternatename:nanosleep64=nanosleep")
