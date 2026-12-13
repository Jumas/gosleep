# Lock Screen and Countdown

Part of the gosleep spec set. See [architecture.md](architecture.md).

## Lock Screen

- One window per monitor, from `EnumDisplayMonitors`.
- Style: `WS_POPUP`, `WS_EX_TOPMOST | WS_EX_TOOLWINDOW`.
- Text: set from the web, default "Go to sleep". See [web-interface.md](web-interface.md).
- Colors: set from the web, default white text on a black background.
- Bold Segoe UI, centered on both axes, wrapped at word boundaries.
- The text area has a 5% margin on each side.
- The font height starts at 1/6 of the monitor height.
- It shrinks in 10% steps until the text fits. The minimum is 1/40 of the monitor height.
- A text or color change repaints the lock windows without ending the lock.
- The cursor is hidden through `WM_SETCURSOR`.
- `WM_CLOSE` and `SC_CLOSE` are ignored.
- `WM_DISPLAYCHANGE` rebuilds the windows for the new monitor layout.

## Keeping the Lock on Top

On every tick (500 ms) `keep_lock_on_top()`:

1. Calls `SetWindowPos(HWND_TOPMOST)` for each lock window.
2. If the foreground window is not a lock window, attaches to its thread with `AttachThreadInput`.
3. Calls `BringWindowToTop` and `SetForegroundWindow`, then detaches.

## Input Blocking

- While locked, `WH_KEYBOARD_LL` and `WH_MOUSE_LL` hooks drop all input.
- The hooks are removed on unlock.
- Windows handles Ctrl+Alt+Del and Win+L itself. No hook can block them.

## Countdown Overlay

- Shown while a timer runs and the screen is not locked.
- Position: top-right corner of the primary monitor work area.
- Size: height is 1/12 of the work area height (at least 48 px), width is 3 × height.
- Style: `WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_TOOLWINDOW`.
  Clicks pass through and it never takes focus.
- Alpha 230, dark red background, white text `mm:ss` (or `h:mm:ss` from one hour).
- At zero the state becomes locked and the overlay closes.

## Known Limits

- Task Manager (from Ctrl+Alt+Del) can end the process. The lock returns at the next start.
- A game in exclusive full-screen mode can hide the overlay.
