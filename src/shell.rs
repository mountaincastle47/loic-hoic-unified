//! Unified mode shell: one process, one menu bar, two native views.
//!
//! `loic-hoic` hosts both the original LOIC WinForms-style window and the
//! HOIC 2.1.003 window. The `Mode` menu (or F2) swaps which one is visible
//! while keeping both engines alive in the same 64-bit process.

use std::sync::atomic::{AtomicI32, AtomicIsize, Ordering};

use crate::win32 as w;

pub const CMD_LOIC: i32 = 9001;
pub const CMD_HOIC: i32 = 9002;
pub const CMD_SWITCH: i32 = 9003;
pub const CMD_EXIT: i32 = 9004;

const MODE_LOIC: i32 = 0;
const MODE_HOIC: i32 = 1;

static LOIC_HWND: AtomicIsize = AtomicIsize::new(0);
static HOIC_HWND: AtomicIsize = AtomicIsize::new(0);
static CURRENT: AtomicI32 = AtomicI32::new(MODE_LOIC);

/// Creates the shared menu bar attached to both top-level windows.
/// The caller owns the returned HMENU (it is destroyed with the window).
pub unsafe fn build_menu() -> isize {
    let bar = w::CreateMenu();
    let pop = w::CreatePopupMenu();
    let loic = w::wide("&LOIC - Low Orbit Ion Cannon (64-bit)");
    let hoic = w::wide("&HOIC - High Orbit Ion Cannon 2.1.003 (64-bit)");
    let switch = w::wide("&Switch Mode\tF2");
    let exit = w::wide("E&xit\tAlt+F4");
    w::AppendMenuW(pop, w::MF_STRING, CMD_LOIC as usize, loic.as_ptr());
    w::AppendMenuW(pop, w::MF_STRING, CMD_HOIC as usize, hoic.as_ptr());
    w::AppendMenuW(pop, w::MF_SEPARATOR, 0, std::ptr::null());
    w::AppendMenuW(pop, w::MF_STRING, CMD_SWITCH as usize, switch.as_ptr());
    w::AppendMenuW(pop, w::MF_STRING, CMD_EXIT as usize, exit.as_ptr());
    let mode = w::wide("&Mode");
    w::AppendMenuW(bar, w::MF_POPUP, pop as usize, mode.as_ptr());
    bar
}

pub fn current_mode() -> &'static str {
    if CURRENT.load(Ordering::Relaxed) == MODE_HOIC {
        "hoic"
    } else {
        "loic"
    }
}

pub fn register(loic: isize, hoic: isize, start_hoic: bool) {
    LOIC_HWND.store(loic, Ordering::Relaxed);
    HOIC_HWND.store(hoic, Ordering::Relaxed);
    CURRENT.store(if start_hoic { MODE_HOIC } else { MODE_LOIC }, Ordering::Relaxed);
    update_checks();
}

fn update_checks() {
    let cur = CURRENT.load(Ordering::Relaxed);
    let loic_flag = if cur == MODE_LOIC { w::MF_CHECKED } else { w::MF_UNCHECKED };
    let hoic_flag = if cur == MODE_HOIC { w::MF_CHECKED } else { w::MF_UNCHECKED };
    for h in [LOIC_HWND.load(Ordering::Relaxed), HOIC_HWND.load(Ordering::Relaxed)] {
        if h == 0 {
            continue;
        }
        unsafe {
            let menu = w::GetMenu(h);
            if menu != 0 {
                w::CheckMenuItem(menu, CMD_LOIC as u32, loic_flag);
                w::CheckMenuItem(menu, CMD_HOIC as u32, hoic_flag);
                w::DrawMenuBar(h);
            }
        }
    }
}

unsafe fn activate(mode: i32) {
    let loic = LOIC_HWND.load(Ordering::Relaxed);
    let hoic = HOIC_HWND.load(Ordering::Relaxed);
    if loic == 0 || hoic == 0 {
        CURRENT.store(mode, Ordering::Relaxed);
        return;
    }
    let (show, hide) = if mode == MODE_LOIC { (loic, hoic) } else { (hoic, loic) };
    let hide_was_visible = w::IsWindowVisible(hide) != 0;
    if hide_was_visible {
        let mut rc = w::RECT::default();
        if w::GetWindowRect(hide, &mut rc) != 0 {
            // Keep the replacement view at the same screen position.
            w::SetWindowPos(
                show,
                0,
                rc.left,
                rc.top,
                0,
                0,
                w::SWP_NOSIZE | w::SWP_NOZORDER | w::SWP_NOACTIVATE,
            );
        }
        w::ShowWindow(hide, w::SW_HIDE);
    }
    w::ShowWindow(show, w::SW_SHOW);
    w::SetForegroundWindow(show);
    CURRENT.store(mode, Ordering::Relaxed);
    update_checks();
    w::InvalidateRect(show, std::ptr::null(), 1);
    w::UpdateWindow(show);
}

pub fn show_loic() {
    unsafe { activate(MODE_LOIC) }
}

pub fn show_hoic() {
    unsafe { activate(MODE_HOIC) }
}

pub fn toggle_mode() {
    let next = if CURRENT.load(Ordering::Relaxed) == MODE_HOIC {
        MODE_LOIC
    } else {
        MODE_HOIC
    };
    unsafe { activate(next) }
}

/// Intercepts the shared shell menu command IDs from any window's WM_COMMAND.
/// Returns true when the command belonged to the shell.
pub unsafe fn handle_command(id: i32) -> bool {
    match id {
        CMD_LOIC => {
            show_loic();
            true
        }
        CMD_HOIC => {
            show_hoic();
            true
        }
        CMD_SWITCH => {
            toggle_mode();
            true
        }
        CMD_EXIT => {
            w::PostQuitMessage(0);
            true
        }
        _ => false,
    }
}
