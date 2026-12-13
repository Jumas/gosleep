# gosleep

Lock your child's computer at bedtime, right from your phone.

gosleep is a small, free parental control tool for screen time at night. It runs in the background on the child's computer. A parent opens its web interface from a phone or a laptop on the home network. The lock screen shows "Go to sleep" in the center of every monitor. The parent can change this text and its colors.

Platform: Windows.

<p align="center">
  <img src="docs/lock-screen.png" alt="gosleep lock screen: white &quot;Go to sleep&quot; text on a black background" width="640">
</p>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/web-dark.png">
    <img src="docs/web-light.png" alt="gosleep web interface on a phone: status, lock timer, and lock screen text" width="320">
  </picture>
</p>

## Features

- **Lock now.** A full-screen black window covers all monitors. Keyboard and mouse input is blocked.
- **Lock after a timer.** A countdown shows in the top-right corner. At zero the screen locks.
- **Unlock.** Only the web interface can end the lock.
- **Custom text.** The parent sets the lock screen text, also during a lock. Long text wraps and stays centered.
- **Custom colors.** The parent picks the text and background colors. The default is white on black.
- **Extra time.** A new timer during a lock unlocks the screen and starts the countdown.
- **Persistent state.** A reboot or a killed process does not end a lock or a timer.

<p align="center">
  <img src="docs/countdown.png" alt="Minecraft on the child's computer with the gosleep countdown 12:34 in the top-right corner" width="640"><br>
  <sub>Game screenshot: <a href="https://commons.wikimedia.org/wiki/File:Minecraft_Beta_1.8.1_Gameplay_Screenshot.png">Minecraft Beta 1.8.1</a> by Xbox México, <a href="https://creativecommons.org/licenses/by/3.0/">CC BY 3.0</a>, via Wikimedia Commons. Cropped, countdown and arrow added. gosleep is not affiliated with Mojang or Microsoft.</sub>
</p>

## First Run

1. Start `gosleep.exe`.
2. Answer the autostart prompt.
3. Copy the address and the token from the access dialog (Ctrl+C copies the text).
4. Open the link with `#t=<token>` on your phone once. The browser keeps the token.
5. Allow gosleep in the Windows Firewall prompt for private networks.

Show the access dialog again:

```powershell
gosleep.exe --show-access
```

## Change the Port

The default port is 7533. Another app can already use it.

1. Run `gosleep.exe --port 8080` (any free port from 1 to 65535).
2. If gosleep is already running, stop it with "Quit" in the web interface. Then start it again.
3. Copy the new link from the access dialog.
4. Open the new link on your phone once. The browser keeps the token per address and port.

`--port 0` restores the default port. The Windows Firewall rule needs no change.

## Web API

All `/api/*` requests need `Authorization: Bearer <token>`.

| Method | Path | Action |
| --- | --- | --- |
| GET | `/api/status` | Returns `{"locked":bool,"remaining":seconds or null,"message":text,"text_color":"#rrggbb","background_color":"#rrggbb"}` |
| POST | `/api/lock` | Locks now |
| POST | `/api/unlock` | Unlocks and cancels the timer |
| POST | `/api/timer?minutes=N` | Starts an N-minute timer (1-600) |
| POST | `/api/cancel` | Cancels the timer |
| POST | `/api/message` | Sets the lock screen text from the UTF-8 body (empty restores the default) |
| POST | `/api/colors?text=RRGGBB&background=RRGGBB` | Sets the lock screen colors (`reset=1` restores the default) |
| POST | `/api/quit` | Stops the application |

## Settings

The registry key `HKCU\Software\gosleep` holds the settings and the state.

| Value | Type | Meaning |
| --- | --- | --- |
| `Token` | REG_SZ | Access token, created on first run |
| `Port` | REG_DWORD | HTTP port, default 7533 |
| `Locked` | REG_DWORD | 1 while the screen is locked |
| `Deadline` | REG_QWORD | Unix time when the timer ends, 0 if none |
| `AutostartNeverAsk` | REG_DWORD | 1 suppresses the autostart prompt |
| `Message` | REG_SZ | Lock screen text, empty for the default |
| `TextColor` | REG_DWORD | Lock screen text color, `0xRRGGBB` |
| `BackgroundColor` | REG_DWORD | Lock screen background color, `0xRRGGBB` |

Autostart uses the value `gosleep` in `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`.

Emergency unlock on the computer itself:

```powershell
reg add HKCU\Software\gosleep /v Locked /t REG_DWORD /d 0 /f
```

Then end `gosleep.exe` in Task Manager and start it again.

## Known Limits

- Windows does not let an application block Ctrl+Alt+Del. From there a user can open Task Manager and end gosleep. The lock returns at the next start.
- A game in exclusive full-screen mode can hide the countdown.

## Build

```powershell
cargo build --release
```

The binary is `target\release\gosleep.exe`.

Cross build from Linux (needs the `mingw-w64-gcc` package):

```bash
rustup target add x86_64-pc-windows-gnu
cargo build --release --target x86_64-pc-windows-gnu
```

The binary is `target/x86_64-pc-windows-gnu/release/gosleep.exe`.
