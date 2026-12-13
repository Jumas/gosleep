//! Per-user settings and lock state, stored in the HKCU registry hive.

use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::ERROR_SUCCESS;
use windows_sys::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE, REG_DWORD, REG_OPTION_NON_VOLATILE, REG_QWORD, REG_SZ,
    REG_VALUE_TYPE, RRF_RT_REG_DWORD, RRF_RT_REG_QWORD, RRF_RT_REG_SZ, RegCloseKey,
    RegCreateKeyExW, RegGetValueW, RegSetValueExW,
};

pub const SETTINGS_KEY: &str = "Software\\gosleep";
pub const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";

const TOKEN_VALUE: &str = "Token";
const PORT_VALUE: &str = "Port";
const LOCKED_VALUE: &str = "Locked";
const DEADLINE_VALUE: &str = "Deadline";
const NEVER_ASK_VALUE: &str = "AutostartNeverAsk";
const MESSAGE_VALUE: &str = "Message";
const TEXT_COLOR_VALUE: &str = "TextColor";
const BACKGROUND_COLOR_VALUE: &str = "BackgroundColor";

pub const DEFAULT_PORT: u16 = 7533;

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Returns the access token and true if this call created it.
pub fn load_or_create_token() -> Result<(String, bool), getrandom::Error> {
    if let Some(token) = read_string(SETTINGS_KEY, TOKEN_VALUE).filter(|t| !t.is_empty()) {
        return Ok((token, false));
    }
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes)?;
    let token: String = bytes.iter().map(|b| format!("{:02x}", b)).collect();
    write_string(SETTINGS_KEY, TOKEN_VALUE, &token);
    Ok((token, true))
}

pub fn port() -> u16 {
    read_dword(SETTINGS_KEY, PORT_VALUE)
        .and_then(|p| u16::try_from(p).ok())
        .filter(|&p| p != 0)
        .unwrap_or(DEFAULT_PORT)
}

/// Port 0 restores the default: `port()` ignores it.
pub fn write_port(port: u16) -> bool {
    write_value(
        SETTINGS_KEY,
        PORT_VALUE,
        REG_DWORD,
        &u32::from(port).to_ne_bytes(),
    )
}

pub fn read_locked() -> bool {
    read_dword(SETTINGS_KEY, LOCKED_VALUE) == Some(1)
}

pub fn write_locked(locked: bool) {
    write_value(
        SETTINGS_KEY,
        LOCKED_VALUE,
        REG_DWORD,
        &(locked as u32).to_ne_bytes(),
    );
}

/// Unix time in seconds, or None when no timer runs.
pub fn read_deadline() -> Option<u64> {
    read_qword(SETTINGS_KEY, DEADLINE_VALUE).filter(|&d| d != 0)
}

pub fn write_deadline(deadline: Option<u64>) {
    write_value(
        SETTINGS_KEY,
        DEADLINE_VALUE,
        REG_QWORD,
        &deadline.unwrap_or(0).to_ne_bytes(),
    );
}

/// The lock screen text, or None when the default is used.
pub fn read_message() -> Option<String> {
    read_string(SETTINGS_KEY, MESSAGE_VALUE).filter(|m| !m.is_empty())
}

pub fn write_message(message: &str) {
    write_string(SETTINGS_KEY, MESSAGE_VALUE, message);
}

/// Lock screen colors as 0xRRGGBB, or None when a value is missing or invalid.
pub fn read_colors() -> (Option<u32>, Option<u32>) {
    let read = |value| read_dword(SETTINGS_KEY, value).filter(|&c| c <= 0xFF_FFFF);
    (read(TEXT_COLOR_VALUE), read(BACKGROUND_COLOR_VALUE))
}

pub fn write_colors(text: u32, background: u32) {
    for (value, color) in [
        (TEXT_COLOR_VALUE, text),
        (BACKGROUND_COLOR_VALUE, background),
    ] {
        write_value(SETTINGS_KEY, value, REG_DWORD, &color.to_ne_bytes());
    }
}

pub fn autostart_never_ask() -> bool {
    read_dword(SETTINGS_KEY, NEVER_ASK_VALUE) == Some(1)
}

pub fn set_autostart_never_ask() {
    write_value(
        SETTINGS_KEY,
        NEVER_ASK_VALUE,
        REG_DWORD,
        &1u32.to_ne_bytes(),
    );
}

pub fn read_string(key: &str, value: &str) -> Option<String> {
    let mut buf = [0u16; 1024];
    let mut size = std::mem::size_of_val(&buf) as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            wide(key).as_ptr(),
            wide(value).as_ptr(),
            RRF_RT_REG_SZ,
            null_mut(),
            buf.as_mut_ptr().cast(),
            &mut size,
        )
    };
    if status != ERROR_SUCCESS {
        return None;
    }
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    Some(String::from_utf16_lossy(&buf[..len]))
}

pub fn write_string(key: &str, value: &str, data: &str) -> bool {
    let data = wide(data);
    let bytes: Vec<u8> = data.iter().flat_map(|c| c.to_le_bytes()).collect();
    write_value(key, value, REG_SZ, &bytes)
}

fn read_dword(key: &str, value: &str) -> Option<u32> {
    let mut data = 0u32;
    let mut size = std::mem::size_of::<u32>() as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            wide(key).as_ptr(),
            wide(value).as_ptr(),
            RRF_RT_REG_DWORD,
            null_mut(),
            (&mut data as *mut u32).cast(),
            &mut size,
        )
    };
    (status == ERROR_SUCCESS).then_some(data)
}

fn read_qword(key: &str, value: &str) -> Option<u64> {
    let mut data = 0u64;
    let mut size = std::mem::size_of::<u64>() as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            wide(key).as_ptr(),
            wide(value).as_ptr(),
            RRF_RT_REG_QWORD,
            null_mut(),
            (&mut data as *mut u64).cast(),
            &mut size,
        )
    };
    (status == ERROR_SUCCESS).then_some(data)
}

fn write_value(key: &str, value: &str, kind: REG_VALUE_TYPE, data: &[u8]) -> bool {
    let mut hkey: HKEY = null_mut();
    let status = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            wide(key).as_ptr(),
            0,
            null(),
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            null(),
            &mut hkey,
            null_mut(),
        )
    };
    if status != ERROR_SUCCESS {
        log::warn!("Cannot open HKCU\\{} (error {})", key, status);
        return false;
    }
    let status = unsafe {
        RegSetValueExW(
            hkey,
            wide(value).as_ptr(),
            0,
            kind,
            data.as_ptr(),
            data.len() as u32,
        )
    };
    unsafe { RegCloseKey(hkey) };
    if status != ERROR_SUCCESS {
        log::warn!("Cannot write HKCU\\{}\\{} (error {})", key, value, status);
        return false;
    }
    true
}
