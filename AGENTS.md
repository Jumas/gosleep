# gosleep Agent Guidelines

## Core Architecture
- **Rust Utility**: gosleep is a background Windows tray utility in Rust. It locks the screen on a command from a LAN web interface.
- **Dependency Management**: Uses standard `cargo` for dependencies and builds. `Cargo.toml` is the source of truth. Win32 bindings come from `windows-sys` (v0.101).
- **Windows Only**: No cross-platform abstraction. `src/main.rs` stops the build on other targets with `compile_error!`.
- **Entry Point**: `src/main.rs` holds the single-instance check, startup order, and the `GetMessageW` loop.
- **Thread Model**: All windows and hooks live on the main (UI) thread. The web server runs on its own thread.
- **State Ownership**: `src/state.rs` owns the lock state behind a `Mutex`. Other threads change it and call `ui::notify()`. Only `src/ui.rs` touches windows.
- **Persistence**: Every state change is written to `HKCU\Software\gosleep`. A restart must not end a lock or a timer.

## Security Rules
- **Token**: Every `/api/*` route MUST check the bearer token. Only `GET /` is public.
- **No Exit in the Tray**: The tray menu MUST NOT offer a way to stop the app or end a lock. Only the web interface can do that.
- **No Secrets in the Repo**: Never commit a real token, an IP address of the home network, or a registry export.

## Rust Coding Conventions
- **Formatting**: Code MUST follow `rustfmt` conventions and pass `cargo clippy`.
- **Typing & Ownership**: Leverage Rust's type system, enums, and ownership rules to guarantee memory and thread safety around OS-level hooks. Raw `HWND` values cross threads only as `usize`.
- **Error Handling**: Avoid `unwrap()` and `expect()` outside startup code. Log Win32 failures with `std::io::Error::last_os_error()`.
- **Unsafe Code**: Keep each `unsafe` block as small as practical. Edition 2024 requires explicit `unsafe` blocks inside `unsafe fn`.

## Specifications
- **[Spec Table of Contents](specs/_table_of_contents.md)**: The single index of all specifications. Read it first to find the spec for a task; do not guess by filename or read all specs.
- **Spec Conformance on Change**: When you change code that implements a documented feature, you MUST check the related spec. If the spec no longer matches, you MUST update it in the same change.
- **Spec Creation for New Features**: If no spec covers a new feature, you MUST create one and register it in the table of contents. A feature is not complete until a spec documents it.

## Workflow and Quality
- **Code Quality**: MUST run `cargo fmt` and `cargo clippy -- -D warnings` after major code changes and before each commit. On Linux add `--target x86_64-pc-windows-gnu`.
- **Pre-commit**: Hooks live in `.pre-commit-config.yaml`. Install them with `pre-commit install -t pre-commit -t commit-msg`. Do not skip them with `--no-verify`.
- **Git Protocol**: Agents MUST NOT stage, commit, or push changes without an explicit user request for EVERY individual commit. Approval for one task does not grant blanket permission for subsequent ones. The agent MUST provide a 'Hard Stop' before any Git operation, explicitly asking: "I am ready to commit/push these changes. Do you approve?" and waiting for a positive response. There are NO exceptions.
- **Releases**: Creating or pushing a version tag is a Git operation. It needs the same explicit approval.
- **Git Commits**: Use Conventional Commits (`feat:`, `fix:`, `docs:`, `refactor:`, `chore:`, `style:`, `test:`, `ci:`). No AI attribution in commit messages.
- **Temporary Files**: Use `.tmp/` for staging assets, downloads, or work-in-progress files before moving them to their final location.
- **Context7 MCP**: Encourage usage of Context7 MCP for getting the latest documentation, frameworks and dependencies versions as well as code examples.
