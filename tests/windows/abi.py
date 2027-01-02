# SPDX-License-Identifier: GPL-3.0-only
"""Compare generated native RustV layouts with the MinGW-w64 headers."""
import argparse
from collections import defaultdict
from pathlib import Path
import shutil
import struct
import subprocess
import tempfile

HEADERS = """#define WINVER 0x0a00
#define _WIN32_WINNT 0x0a00
#define CINTERFACE
#define UNICODE
#include <stddef.h>
#include <stdint.h>
#include <windows.h>
#include <shobjidl.h>
#include <ntdsapi.h>
#include <dsrole.h>
#include <psapi.h>
#include <usp10.h>
#include <userenv.h>
#include <winldap.h>
"""


def comparisons():
    """Keep the native names separate from the SDK's field spellings."""
    tests = []

    def binding(module, name, sdk, /, *, prefix=False, **fields):
        # Three COM interfaces are intentionally declared only through
        # their last used method. Check those slots and their alignment.
        if not prefix:
            tests.append((module, f"std::mem::size_of::<{name}>()", f"sizeof({sdk})"))
        tests.append((module, f"std::mem::align_of::<{name}>()", f"_Alignof({sdk})"))
        for native, member in fields.items():
            tests.append((module, f"std::mem::offset_of!({name}, {native})",
                          f"offsetof({sdk}, {member})"))

    binding("windows/lib", "FileTime", "FILETIME", low="dwLowDateTime", high="dwHighDateTime")
    binding("windows/guid", "Guid", "GUID")
    binding("windows/breaks", "Analysis", "SCRIPT_ANALYSIS")
    binding("windows/breaks", "Item", "SCRIPT_ITEM", analysis="a")
    binding("windows/canonical", "Item", "DS_NAME_RESULT_ITEMW", name="pName", domain="pDomain")
    binding("windows/canonical", "Names", "DS_NAME_RESULTW", items="rItems")
    binding("windows/collation", "Version", "NLSVERSIONINFOEX", custom="guidCustomVersion")
    binding("windows/console", "ScreenInfo", "CONSOLE_SCREEN_BUFFER_INFO", window="srWindow",
            largest="dwMaximumWindowSize", cursor="dwCursorPosition", attributes="wAttributes")
    binding("windows/desktop", "Rect", "RECT")
    binding("windows/desktop", "Point", "POINT")
    binding("windows/desktop", "MonitorInfo", "MONITORINFO", work="rcWork", flags="dwFlags",
            bounds="rcMonitor")
    binding("windows/desktop", "HighContrast", "HIGHCONTRASTW", scheme="lpszDefaultScheme")
    binding("windows/dialogs", "FilterSpec", "COMDLG_FILTERSPEC", pattern="pszSpec", name="pszName")
    binding("windows/dialogs", "Unknown", "IUnknownVtbl", release="Release")
    binding("windows/dialogs", "DialogTable", "IFileDialogVtbl", show="Show", set_types="SetFileTypes",
            set_type_index="SetFileTypeIndex", get_type_index="GetFileTypeIndex",
            set_options="SetOptions", get_options="GetOptions", set_default_folder="SetDefaultFolder",
            set_file_name="SetFileName", set_title="SetTitle", set_ok_button_label="SetOkButtonLabel",
            get_result="GetResult", set_default_extension="SetDefaultExtension",
            set_client_guid="SetClientGuid")
    binding("windows/dialogs", "OpenTable", "IFileOpenDialogVtbl", prefix=True,
            get_results="GetResults")
    binding("windows/dialogs", "ItemsTable", "IShellItemArrayVtbl", prefix=True, get_count="GetCount",
            get_item_at="GetItemAt")
    binding("windows/dialogs", "ItemTable", "IShellItemVtbl", prefix=True,
            get_display_name="GetDisplayName")
    binding("windows/domain", "PrimaryDomain", "DSROLE_PRIMARY_DOMAIN_INFO_BASIC",
            flat_name="DomainNameFlat", dns_name="DomainNameDns", forest="DomainForestName",
            guid="DomainGuid", role="MachineRole", flags="Flags")
    binding("windows/files", "Identity", "FILE_ID_INFO", id="FileId")
    binding("windows/files", "AttributeData", "WIN32_FILE_ATTRIBUTE_DATA", created="ftCreationTime",
            modified="ftLastWriteTime", size_high="nFileSizeHigh")
    binding("windows/files", "HandleData", "BY_HANDLE_FILE_INFORMATION", created="ftCreationTime",
            volume="dwVolumeSerialNumber", index_low="nFileIndexLow")
    binding("windows/files", "StandardInfo", "FILE_STANDARD_INFO", links="NumberOfLinks",
            directory="Directory")
    binding("windows/files", "BasicInfo", "FILE_BASIC_INFO", changed="ChangeTime",
            attributes="FileAttributes", created="CreationTime")
    binding("windows/memory", "MemoryStatus", "MEMORYSTATUSEX", total="ullTotalPhys",
            extended_virtual="ullAvailExtendedVirtual")
    binding("windows/power", "PowerStatus", "SYSTEM_POWER_STATUS", percent="BatteryLifePercent",
            remaining="BatteryLifeTime", full="BatteryFullLifeTime", line="ACLineStatus",
            flags="BatteryFlag")
    binding("windows/process", "Io", "IO_COUNTERS", read_bytes="ReadTransferCount",
            write_bytes="WriteTransferCount", other_bytes="OtherTransferCount")
    binding("windows/process", "Counters", "PROCESS_MEMORY_COUNTERS_EX", resident="WorkingSetSize",
            pagefile="PagefileUsage", private_usage="PrivateUsage", peak_resident="PeakWorkingSetSize",
            peak_pagefile="PeakPagefileUsage")
    binding("windows/system", "VersionInfo", "OSVERSIONINFOEXW", service_pack="szCSDVersion",
            product="wProductType", major="dwMajorVersion", build="dwBuildNumber")
    binding("windows/system", "SystemInfo", "SYSTEM_INFO", page_size="dwPageSize",
            active_mask="dwActiveProcessorMask", granularity="dwAllocationGranularity")
    binding("windows/timezone", "Calendar", "SYSTEMTIME", millisecond="wMilliseconds")
    binding("windows/timezone", "Rules", "TIME_ZONE_INFORMATION", standard_date="StandardDate",
            daylight_date="DaylightDate", daylight_bias="DaylightBias", standard_name="StandardName",
            daylight_name="DaylightName")
    binding("windows/timezone", "DynamicZone", "DYNAMIC_TIME_ZONE_INFORMATION", key="TimeZoneKeyName",
            disabled="DynamicDaylightTimeDisabled")
    binding("windows/typography", "LogFont", "LOGFONTW", face="lfFaceName", weight="lfWeight",
            charset="lfCharSet")
    binding("windows/typography", "NonClient", "NONCLIENTMETRICSW", caption="lfCaptionFont",
            menu="lfMenuFont", message="lfMessageFont", small_caption="lfSmCaptionFont",
            status="lfStatusFont", padded_border="iPaddedBorderWidth")
    binding("windows/typography", "Extent", "SIZE")
    binding("windows/typography", "TextMetric", "TEXTMETRICW", characters="tmFirstChar",
            attributes="tmItalic", ascent="tmAscent", descent="tmDescent",
            external_leading="tmExternalLeading")
    binding("windows/volume", "StorageInfo", "FILE_STORAGE_INFO",
            physical_atomic="PhysicalBytesPerSectorForAtomicity",
            partition_offset="ByteOffsetForPartitionAlignment", flags="Flags",
            sector_offset="ByteOffsetForSectorAlignment")
    binding("winldap/policy", "Object", "GROUP_POLICY_OBJECTW", name="szGPOName", next="pNext",
            extensions="lpExtensions", target="lpLink", directory="lpDSPath", file="lpFileSysPath",
            display="lpDisplayName", previous="pPrev", link="GPOLink")
    binding("winldap/winldap", "Timeout", "LDAP_TIMEVAL", micros="tv_usec")
    binding("winldap/winldap", "Ber", "BERVAL", bytes="bv_val")
    binding("winldap/winldap", "Control", "LDAPControlW", data="ldctl_value",
            critical="ldctl_iscritical")
    binding("winldap/winldap", "Modification", "LDAPModW", name="mod_type", values="mod_vals",
            operation="mod_op")
    return tests


def header_values(work, compiler, objcopy, tests):
    """Read a table of constants from the target object without executing it."""
    entries = ["sizeof(void *)", "sizeof(WCHAR)", *(sdk for _, _, sdk in tests), "0x12345678"]
    table = ',\n    '.join(entries)
    source = HEADERS + f"""
__attribute__((section(".layout"))) const uint32_t layout[] = {{
    {table}
}};
"""
    probe, obj, data = work / "layout.c", work / "layout.o", work / "layout.bin"
    probe.write_text(source, encoding="ascii")
    subprocess.run([compiler, "-std=c11", "-c", probe, "-o", obj], check=True)
    subprocess.run([objcopy, "-O", "binary", "-j", ".layout", obj, data], check=True)
    # A COFF section may have trailing padding. Ignore only bytes after
    # the sentinel and check the target pointer and character widths.
    values = struct.unpack_from(f"<{len(entries)}I", data.read_bytes())
    if values[:2] != (8, 2) or values[-1] != 0x12345678:
        raise ValueError("expected a little-endian Win64 layout table")
    return values[2:-1]


def check(args, work):
    tests = comparisons()
    values = header_values(work, args.compiler, args.objcopy, tests)
    assertions = defaultdict(list)
    for (module, expression, sdk), value in zip(tests, values, strict=True):
        assertions[module].append(f'const _: () = assert!({expression} == {value}, "{sdk}");')

    # Work only with the two explicit source lists from Make. The build
    # directories also hold unrelated examples, native clients and tests.
    for path in args.sources:
        relative = path.relative_to("build")
        if relative.parent.as_posix() not in {"windows", "winldap"} or path.suffix != ".rs":
            raise ValueError(f"unexpected source file {path}")
        dest = work / relative
        dest.parent.mkdir(exist_ok=True)
        shutil.copyfile(path, dest)
    for module, lines in assertions.items():
        path = work / (module + ".rs")
        text = path.read_text(encoding="utf-8")
        checks = "\n".join(lines) + "\n"
        if module == "winldap/policy":
            # GROUP_POLICY_OBJECTW is private to the Win64 implementation.
            start = "mod local {\n"
            if text.count(start) != 1:
                raise ValueError("missing local group policy implementation")
            text = text.replace(start, start + checks)
        else:
            text += "\n" + checks
        path.write_text(text, encoding="utf-8")

    for kit in ("windows", "winldap"):
        subprocess.run([args.backend, "--edition=2024", "--target=x86_64-pc-windows-gnu",
                        "--crate-type=rlib", "--crate-name=rustv_" + kit, "--emit=metadata",
                        "--out-dir", work, work / kit / "lib.rs"], check=True)
    print(f"Checked {len(tests)} native Win64 sizes, alignments and field offsets.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--compiler", required=True)
    parser.add_argument("--objcopy", required=True)
    parser.add_argument("--backend", required=True)
    parser.add_argument("sources", nargs="+", type=Path)
    with tempfile.TemporaryDirectory(dir="build", prefix=".win64-layout-") as folder:
        check(parser.parse_args(), Path(folder))
