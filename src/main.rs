// Release builds run from the tray without a console window.
// Debug builds keep the console for logs and Ctrl+C.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(not(target_os = "windows"))]
compile_error!("gosleep supports only Windows.");

mod autostart;
mod settings;
mod state;
mod tray;
mod ui;
mod web;

use settings::wide;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE};
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetMessageW, MB_ICONERROR, MB_ICONINFORMATION, MB_OK, MB_SETFOREGROUND, MSG,
    MessageBoxW, TranslateMessage,
};

/// Holds the named mutex that marks the running instance.
struct SingleInstance(HANDLE);

impl Drop for SingleInstance {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { CloseHandle(self.0) };
        }
    }
}

fn acquire_single_instance() -> Option<SingleInstance> {
    let name = wide("Local\\gosleep_single_instance");
    unsafe {
        let handle = CreateMutexW(null(), 0, name.as_ptr());
        let taken = GetLastError() == ERROR_ALREADY_EXISTS;
        let guard = SingleInstance(handle);
        (!taken).then_some(guard)
    }
}

fn message_box(text: &str, flags: u32) {
    let title = wide(tray::APP_TITLE);
    let text = wide(text);
    unsafe {
        MessageBoxW(
            null_mut(),
            text.as_ptr(),
            title.as_ptr(),
            flags | MB_SETFOREGROUND,
        )
    };
}

/// MessageBox text can be copied with Ctrl+C, unlike a TaskDialog.
fn show_access(address: &str, token: &str) {
    message_box(
        &format!(
            "Web interface: {address}\n\
             Token: {token}\n\n\
             Link with the token (open it once on a phone or a laptop, \
             the browser keeps the token):\n{address}#t={token}\n\n\
             Ctrl+C copies this text. Show it again: gosleep.exe --show-access"
        ),
        MB_OK | MB_ICONINFORMATION,
    );
}

/// Reads `--port N`. None means the flag is absent.
fn port_arg() -> Option<Result<u16, String>> {
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--port" {
            let value = args.next().unwrap_or_default();
            return Some(value.parse::<u16>().map_err(|_| {
                format!(
                    "Invalid port \"{value}\". Use a number from 1 to 65535, \
                     or 0 for the default port {}.",
                    settings::DEFAULT_PORT
                )
            }));
        }
    }
    None
}

fn main() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info"))
        .format_timestamp_millis()
        .init();

    let port_changed = match port_arg() {
        None => false,
        Some(Ok(port)) => {
            if !settings::write_port(port) {
                message_box("Cannot save the port.", MB_OK | MB_ICONERROR);
                return;
            }
            true
        }
        Some(Err(e)) => {
            message_box(&e, MB_OK | MB_ICONERROR);
            return;
        }
    };

    let Some(_instance) = acquire_single_instance() else {
        log::info!("Another instance is already running, exiting.");
        // The running instance keeps its port: a restart from here could end a lock.
        if port_changed {
            message_box(
                &format!(
                    "Port {} is saved. Restart gosleep to use it.",
                    settings::port()
                ),
                MB_OK | MB_ICONINFORMATION,
            );
        }
        return;
    };

    // An all-zero token would be public knowledge, so no fallback.
    let (token, token_created) = match settings::load_or_create_token() {
        Ok(t) => t,
        Err(e) => {
            log::error!("Cannot generate a random token: {}", e);
            message_box(
                &format!("Cannot generate an access token: {e}"),
                MB_OK | MB_ICONERROR,
            );
            return;
        }
    };
    let port = settings::port();
    let address = web::lan_address(port);
    state::load();

    if let Err(e) = ui::init(address.clone()) {
        log::error!("UI init failed: {}", e);
        message_box(&format!("Cannot start: {e}"), MB_OK | MB_ICONERROR);
        return;
    }

    if let Err(e) = web::spawn(port, token.clone()) {
        log::error!("Cannot listen on port {}: {}", port, e);
        message_box(
            &format!("Cannot open port {port}: {e}\n\nChoose another port: gosleep.exe --port N"),
            MB_OK | MB_ICONERROR,
        );
    }
    log::info!("Web interface: {}", address);

    // A dialog would sit under the lock screen with input blocked.
    if !state::tick().locked {
        autostart::maybe_prompt();
        if token_created || port_changed || std::env::args().any(|a| a == "--show-access") {
            show_access(&address, &token);
        }
    }

    let mut msg: MSG = unsafe { std::mem::zeroed() };
    loop {
        let ret = unsafe { GetMessageW(&mut msg, null_mut(), 0, 0) };
        if ret == 0 || ret == -1 {
            break;
        }
        unsafe {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }

    ui::shutdown();
    log::info!("Exited.");
}
