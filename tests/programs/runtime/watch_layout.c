// SPDX-License-Identifier: GPL-3.0-only
// Verify the storage and flags of one asynchronous ReadDirectoryChangesW.
#ifndef _WIN32_WINNT
#define _WIN32_WINNT 0x0601
#endif
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <stddef.h>

_Static_assert(sizeof(OVERLAPPED) == 3 * sizeof(void *) + 8, "OVERLAPPED size changed");
_Static_assert(_Alignof(OVERLAPPED) == _Alignof(void *), "OVERLAPPED alignment changed");
_Static_assert(offsetof(OVERLAPPED, InternalHigh) == sizeof(void *), "status moved");
_Static_assert(offsetof(OVERLAPPED, Offset) == 2 * sizeof(void *), "offset moved");
_Static_assert(offsetof(OVERLAPPED, hEvent) == 2 * sizeof(void *) + 8, "event moved");
_Static_assert(sizeof(OVERLAPPED) % 4 == 0, "notification buffer alignment changed");
_Static_assert(FILE_LIST_DIRECTORY == 1 && FILE_SHARE_READ == 1 && FILE_SHARE_WRITE == 2 && FILE_SHARE_DELETE == 4, "access changed");
_Static_assert(FILE_FLAG_BACKUP_SEMANTICS == 0x02000000 && FILE_FLAG_OVERLAPPED == 0x40000000, "open flags changed");
_Static_assert(FILE_ATTRIBUTE_REPARSE_POINT == 0x400 && CSTR_EQUAL == 2, "name checks changed");
_Static_assert(ERROR_NOTIFY_ENUM_DIR == 1022 && WAIT_TIMEOUT == 258, "completion results changed");
_Static_assert((FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_DIR_NAME | FILE_NOTIFY_CHANGE_ATTRIBUTES |
                FILE_NOTIFY_CHANGE_SIZE | FILE_NOTIFY_CHANGE_LAST_WRITE | FILE_NOTIFY_CHANGE_CREATION |
                FILE_NOTIFY_CHANGE_SECURITY) == 0x15f, "notification mask changed");
