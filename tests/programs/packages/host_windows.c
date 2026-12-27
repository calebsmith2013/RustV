// SPDX-License-Identifier: GPL-3.0-only
// Match the kernel32 records used by the Windows host_metrics adapter.
#ifndef _WIN32_WINNT
#define _WIN32_WINNT 0x0601
#endif
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <stddef.h>

_Static_assert(sizeof(FILETIME) == 8 && _Alignof(FILETIME) <= 4, "FILETIME changed");
_Static_assert(offsetof(FILETIME, dwLowDateTime) == 0 && offsetof(FILETIME, dwHighDateTime) == 4, "time words moved");
_Static_assert(sizeof(MEMORYSTATUSEX) == 64 && _Alignof(MEMORYSTATUSEX) <= 8, "memory layout changed");
_Static_assert(offsetof(MEMORYSTATUSEX, dwLength) == 0 && offsetof(MEMORYSTATUSEX, ullTotalPhys) == 8, "total memory moved");
_Static_assert(offsetof(MEMORYSTATUSEX, ullAvailPhys) == 16, "available memory moved");
_Static_assert(ALL_PROCESSOR_GROUPS == 0xffff && RelationProcessorCore == 0, "CPU selectors changed");
_Static_assert(_Alignof(SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX) <= 8, "processor record alignment changed");
_Static_assert(offsetof(SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX, Relationship) == 0, "relation moved");
_Static_assert(offsetof(SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX, Size) == 4, "record size moved");
_Static_assert(offsetof(SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX, Processor) == 8, "processor data moved");
_Static_assert(sizeof(PROCESSOR_RELATIONSHIP) == 32 + sizeof(void *), "core relationship layout changed");
