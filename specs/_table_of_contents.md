# Spec Table of Contents

> Index of gosleep specifications. Read only the file(s) whose **Concerns**
> match your task. Do not guess from filenames or read all of them.

## How to use this index

- `file`: path relative to `specs/`.
- `purpose`: one-line summary of the spec.
- `concerns`: keyword tags. Match them against your task.
- `depends_on`: other specs you may need for full context.

---

## Specs

### [architecture.md](architecture.md)
- **purpose**: Modules, threads, startup order, and the shared lock state.
- **concerns**: architecture, modules, threads, state, Mutex, notify,
  controller window, message loop, single instance, registry state
- **depends_on**: none

### [lock-and-timer.md](lock-and-timer.md)
- **purpose**: The full-screen lock, input blocking, and the countdown overlay.
- **concerns**: lock screen, "Go to sleep", monitors, topmost, foreground,
  WH_KEYBOARD_LL, WH_MOUSE_LL, countdown, timer, overlay, deadline
- **depends_on**: architecture.md

### [web-interface.md](web-interface.md)
- **purpose**: HTTP server, API routes, bearer token, and the web page.
- **concerns**: web, HTTP, tiny_http, API, token, bearer, port, index.html,
  firewall, LAN address
- **depends_on**: architecture.md

### [autostart-and-tray.md](autostart-and-tray.md)
- **purpose**: Run key autostart prompt, tray icon and menu, access dialog.
- **concerns**: autostart, Run key, TaskDialog, never ask, tray, menu,
  TaskbarCreated, access dialog, --show-access
- **depends_on**: architecture.md, build-release.md

### [build-release.md](build-release.md)
- **purpose**: Build on Windows and Linux, resources, checks, CI, audits, releases.
- **concerns**: build, cross build, mingw, winres, icon, manifest, DPI,
  version resource, clippy, rustfmt, pre-commit, CI, GitHub Actions, release, tag,
  cargo-deny, deny.toml, advisories, licenses, Dependabot, CodeQL, code scanning,
  secret scanning, SonarQube Cloud, Sonar, git-cliff, cliff.toml, release notes
- **depends_on**: none

---

## Common task → spec quick map

| If your task is about… | Read |
|------------------------|------|
| Understanding the whole design | architecture.md |
| What the child sees, input blocking | lock-and-timer.md |
| Remote control, API, token | web-interface.md |
| Start with Windows, tray menu | autostart-and-tray.md |
| Compiling, checks, releasing | build-release.md |
