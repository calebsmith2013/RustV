# Manage a Linux user timer

A timer relaunches the installed executable from its saved working directory. Reserve an entry argument for the worker and a separate argument for the actual job. Names accept 1 through 100 ASCII letters, digits, hyphens or underscores. The examples show status by default and require an explicit command to change a timer.

## Inspect or remove a named timer

Run with no arguments to see the state of the example timer. Supply `remove` only if you intend to delete its schedule and any associated desktop login entry. Use a distinct name for each application.

```rustv
use std service;

fn main() -> result<unit> {
    let name = "rustv-guide-demo";
    let argv = args();
    if list_len(argv) == 1 && path_text(argv[0])? == "remove" {
        service.remove(name)?;
    }
    print(service.status(name)?);
    return ok(());
}
```

### `service.status`

Return a human-readable installation state. Possible outputs include `not installed`, `active` and `stopped`, with the interval in seconds when installed. Invalid names and unreadable state return errors.

### `service.remove`

Remove the named schedule and its managed login entry. An absent schedule is accepted. A running job can finish, but no new invocation starts after successful removal.

## Route timer commands in one executable

Compile to a stable location. Running with no arguments prints status. The `install` command saves the current executable and schedules a short job after 60 seconds and then every hour. `login` also registers a desktop login action. `start` resumes an installed timer. Use `remove` to undo installation. Only run the modifying commands in a user account where you intend those changes.

```rustv
use std service;

fn main() -> result<unit> {
    let name = "rustv-guide-demo";
    let argv = args();
    if list_len(argv) == 0 {
        print(service.status(name)?);
        return ok(());
    }
    let command = path_text(argv[0])?;
    if command == "worker" && list_len(argv) == 2 {
        return service.serve(path_text(argv[1])?);
    }
    if command == "job" { return ok(()); }
    if command == "start" { return service.start(name, "worker"); }
    if command == "remove" { return service.remove(name); }
    let job = [path("job")];
    if command == "install" {
        return service.install(name, "worker", job, 60, 3600);
    }
    if command == "login" {
        return service.install_on_login(name, "worker", job, 60, 3600, [path("start")]);
    }
    return err("Unknown timer command");
}
```

### `service.install`

Save a per-user schedule for the current executable and start its worker. `first` is the initial delay in seconds and `interval` is the positive repeat interval. Both are limited to 31,536,000 seconds. The job receives `args` in the original working directory.

### `service.install_on_login`

Install the timer and add a desktop autostart entry with separate `login_args`. Route those arguments to `service.start`. Installation requires a user-owned configuration directory and arguments representable in the desktop entry.

### `service.start`

Start an installed timer’s worker if it is stopped. The saved program receives `entry` followed by the timer name. An active worker is left running. Missing schedules and startup failures return errors.

### `service.serve`

Enter the long-running worker for the named schedule. Call it from the worker branch before printing output. It signals readiness, waits for each job to finish, records the last exit status and stops when the schedule is removed.
