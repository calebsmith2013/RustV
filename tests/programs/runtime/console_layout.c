// SPDX-License-Identifier: GPL-3.0-only
// Kernel32 arguments and screen buffer layout used by desktop I/O.
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <stddef.h>

_Static_assert(STD_INPUT_HANDLE == (DWORD)-10 && ENABLE_ECHO_INPUT == 4, "stdin flags changed");
_Static_assert(ComputerNamePhysicalDnsHostname == 5, "hostname query changed");
_Static_assert(sizeof(CONSOLE_SCREEN_BUFFER_INFO) == 22 && _Alignof(CONSOLE_SCREEN_BUFFER_INFO) <= 2, "console record changed");
_Static_assert(offsetof(CONSOLE_SCREEN_BUFFER_INFO, srWindow) == 10, "console window moved");
_Static_assert(sizeof(SMALL_RECT) == 8 && offsetof(SMALL_RECT, Left) == 0 && offsetof(SMALL_RECT, Top) == 2, "window origin changed");
_Static_assert(offsetof(SMALL_RECT, Right) == 4 && offsetof(SMALL_RECT, Bottom) == 6, "window end changed");
