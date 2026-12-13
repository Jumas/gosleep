# Architecture

gosleep is a Windows tray utility. A parent locks the child's screen from a LAN web page.

## Modules

| File | Role |
|------|------|
| `src/main.rs` | Single-instance mutex, startup order, message loop |
| `src/state.rs` | Lock state (`locked`, `deadline`, `message`, colors) behind a `Mutex`, saved to the registry |
| `src/ui.rs` | Controller window, lock windows, input hooks, countdown overlay |
| `src/web.rs` | HTTP server thread, API routes, token check |
| `src/index.html` | Web page, embedded with `include_str!` |
| `src/tray.rs` | Tray icon and menu |
| `src/autostart.rs` | Run key autostart prompt |
| `src/settings.rs` | Registry helpers, token, port |

## Threads

1. The main thread owns every window and both low-level hooks.
2. The web thread serves requests one at a time.
3. The web thread changes `state` and calls `ui::notify()`.
4. `ui::notify()` posts `WM_APP_SYNC` to the controller window.
5. The controller applies the state in `sync()`.

A 500 ms `WM_TIMER` also calls `sync()`. It turns an expired timer into a lock and repaints the countdown.

## Startup Order

1. With `--port N`: save the port. Exit with an error box if the value is invalid.
2. Acquire the mutex `Local\gosleep_single_instance`. Exit if another instance holds it.
3. Load or create the token. Exit with an error box if `getrandom` fails. Read the port.
4. Load the state from the registry.
5. Create the controller window and the tray icon. Apply the state.
6. Start the web server. If the port is busy, show an error box with a `--port` hint.
7. If the screen is not locked: show the autostart prompt. On first run or after `--port`, show the access dialog.
8. Run the message loop until `WM_QUIT`.

## State

| Field | Registry value | Meaning |
|-------|----------------|---------|
| `locked` | `Locked` (REG_DWORD) | 1 while the screen is locked |
| `deadline` | `Deadline` (REG_QWORD) | Unix seconds when the timer ends, 0 if none |
| `message` | `Message` (REG_SZ) | Lock screen text, empty for the default |
| `text_color` | `TextColor` (REG_DWORD) | Lock screen text color, `0xRRGGBB` |
| `background_color` | `BackgroundColor` (REG_DWORD) | Lock screen background color, `0xRRGGBB` |

Rules:

- Lock: `locked = true`, timer cleared.
- Unlock: `locked = false`, timer cleared.
- Start timer: `locked = false`, new deadline. This grants extra time during a lock.
- A deadline in the past means locked. This also applies after a reboot.
