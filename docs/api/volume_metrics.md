# Find local volumes

Use `use sdk volume_metrics;` to list local volume roots without running
a command. When assembling a [portable kit](../portable-sdk.md), select
`--package volume_metrics` or the release packages.

## Check available space

List candidates once. Query capacity separately so a slow or missing
volume can be skipped without losing the rest. This example prints the
available block count and byte size of a block for each successful query.

```rustv
use sdk volume_metrics;

fn main() -> result<unit> {
    let listing = await_rust(volume_metrics.local())?;
    if listing.filtered { print("Some entries were excluded"); }
    for volume in listing.volumes {
        if let ok(stats) = space_with_timeout(volume.root, 500) {
            print(int_text(stats.available));
            print(int_text(stats.unit));
        }
    }
    return ok(());
}
```

### `volume_metrics.local`

Return a [listing](../api-types.md#volume_metricslisting) with a native
`root` path and an optional `filesystem` name per candidate. No directory
walk or capacity probe runs during enumeration. Mounts can change between
enumeration and a [space query](../system.md). Check the result each time.

- On Linux, the package filters the process's [mount table](https://man7.org/linux/man-pages/man5/proc_pid_mountinfo.5.html).
  It includes common local formats, tmpfs, devtmpfs and overlay.
  It skips stacked paths, network filesystems, autofs and unknown formats.
- On macOS it reads [cached mount entries](https://developer.apple.com/library/archive/documentation/System/Conceptual/ManPages_iPhoneOS/man2/getfsstat.2.html)
  marked local, excluding autofs and devfs.
- On Windows it selects [fixed and RAM drive letters](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-getdrivetypew).
  Directory-only mounts are outside this list. The filesystem name is absent.

`filtered` is true if any table entry or drive letter was skipped, including
virtual mounts. A listing error is distinct from an empty list. Do not use
a missing row as evidence that the underlying device was removed.
