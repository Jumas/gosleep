//! UI thread: the hidden controller window, the lock screen, and the countdown.
//!
//! Other threads change `state` and call `notify()`. The controller then
//! applies the state to the windows. A 500 ms timer does the same, so an
//! expired countdown locks the screen even without a web request.

use crate::settings::wide;
use crate::{state, tray};
use std::cell::{Cell, RefCell};
use std::ptr::{null, null_mut};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, CreateFontW, CreateSolidBrush, DT_CALCRECT, DT_CENTER, DT_NOPREFIX, DT_SINGLELINE,
    DT_VCENTER, DT_WORDBREAK, DeleteObject, DrawTextW, EndPaint, EnumDisplayMonitors, FillRect,
    GetMonitorInfoW, HDC, HFONT, HMONITOR, InvalidateRect, MONITOR_DEFAULTTOPRIMARY, MONITORINFO,
    MonitorFromPoint, PAINTSTRUCT, SelectObject, SetBkMode, SetTextColor, TRANSPARENT,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    BringWindowToTop, CallNextHookEx, CreateWindowExW, DefWindowProcW, DestroyWindow,
    GetClientRect, GetForegroundWindow, GetWindowThreadProcessId, HHOOK, HWND_TOPMOST, LWA_ALPHA,
    PostMessageW, PostQuitMessage, RegisterClassW, RegisterWindowMessageW, SC_CLOSE, SW_HIDE,
    SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW, SetCursor,
    SetForegroundWindow, SetLayeredWindowAttributes, SetTimer, SetWindowPos, SetWindowsHookExW,
    ShowWindow, UnhookWindowsHookEx, WH_KEYBOARD_LL, WH_MOUSE_LL, WM_APP, WM_CLOSE, WM_CONTEXTMENU,
    WM_DISPLAYCHANGE, WM_ERASEBKGND, WM_PAINT, WM_RBUTTONUP, WM_SETCURSOR, WM_SYSCOMMAND, WM_TIMER,
    WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT,
    WS_POPUP,
};
use windows_sys::core::BOOL;

const CONTROLLER_CLASS: &str = "gosleep_controller";
const LOCK_CLASS: &str = "gosleep_lock";
const COUNTDOWN_CLASS: &str = "gosleep_countdown";

const WM_APP_SYNC: u32 = WM_APP + 1;
const WM_APP_QUIT: u32 = WM_APP + 2;
const TICK_TIMER_ID: usize = 1;
const TICK_MS: u32 = 500;

const fn rgb(r: u8, g: u8, b: u8) -> u32 {
    r as u32 | (g as u32) << 8 | (b as u32) << 16
}

// HWND is a raw pointer and not Send, so other threads see it as a number.
static CONTROLLER: AtomicUsize = AtomicUsize::new(0);
static WEB_ADDRESS: OnceLock<String> = OnceLock::new();
// Explorer broadcasts this message after a restart; the icon must be added again.
static WM_TASKBAR_CREATED: AtomicUsize = AtomicUsize::new(0);

thread_local! {
    static LOCK_WINDOWS: RefCell<Vec<HWND>> = const { RefCell::new(Vec::new()) };
    static HOOKS: Cell<(HHOOK, HHOOK)> = const { Cell::new((null_mut(), null_mut())) };
    static COUNTDOWN: Cell<HWND> = const { Cell::new(null_mut()) };
    static REMAINING: Cell<u64> = const { Cell::new(0) };
    static LOCK_LOOK: RefCell<Option<state::Appearance>> = const { RefCell::new(None) };
}

/// Wakes the UI thread to apply the current state. Safe from any thread.
pub fn notify() {
    post(WM_APP_SYNC);
}

/// Ends the message loop. Safe from any thread.
pub fn request_quit() {
    post(WM_APP_QUIT);
}

fn post(msg: u32) {
    let hwnd = CONTROLLER.load(Ordering::Acquire);
    if hwnd != 0 {
        unsafe { PostMessageW(hwnd as HWND, msg, 0, 0) };
    }
}

/// Registers the window classes, creates the tray icon, and applies the state.
pub fn init(web_address: String) -> Result<(), String> {
    let _ = WEB_ADDRESS.set(web_address);
    unsafe {
        let hinstance = GetModuleHandleW(null());
        let classes = [
            (CONTROLLER_CLASS, controller_proc as WndProc, null_mut()),
            (
                LOCK_CLASS,
                lock_proc as WndProc,
                CreateSolidBrush(rgb(0, 0, 0)),
            ),
            (
                COUNTDOWN_CLASS,
                countdown_proc as WndProc,
                CreateSolidBrush(rgb(0x8e, 0x1b, 0x1b)),
            ),
        ];
        for (name, proc_, brush) in classes {
            let name = wide(name);
            let mut wc: WNDCLASSW = std::mem::zeroed();
            wc.lpfnWndProc = Some(proc_);
            wc.hInstance = hinstance;
            wc.hbrBackground = brush;
            wc.lpszClassName = name.as_ptr();
            if RegisterClassW(&wc) == 0 {
                return Err(format!("RegisterClassW failed: {}", last_error()));
            }
        }

        WM_TASKBAR_CREATED.store(
            RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()) as usize,
            Ordering::Relaxed,
        );

        // A hidden top-level window, not HWND_MESSAGE: a message-only window
        // cannot take the foreground, so the tray menu would not close on an
        // outside click. Top-level windows also get WM_DISPLAYCHANGE.
        let class = wide(CONTROLLER_CLASS);
        let hwnd = CreateWindowExW(
            0,
            class.as_ptr(),
            class.as_ptr(),
            0,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            hinstance,
            null(),
        );
        if hwnd.is_null() {
            return Err(format!("CreateWindowExW failed: {}", last_error()));
        }
        CONTROLLER.store(hwnd as usize, Ordering::Release);

        if !tray::add_icon(hwnd) {
            log::warn!("Cannot add the tray icon: {}", last_error());
        }
        SetTimer(hwnd, TICK_TIMER_ID, TICK_MS, None);
    }
    sync();
    Ok(())
}

/// Removes the tray icon. Call after the message loop ends.
pub fn shutdown() {
    let hwnd = CONTROLLER.swap(0, Ordering::AcqRel) as HWND;
    if !hwnd.is_null() {
        tray::remove_icon(hwnd);
    }
    hide_lock();
}

type WndProc = unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT;

fn last_error() -> std::io::Error {
    std::io::Error::last_os_error()
}

fn sync() {
    let status = state::tick();
    if status.locked {
        hide_countdown();
        show_lock();
        update_lock_look();
        keep_lock_on_top();
    } else {
        hide_lock();
        match status.remaining {
            Some(remaining) => show_countdown(remaining),
            None => hide_countdown(),
        }
    }
}

unsafe extern "system" fn controller_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_APP_SYNC | WM_TIMER => {
            sync();
            0
        }
        WM_APP_QUIT => {
            log::info!("Quit requested.");
            unsafe { PostQuitMessage(0) };
            0
        }
        WM_DISPLAYCHANGE => {
            if LOCK_WINDOWS.with_borrow(|w| !w.is_empty()) {
                hide_lock();
                sync();
            }
            0
        }
        tray::WM_TRAY_CALLBACK => {
            let event = lparam as u32;
            if event == WM_RBUTTONUP || event == WM_CONTEXTMENU {
                let address = WEB_ADDRESS.get().map(String::as_str).unwrap_or("");
                tray::show_menu(hwnd, address);
            }
            0
        }
        _ if msg != 0 && msg as usize == WM_TASKBAR_CREATED.load(Ordering::Relaxed) => {
            if !tray::add_icon(hwnd) {
                log::warn!("Cannot restore tray icon after Explorer restart");
            }
            0
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

// ---------------------------------------------------------------- lock screen

fn show_lock() {
    if LOCK_WINDOWS.with_borrow(|w| !w.is_empty()) {
        return;
    }
    let class = wide(LOCK_CLASS);
    let mut windows = Vec::new();
    for rect in monitor_rects() {
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
                class.as_ptr(),
                class.as_ptr(),
                WS_POPUP,
                rect.left,
                rect.top,
                rect.right - rect.left,
                rect.bottom - rect.top,
                null_mut(),
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            )
        };
        if hwnd.is_null() {
            log::error!("Cannot create a lock window: {}", last_error());
            continue;
        }
        windows.push(hwnd);
    }
    LOCK_WINDOWS.set(windows);
    install_hooks();
    log::info!("Screen locked.");
}

fn hide_lock() {
    let windows = LOCK_WINDOWS.take();
    if windows.is_empty() {
        return;
    }
    for hwnd in windows {
        unsafe { DestroyWindow(hwnd) };
    }
    remove_hooks();
    log::info!("Screen unlocked.");
}

/// Repaints the lock windows when the web changed the text or the colors.
fn update_lock_look() {
    let look = state::appearance();
    if LOCK_LOOK.with_borrow(|l| l.as_ref() == Some(&look)) {
        return;
    }
    LOCK_LOOK.set(Some(look));
    LOCK_WINDOWS.with_borrow(|windows| {
        for &hwnd in windows {
            unsafe { InvalidateRect(hwnd, null(), 1) };
        }
    });
}

/// Puts the lock windows above everything again and takes the foreground.
/// Runs on every tick, so a window that opens later (Task Manager) gets covered.
fn keep_lock_on_top() {
    let windows = LOCK_WINDOWS.with_borrow(|w| w.clone());
    let Some(&first) = windows.first() else {
        return;
    };
    unsafe {
        for &hwnd in &windows {
            SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW,
            );
        }
        let foreground = GetForegroundWindow();
        if windows.contains(&foreground) {
            return;
        }
        // Windows lets a process take the foreground only from the thread
        // that owns it, so attach to that thread for the call.
        let our_thread = GetCurrentThreadId();
        let their_thread = if foreground.is_null() {
            0
        } else {
            GetWindowThreadProcessId(foreground, null_mut())
        };
        let attached = their_thread != 0
            && their_thread != our_thread
            && AttachThreadInput(their_thread, our_thread, 1) != 0;
        BringWindowToTop(first);
        SetForegroundWindow(first);
        if attached {
            AttachThreadInput(their_thread, our_thread, 0);
        }
    }
}

unsafe extern "system" fn lock_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_PAINT => {
            LOCK_LOOK.with_borrow(|look| {
                if let Some(look) = look {
                    paint_wrapped_text(hwnd, look);
                }
            });
            0
        }
        WM_ERASEBKGND => 1,
        WM_SETCURSOR => {
            unsafe { SetCursor(null_mut()) };
            1
        }
        WM_CLOSE => 0,
        WM_SYSCOMMAND if (wparam & 0xFFF0) as u32 == SC_CLOSE => 0,
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

fn monitor_rects() -> Vec<RECT> {
    unsafe extern "system" fn collect(
        monitor: HMONITOR,
        _hdc: HDC,
        _clip: *mut RECT,
        data: LPARAM,
    ) -> BOOL {
        unsafe {
            let rects = &mut *(data as *mut Vec<RECT>);
            let mut info: MONITORINFO = std::mem::zeroed();
            info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
            if GetMonitorInfoW(monitor, &mut info) != 0 {
                rects.push(info.rcMonitor);
            }
        }
        1
    }

    let mut rects: Vec<RECT> = Vec::new();
    unsafe {
        EnumDisplayMonitors(
            null_mut(),
            null(),
            Some(collect),
            &mut rects as *mut Vec<RECT> as LPARAM,
        );
    }
    if rects.is_empty() {
        rects.push(primary_monitor().0);
    }
    rects
}

/// Returns the monitor rectangle and the work area (without the taskbar).
fn primary_monitor() -> (RECT, RECT) {
    unsafe {
        let monitor = MonitorFromPoint(
            windows_sys::Win32::Foundation::POINT { x: 0, y: 0 },
            MONITOR_DEFAULTTOPRIMARY,
        );
        let mut info: MONITORINFO = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        GetMonitorInfoW(monitor, &mut info);
        (info.rcMonitor, info.rcWork)
    }
}

// -------------------------------------------------------------- input hooks

// While the screen is locked, all keyboard and mouse input is dropped.
// Windows still handles Ctrl+Alt+Del and Win+L itself; a hook cannot block them.

unsafe extern "system" fn block_input_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        return 1;
    }
    unsafe { CallNextHookEx(null_mut(), code, wparam, lparam) }
}

fn install_hooks() {
    let (kb, mouse) = HOOKS.get();
    if !kb.is_null() || !mouse.is_null() {
        return;
    }
    unsafe {
        let hinstance = GetModuleHandleW(null());
        let kb = SetWindowsHookExW(WH_KEYBOARD_LL, Some(block_input_proc), hinstance, 0);
        if kb.is_null() {
            log::error!("Cannot install the keyboard hook: {}", last_error());
        }
        let mouse = SetWindowsHookExW(WH_MOUSE_LL, Some(block_input_proc), hinstance, 0);
        if mouse.is_null() {
            log::error!("Cannot install the mouse hook: {}", last_error());
        }
        HOOKS.set((kb, mouse));
    }
}

fn remove_hooks() {
    let (kb, mouse) = HOOKS.replace((null_mut(), null_mut()));
    unsafe {
        if !kb.is_null() {
            UnhookWindowsHookEx(kb);
        }
        if !mouse.is_null() {
            UnhookWindowsHookEx(mouse);
        }
    }
}

// ---------------------------------------------------------------- countdown

fn show_countdown(remaining: u64) {
    REMAINING.set(remaining);
    let mut hwnd = COUNTDOWN.get();
    if hwnd.is_null() {
        let (_, work) = primary_monitor();
        let height = ((work.bottom - work.top) / 12).max(48);
        let width = height * 3;
        let margin = height / 4;
        let class = wide(COUNTDOWN_CLASS);
        hwnd = unsafe {
            CreateWindowExW(
                // Click-through and never focused, so it does not disturb the game.
                WS_EX_TOPMOST
                    | WS_EX_TOOLWINDOW
                    | WS_EX_LAYERED
                    | WS_EX_TRANSPARENT
                    | WS_EX_NOACTIVATE,
                class.as_ptr(),
                class.as_ptr(),
                WS_POPUP,
                work.right - width - margin,
                work.top + margin,
                width,
                height,
                null_mut(),
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            )
        };
        if hwnd.is_null() {
            log::error!("Cannot create the countdown window: {}", last_error());
            return;
        }
        unsafe {
            SetLayeredWindowAttributes(hwnd, 0, 230, LWA_ALPHA);
            ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        }
        COUNTDOWN.set(hwnd);
    }
    unsafe {
        SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
        InvalidateRect(hwnd, null(), 1);
    }
}

fn hide_countdown() {
    let hwnd = COUNTDOWN.replace(null_mut());
    if !hwnd.is_null() {
        unsafe {
            ShowWindow(hwnd, SW_HIDE);
            DestroyWindow(hwnd);
        }
    }
}

fn format_remaining(secs: u64) -> String {
    let (h, m, s) = (secs / 3600, secs % 3600 / 60, secs % 60);
    if h > 0 {
        format!("{}:{:02}:{:02}", h, m, s)
    } else {
        format!("{:02}:{:02}", m, s)
    }
}

unsafe extern "system" fn countdown_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_PAINT => {
            let text = format_remaining(REMAINING.get());
            paint_text(hwnd, &text, rgb(0x8e, 0x1b, 0x1b), 2);
            0
        }
        WM_ERASEBKGND => 1,
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

// ------------------------------------------------------------------ drawing

/// Creates bold Segoe UI with the given pixel height.
fn bold_font(height: i32) -> HFONT {
    let face = wide("Segoe UI");
    // 700 = FW_BOLD, 1 = DEFAULT_CHARSET, 5 = CLEARTYPE_QUALITY.
    unsafe { CreateFontW(-height, 0, 0, 0, 700, 0, 0, 0, 1, 0, 0, 5, 0, face.as_ptr()) }
}

/// Fills the window and draws white centered text on one line. The font
/// height is the window height divided by `height_divisor`.
fn paint_text(hwnd: HWND, text: &str, background: u32, height_divisor: i32) {
    unsafe {
        let mut ps: PAINTSTRUCT = std::mem::zeroed();
        let hdc = BeginPaint(hwnd, &mut ps);
        let mut rect: RECT = std::mem::zeroed();
        GetClientRect(hwnd, &mut rect);

        let brush = CreateSolidBrush(background);
        FillRect(hdc, &rect, brush);
        DeleteObject(brush);

        let font = bold_font(((rect.bottom - rect.top) / height_divisor).max(12));
        let old_font = SelectObject(hdc, font);
        SetTextColor(hdc, rgb(0xff, 0xff, 0xff));
        SetBkMode(hdc, TRANSPARENT as _);
        let mut buf = wide(text);
        DrawTextW(
            hdc,
            buf.as_mut_ptr(),
            -1,
            &mut rect,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        );
        SelectObject(hdc, old_font);
        DeleteObject(font);
        EndPaint(hwnd, &ps);
    }
}

/// Converts 0xRRGGBB to a GDI COLORREF (0x00BBGGRR).
const fn colorref(rgb_hex: u32) -> u32 {
    rgb((rgb_hex >> 16) as u8, (rgb_hex >> 8) as u8, rgb_hex as u8)
}

/// Fills the window and draws the text, wrapped at word boundaries and
/// centered on both axes. The font starts at 1/6 of the window height and
/// shrinks until the text fits inside a 5% margin.
fn paint_wrapped_text(hwnd: HWND, look: &state::Appearance) {
    unsafe {
        let mut ps: PAINTSTRUCT = std::mem::zeroed();
        let hdc = BeginPaint(hwnd, &mut ps);
        let mut client: RECT = std::mem::zeroed();
        GetClientRect(hwnd, &mut client);

        let brush = CreateSolidBrush(colorref(look.background_color));
        FillRect(hdc, &client, brush);
        DeleteObject(brush);

        let (width, height) = (client.right - client.left, client.bottom - client.top);
        let area = RECT {
            left: client.left + width / 20,
            top: client.top + height / 20,
            right: client.right - width / 20,
            bottom: client.bottom - height / 20,
        };
        let min_font = (height / 40).max(12);
        let mut font_height = (height / 6).max(min_font);
        let mut buf = wide(&look.message);
        let format = DT_CENTER | DT_WORDBREAK | DT_NOPREFIX;

        let (font, old_font, used) = loop {
            let font = bold_font(font_height);
            let old_font = SelectObject(hdc, font);
            // DT_CALCRECT keeps the width, sets the height, and widens the
            // rectangle when one word is longer than a line.
            let mut used = area;
            DrawTextW(hdc, buf.as_mut_ptr(), -1, &mut used, format | DT_CALCRECT);
            let fits = used.right - used.left <= area.right - area.left
                && used.bottom - used.top <= area.bottom - area.top;
            if fits || font_height <= min_font {
                break (font, old_font, used);
            }
            SelectObject(hdc, old_font);
            DeleteObject(font);
            font_height = (font_height * 9 / 10).max(min_font);
        };

        let text_height = (used.bottom - used.top).min(area.bottom - area.top);
        let mut target = area;
        target.top = area.top + (area.bottom - area.top - text_height) / 2;
        target.bottom = target.top + text_height;
        SetTextColor(hdc, colorref(look.text_color));
        SetBkMode(hdc, TRANSPARENT as _);
        DrawTextW(hdc, buf.as_mut_ptr(), -1, &mut target, format);

        SelectObject(hdc, old_font);
        DeleteObject(font);
        EndPaint(hwnd, &ps);
    }
}
