---
name: nested
description: Quickly start the Memrium compositor as a nested window and launch DE apps (term, files, view, calc, icons...) inside it. Use when asked to "run nested", "запусти нестед", or to start/show a memrium_* program.
---

# Nested compositor + apps

## Start the nested compositor
- Use the **installed** binary from PATH, run from `/tmp`: `memrium_compositor`.
  `target/release/memrium_compositor` run directly dies with `NoWaylandLib` (no libwayland outside the Nix wrapper).
- Run detached, log to the scratchpad:
  `cd /tmp && (nohup memrium_compositor > <scratchpad>/nested.log 2>&1 &)`
- Check first with `pgrep -a memrium_compositor`; do not start a second one.
- Wait ~5 s, then read the log. Success: `listening on WAYLAND_DISPLAY=memrium-1` and `xwayland: ready on DISPLAY=:1`.
- Harmless log lines: tray / `FileManager1` "name already taken" (the real session owns the bus names), onnxruntime glibc warning (falls back to tract).
- Installed build may be older than the source; if the user wants latest code, rebuild (see below).

## Launch an app inside it
Take the socket name from the log (`WAYLAND_DISPLAY=memrium-1`), then:
`WAYLAND_DISPLAY=memrium-1 nohup memrium_term > /dev/null 2>&1 &`
Apps in PATH: memrium_term, memrium_files [dir], memrium_view [file], memrium_calc, memrium_icons [name], memrium_paint [file], memrium_endorphin <file>, memrium_monitor, memrium_props, memrium_snake, memrium_preview.
Without `WAYLAND_DISPLAY=memrium-1` the app opens on the user's real desktop (`wayland-0`) — only do that if asked.

## Stop
`pkill -f memrium_compositor` — but only when the nested one is the only one running (a real `--session` compositor has the same name; check `pgrep -a` for `--session` first).

## Rebuild
Never `nix develop` inside liquid-de (copies 30 GB); see memory feedback-nix-develop-copies-project. Check `df -h` first (disk ~94% full).
