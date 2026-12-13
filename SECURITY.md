# Security Policy

## Supported Versions

Only the latest release gets security fixes.

## Report a Vulnerability

Do not open a public issue for a vulnerability.

1. Open the [Security tab](https://github.com/Jumas/gosleep/security) of this repository.
2. Click "Report a vulnerability".
3. Describe the problem, the affected version, and the steps to reproduce it.

gosleep is a personal project. Replies come on a best-effort basis.

## Scope

In scope:

- Access to `/api/*` without the bearer token.
- A way to guess or read the token from the network.
- A way for the local user to end a lock without the web interface, other than the known limits below.
- Crashes or hangs caused by HTTP requests.

Out of scope:

- Ctrl+Alt+Del and Task Manager. Windows does not let an application block them.
- Changes to `HKCU\Software\gosleep` by the local user.
- Plain HTTP on the local network. gosleep has no TLS. Use it only on a trusted network.
- Attacks that need administrator rights on the computer.
