//! First-run prompt that offers to start gosleep with Windows (HKCU Run key).

use crate::settings::{self, RUN_KEY, wide};
use crate::tray::load_app_icon;
use std::ptr::{null, null_mut};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Controls::{
    ICC_STANDARD_CLASSES, INITCOMMONCONTROLSEX, InitCommonControlsEx, TASKDIALOG_BUTTON,
    TASKDIALOGCONFIG, TDF_ALLOW_DIALOG_CANCELLATION, TDF_USE_HICON_MAIN, TaskDialogIndirect,
};

const RUN_VALUE: &str = env!("CARGO_PKG_NAME");

const BTN_YES: i32 = 100;
const BTN_NO: i32 = 101;
const BTN_NEVER: i32 = 102;

fn run_command() -> Option<String> {
    let exe = std::env::current_exe().ok()?;
    Some(format!("\"{}\"", exe.display()))
}

/// True only if the Run entry starts this exact executable.
pub fn is_registered() -> bool {
    match (settings::read_string(RUN_KEY, RUN_VALUE), run_command()) {
        (Some(stored), Some(expected)) => stored.eq_ignore_ascii_case(&expected),
        _ => false,
    }
}

fn register() {
    let Some(command) = run_command() else {
        log::warn!("Cannot resolve executable path for autostart");
        return;
    };
    if settings::write_string(RUN_KEY, RUN_VALUE, &command) {
        log::info!("Autostart entry created: {}", command);
    }
}

/// Asks on each launch until the user says Yes or "don't ask again".
pub fn maybe_prompt() {
    if is_registered() || settings::autostart_never_ask() {
        return;
    }

    let title = wide(env!("CARGO_PKG_NAME"));
    let instruction = wide("Start gosleep with Windows?");
    let content = wide(
        "gosleep runs in the background and takes screen lock commands \
         from the web interface on the local network.",
    );
    let yes = wide("Yes");
    let no = wide("No");
    let never = wide("No, don't ask again");
    let buttons = [
        TASKDIALOG_BUTTON {
            nButtonID: BTN_YES,
            pszButtonText: yes.as_ptr(),
        },
        TASKDIALOG_BUTTON {
            nButtonID: BTN_NO,
            pszButtonText: no.as_ptr(),
        },
        TASKDIALOG_BUTTON {
            nButtonID: BTN_NEVER,
            pszButtonText: never.as_ptr(),
        },
    ];

    let mut result = 0i32;
    let hr = unsafe {
        let icc = INITCOMMONCONTROLSEX {
            dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
            dwICC: ICC_STANDARD_CLASSES,
        };
        InitCommonControlsEx(&icc);

        let mut cfg: TASKDIALOGCONFIG = std::mem::zeroed();
        cfg.cbSize = std::mem::size_of::<TASKDIALOGCONFIG>() as u32;
        cfg.hInstance = GetModuleHandleW(null());
        cfg.dwFlags = TDF_USE_HICON_MAIN | TDF_ALLOW_DIALOG_CANCELLATION;
        cfg.Anonymous1.hMainIcon = load_app_icon();
        cfg.pszWindowTitle = title.as_ptr();
        cfg.pszMainInstruction = instruction.as_ptr();
        cfg.pszContent = content.as_ptr();
        cfg.cButtons = buttons.len() as u32;
        cfg.pButtons = buttons.as_ptr();
        cfg.nDefaultButton = BTN_YES;

        TaskDialogIndirect(&cfg, &mut result, null_mut(), null_mut())
    };
    if hr < 0 {
        log::warn!("Autostart prompt failed (HRESULT {:#x})", hr);
        return;
    }

    match result {
        BTN_YES => register(),
        // Ask again on the next launch.
        BTN_NO => {}
        // "Don't ask again", or the dialog was closed with Esc or X.
        _ => settings::set_autostart_never_ask(),
    }
}
