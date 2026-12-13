# Web Interface

Part of the gosleep spec set. See [architecture.md](architecture.md).

## Server

- `tiny_http` on `0.0.0.0:<port>`. Default port 7533, override with `HKCU\Software\gosleep\Port`.
- `--port N` saves `N` to `Port`. `0` restores the default. An invalid value shows an error box and exits.
- A running instance keeps its port. A second start with `--port` saves the value, shows "Restart gosleep", and exits.
- One thread, one request at a time.
- The tray menu and the access dialog show the LAN address. A UDP `connect` to 8.8.8.8 picks it; no packet is sent.

## Token

- 16 random bytes from `getrandom`, stored as 32 hex characters in `HKCU\Software\gosleep\Token`.
- Created on first run. It stays the same across restarts.
- If `getrandom` fails, the app shows an error box and exits. It never uses a fallback token.
- To issue a new token, delete the `Token` value and restart the app.
- Compared in constant time. A failed check waits 500 ms before the 401 reply.

## Routes

| Method | Path | Auth | Action |
|--------|------|------|--------|
| GET | `/`, `/index.html` | no | Web page |
| GET | `/api/status` | yes | Current status |
| POST | `/api/lock` | yes | Lock now |
| POST | `/api/unlock` | yes | Unlock, clear timer |
| POST | `/api/timer?minutes=N` | yes | Start timer, N in 1..=600 |
| POST | `/api/cancel` | yes | Clear timer |
| POST | `/api/message` | yes | Set the lock screen text |
| POST | `/api/colors?text=RRGGBB&background=RRGGBB` | yes | Set the lock screen colors |
| POST | `/api/colors?reset=1` | yes | Restore the default colors |
| POST | `/api/quit` | yes | Stop the application |

Status response for every successful state route:

```json
{"locked": false, "remaining": 542, "message": "Go to sleep",
 "text_color": "#ffffff", "background_color": "#000000"}
```

- `remaining` is `null` when no timer runs.
- `message` is the text the lock screen shows.
- `text_color` and `background_color` are the lock screen colors.

## Lock Screen Text

- `POST /api/message` takes the text as a UTF-8 body. Only the first 4096 bytes are read.
- The server keeps line breaks and removes other control characters.
- It trims spaces and keeps at most 200 characters.
- An empty text restores the default "Go to sleep".
- The text is saved in `HKCU\Software\gosleep\Message`.
- A change shows on a locked screen at once.

## Lock Screen Colors

- `POST /api/colors` takes `text` and `background` as six hex digits without `#`.
- Either parameter may be missing; the other color stays.
- An invalid value or no parameter gives 400.
- `reset=1` restores white text on a black background.
- The colors are saved in `TextColor` and `BackgroundColor` (REG_DWORD, `0xRRGGBB`).
- A change shows on a locked screen at once.

## Web Page

- English UI, light and dark themes, works on a phone.
- The favicon and the header logo are `icon.svg`, inlined as a `data:` URI.
- So `GET /` stays the only public route.
- The token is kept in `localStorage` under `gosleep-token`.
- `localStorage` is per origin. After a port change, open the access link again.
- A link `http://host:port/#t=TOKEN` saves the token and removes it from the address bar.
- The token field accepts the bare token or the whole access link.
- The page polls `/api/status` every second.
- The "Lock screen text" block shows a preview with the current text and colors.
- It sets a new text. Two `<input type="color">` pickers set the colors on `change`.
- Polling does not overwrite a picker that has focus.

## Firewall

Windows asks once to allow the app on the network. The parent must allow private networks.
