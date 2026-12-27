// SPDX-License-Identifier: GPL-3.0-only
// Keep creation, publication and system randomness flags in step with the SDK.
#ifndef _WIN32_WINNT
#define _WIN32_WINNT 0x0602
#endif
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <bcrypt.h>
#include <stddef.h>

_Static_assert(FILE_ATTRIBUTE_TEMPORARY == 0x100 && FILE_FLAG_DELETE_ON_CLOSE == 0x04000000, "anonymous file flags changed");
_Static_assert(MOVEFILE_WRITE_THROUGH == 8 && !(MOVEFILE_WRITE_THROUGH & MOVEFILE_REPLACE_EXISTING), "rename flags changed");
_Static_assert(BCRYPT_USE_SYSTEM_PREFERRED_RNG == 2 && sizeof(NTSTATUS) == 4, "random query changed");
_Static_assert(FILE_FLAG_BACKUP_SEMANTICS == 0x02000000 && FILE_FLAG_OPEN_REPARSE_POINT == 0x00200000, "handle flags changed");
_Static_assert(FILE_ATTRIBUTE_REPARSE_POINT == 0x400 && FileIdInfo == 18, "file identity query changed");
_Static_assert(ERROR_INVALID_FUNCTION == 1 && ERROR_NOT_SUPPORTED == 50 && ERROR_INVALID_PARAMETER == 87, "legacy fallback changed");
_Static_assert(sizeof(FILE_ID_INFO) == 24 && _Alignof(FILE_ID_INFO) <= 8, "wide file record changed");
_Static_assert(offsetof(FILE_ID_INFO, VolumeSerialNumber) == 0 && offsetof(FILE_ID_INFO, FileId) == 8, "wide file ID moved");
_Static_assert(sizeof(BY_HANDLE_FILE_INFORMATION) == 52 && _Alignof(BY_HANDLE_FILE_INFORMATION) <= 4, "legacy file record changed");
_Static_assert(offsetof(BY_HANDLE_FILE_INFORMATION, dwVolumeSerialNumber) == 28, "legacy volume moved");
_Static_assert(offsetof(BY_HANDLE_FILE_INFORMATION, nFileIndexHigh) == 44 && offsetof(BY_HANDLE_FILE_INFORMATION, nFileIndexLow) == 48, "legacy ID moved");
