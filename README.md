# RustyTask

A lightweight Rust process manager inspired by Windows Task Manager. It shows
system CPU and memory usage and lists running processes, sorted by memory use.
It runs on Windows, Linux, and macOS.

## Run

```sh
cargo run
```

Press Enter or `r` to refresh, `k <pid>` to request process termination (after
confirmation), `h` for help, or `q` to quit. Terminating another user's process
may require elevated permissions.