# Autostart, Tray, and Access Dialog

Part of the gosleep spec set. See [architecture.md](architecture.md).

## Autostart

- Registry: `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`, value `gosleep`, REG_SZ, quoted exe path.
- No elevation and no scheduled task.
- `is_registered()` is true only if the stored path matches the current exe (case-insensitive).

### Prompt

A TaskDialog asks "Start gosleep with Windows?" on start, unless already registered or suppressed.

| Button | Result |
|--------|--------|
| Yes | Write the Run value |
| No | Ask again on the next start |
| No, don't ask again | Set `HKCU\Software\gosleep\AutostartNeverAsk = 1` |

Closing the dialog with Esc or X counts as "don't ask again".

## Tray

- Icon: resource 101, tooltip `gosleep v<version>`.
- Right-click menu: the version and the web address, both grayed out.
- No Exit item. Only `POST /api/quit` stops the app.
- After an Explorer restart (`TaskbarCreated`) the icon is added again.

## Access Dialog

- A MessageBox with the address, the token, and a link with `#t=<token>`.
- Shown on first run (when the token is created), after `--port N`, and with `--show-access`.
- MessageBox text can be copied with Ctrl+C.
- Skipped while the screen is locked, because input is blocked.
