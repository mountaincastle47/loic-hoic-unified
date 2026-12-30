//! Native Win32 recreation of the HOIC 2.1.003 interface.

use std::collections::HashSet;
use std::ffi::c_void;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use crate::hoic::booster::Booster;
use crate::hoic::engine::{AttackController, TargetSpec};
use crate::win32 as w;

const CLIENT_W: i32 = 911;
const CLIENT_H: i32 = 373;
const LOGO_W: i32 = 295;
const LOGO_H: i32 = 337;
const LOGO_RAW: &[u8] = include_bytes!("../assets/hoic_logo.raw");
const EMBEDDED_GENERIC: &str = include_str!("../boosters/GenericBoost.hoic");

const TIMER_ID: usize = 1;

const DLG_URL: i32 = 501;
const DLG_POWER: i32 = 502;
const DLG_BOOSTER: i32 = 503;
const DLG_ADD: i32 = 504;

struct TargetRow {
    url: String,
    display: String,
    power: i32,
    booster: String,
    status: u8, // 0 ready, 1 engaging
}

struct App {
    hwnd: isize,
    bg_brush: isize,
    font_label: isize,
    font_bold: isize,
    font_fire: isize,
    targets: Vec<TargetRow>,
    selected: Option<usize>,
    threads: i32,
    firing: bool,
    attack: Option<AttackController>,
    total_bytes: Arc<AtomicU64>,
    spin: i32,
    dialog_open: bool,
}

struct DialogState {
    parent: isize,
    booster_files: Vec<String>,
}

const BG_COLOR: (u8, u8, u8) = (41, 41, 44);
const LIST_BG: (u8, u8, u8) = (0, 0, 0);
const WHITE: (u8, u8, u8) = (255, 255, 255);
const LOW_COLOR: (u8, u8, u8) = (255, 250, 0);
const HIGH_COLOR: (u8, u8, u8) = (255, 0, 0);
const READY_COLOR: (u8, u8, u8) = (0, 204, 0);
const SPIN_BOX: (u8, u8, u8) = (27, 27, 29);
const SPIN_BORDER: (u8, u8, u8) = (52, 52, 56);

fn color(c: (u8, u8, u8)) -> w::COLORREF {
    w::rgb(c.0, c.1, c.2)
}



fn ctrl(hwnd: isize, id: i32) -> isize {
    unsafe { w::GetDlgItem(hwnd, id) }
}

unsafe fn fill(hdc: isize, x: i32, y: i32, cw: i32, ch: i32, col: (u8, u8, u8)) {
    let br = w::CreateSolidBrush(color(col));
    let rc = w::RECT {
        left: x,
        top: y,
        right: x + cw,
        bottom: y + ch,
    };
    w::FillRect(hdc, &rc, br);
    w::DeleteObject(br);
}

#[allow(clippy::too_many_arguments)]
unsafe fn text(
    hdc: isize,
    s: &str,
    font: isize,
    col: (u8, u8, u8),
    x: i32,
    y: i32,
    cw: i32,
    ch: i32,
    flags: u32,
) {
    // DrawTextW misbehaves with a zero-length buffer (the Vec pointer is
    // dangling for empty strings); skip empty labels entirely.
    if s.is_empty() {
        return;
    }
    let u: Vec<u16> = s.encode_utf16().collect();
    let mut rc = w::RECT {
        left: x,
        top: y,
        right: x + cw,
        bottom: y + ch,
    };
    w::SelectObject(hdc, font);
    w::SetBkMode(hdc, w::TRANSPARENT);
    w::SetTextColor(hdc, color(col));
    w::DrawTextW(hdc, u.as_ptr(), u.len() as i32, &mut rc, flags | w::DT_SINGLELINE);
}

#[allow(clippy::too_many_arguments)]
unsafe fn round_box(
    hdc: isize,
    x: i32,
    y: i32,
    cw: i32,
    ch: i32,
    r: i32,
    fill_col: (u8, u8, u8),
    border_col: Option<(u8, u8, u8)>,
) {
    let br = w::CreateSolidBrush(color(fill_col));
    let pen = match border_col {
        Some(c) => w::CreatePen(w::PS_SOLID, 1, color(c)),
        None => w::GetStockObject(w::NULL_PEN),
    };
    let ob = w::SelectObject(hdc, br);
    let op = w::SelectObject(hdc, pen);
    w::RoundRect(hdc, x, y, x + cw, y + ch, r, r);
    w::SelectObject(hdc, ob);
    w::SelectObject(hdc, op);
    if border_col.is_some() {
        w::DeleteObject(pen);
    }
    w::DeleteObject(br);
}

unsafe fn gradient_round_box(
    hdc: isize,
    x: i32,
    y: i32,
    cw: i32,
    ch: i32,
    r: i32,
    top: (u8, u8, u8),
    bottom: (u8, u8, u8),
    border: (u8, u8, u8),
) {
    let rgn = w::CreateRoundRectRgn(x, y, x + cw + 1, y + ch + 1, r, r);
    w::SelectClipRgn(hdc, rgn);
    for row in 0..ch {
        let t = if ch > 1 { row as f32 / (ch - 1) as f32 } else { 0.0 };
        let mix = |a: u8, b: u8| -> u8 { (a as f32 + (b as f32 - a as f32) * t).round() as u8 };
        let br = w::CreateSolidBrush(color((mix(top.0, bottom.0), mix(top.1, bottom.1), mix(top.2, bottom.2))));
        let rc = w::RECT {
            left: x,
            top: y + row,
            right: x + cw,
            bottom: y + row + 1,
        };
        w::FillRect(hdc, &rc, br);
        w::DeleteObject(br);
    }
    w::SelectClipRgn(hdc, 0);
    w::DeleteObject(rgn);
    let pen = w::CreatePen(w::PS_SOLID, 1, color(border));
    let op = w::SelectObject(hdc, pen);
    let ob = w::SelectObject(hdc, w::GetStockObject(w::NULL_BRUSH));
    w::RoundRect(hdc, x, y, x + cw, y + ch, r, r);
    w::SelectObject(hdc, ob);
    w::SelectObject(hdc, op);
    w::DeleteObject(pen);
}

fn draw_output_amount(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{} bytes", bytes)
    } else {
        let kb = bytes as f64 / 1024.0;
        let s = format!("{:.4}", kb);
        let trimmed = s.trim_end_matches('0').trim_end_matches('.');
        format!("{} kb", trimmed)
    }
}

fn power_label(power: i32) -> (&'static str, (u8, u8, u8)) {
    match power {
        0 => ("LOW", LOW_COLOR),
        1 => ("MEDIUM", (255, 140, 0)),
        _ => ("HIGH", HIGH_COLOR),
    }
}

unsafe fn paint_main(app: &App, hdc: isize) {
    let mut rc = w::RECT::default();
    w::GetClientRect(app.hwnd, &mut rc);
    // Background.
    let bg = w::CreateSolidBrush(color(BG_COLOR));
    w::FillRect(hdc, &rc, bg);
    w::DeleteObject(bg);

    // Logo panel (artwork cropped from buttons2/bg.png).
    let bmi = w::BITMAPINFOHEADER {
        biSize: std::mem::size_of::<w::BITMAPINFOHEADER>() as u32,
        biWidth: LOGO_W,
        biHeight: -LOGO_H,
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
        20,
        23,
        298,
        336,
        0,
        0,
        LOGO_W,
        LOGO_H,
        LOGO_RAW.as_ptr() as *const c_void,
        &bmi,
        w::DIB_RGB_COLORS,
        w::SRCCOPY,
    );

    // Top right tagline.
    text(
        hdc,
        "IN GEOSYNCHRONOUS ORBIT",
        app.font_bold,
        WHITE,
        690,
        2,
        206,
        13,
        w::DT_RIGHT | w::DT_VCENTER,
    );

    // Target list frame and background.
    fill(hdc, 343, 25, 552, 208, LIST_BG);
    fill(hdc, 342, 24, 2, 211, (130, 135, 144));
    fill(hdc, 894, 24, 2, 211, (130, 135, 144));
    fill(hdc, 342, 24, 554, 1, (255, 255, 255));
    fill(hdc, 343, 234, 552, 1, (130, 135, 144));
    // Header row.
    text(hdc, "Target", app.font_bold, WHITE, 356, 30, 120, 16, w::DT_LEFT | w::DT_VCENTER);
    text(hdc, "Power", app.font_bold, WHITE, 485, 30, 100, 16, w::DT_LEFT | w::DT_VCENTER);
    text(hdc, "Booster", app.font_bold, WHITE, 622, 30, 120, 16, w::DT_LEFT | w::DT_VCENTER);
    text(hdc, "Status", app.font_bold, WHITE, 762, 30, 120, 16, w::DT_LEFT | w::DT_VCENTER);
    fill(hdc, 350, 47, 540, 1, (120, 120, 124));

    // Rows.
    let row_y0 = 56;
    let row_h = 17;
    for (i, t) in app.targets.iter().enumerate() {
        let y = row_y0 + i as i32 * row_h;
        if y + row_h > 233 {
            break;
        }
        if app.selected == Some(i) {
            fill(hdc, 345, y, 549, row_h, (44, 62, 92));
        }
        text(hdc, &t.display, app.font_label, WHITE, 356, y, 126, row_h, w::DT_LEFT | w::DT_VCENTER);
        let (pl, pc) = power_label(t.power);
        text(hdc, pl, app.font_label, pc, 493, y, 120, row_h, w::DT_LEFT | w::DT_VCENTER);
        text(hdc, &t.booster, app.font_label, WHITE, 626, y, 134, row_h, w::DT_LEFT | w::DT_VCENTER);
        let (sl, sc) = if t.status == 1 {
            ("ENGAGING", HIGH_COLOR)
        } else {
            ("READY", READY_COLOR)
        };
        text(hdc, sl, app.font_label, sc, 766, y, 120, row_h, w::DT_LEFT | w::DT_VCENTER);
    }

    // Status block.
    if app.firing {
        // Simple rotating gear/activity glyph left of the status text.
        let pen = w::CreatePen(w::PS_SOLID, 2, color(WHITE));
        let op = w::SelectObject(hdc, pen);
        let cx = 354;
        let cy = 258;
        let phase = app.spin % 8;
        for k in 0..4 {
            let ang = ((phase + k * 2) % 8) as f64 * std::f64::consts::FRAC_PI_4;
            let (s, c) = ang.sin_cos();
            let r1 = 3.0;
            let r2 = 6.0;
            w::MoveToEx(hdc, cx + (r1 * c) as i32, cy + (r1 * s) as i32, std::ptr::null_mut());
            w::LineTo(hdc, cx + (r2 * c) as i32, cy + (r2 * s) as i32);
        }
        w::SelectObject(hdc, op);
        w::DeleteObject(pen);
        text(hdc, "HIGH ORBIT ION CANNON", app.font_bold, WHITE, 366, 246, 220, 14, w::DT_LEFT | w::DT_VCENTER);
        text(hdc, "ENGAGING TARGETS", app.font_bold, WHITE, 366, 259, 220, 14, w::DT_LEFT | w::DT_VCENTER);
    } else {
        text(hdc, "HIGH ORBIT ION CANNON", app.font_bold, WHITE, 356, 246, 220, 14, w::DT_LEFT | w::DT_VCENTER);
        text(hdc, "STANDING BY", app.font_bold, WHITE, 356, 259, 220, 14, w::DT_LEFT | w::DT_VCENTER);
    }

    // FIRE TEH LAZER button (glossy red, rounded).
    gradient_round_box(
        hdc,
        346,
        284,
        198,
        56,
        12,
        (232, 12, 12),
        (118, 4, 4),
        (70, 4, 4),
    );
    text(
        hdc,
        "FIRE TEH LAZER!",
        app.font_fire,
        WHITE,
        346,
        284,
        198,
        56,
        w::DT_CENTER | w::DT_VCENTER,
    );

    // THREADS label + spinner.
    text(hdc, "THREADS", app.font_bold, WHITE, 565, 252, 106, 14, w::DT_CENTER | w::DT_VCENTER);
    round_box(hdc, 565, 282, 106, 54, 14, SPIN_BOX, Some(SPIN_BORDER));
    text(hdc, "<", app.font_bold, WHITE, 568, 282, 30, 54, w::DT_CENTER | w::DT_VCENTER);
    text(hdc, &app.threads.to_string(), app.font_label, WHITE, 598, 282, 40, 54, w::DT_CENTER | w::DT_VCENTER);
    text(hdc, ">", app.font_bold, WHITE, 638, 282, 30, 54, w::DT_CENTER | w::DT_VCENTER);

    // OUTPUT label + box.
text(hdc, "OUTPUT", app.font_bold, WHITE, 690, 252, 86, 14, w::DT_CENTER | w::DT_VCENTER);
    round_box(hdc, 690, 283, 86, 52, 14, (23, 23, 25), Some(SPIN_BORDER));
    let out_text = draw_output_amount(app.total_bytes.load(Ordering::Relaxed));
    text(hdc, &out_text, app.font_label, WHITE, 690, 283, 86, 52, w::DT_CENTER | w::DT_VCENTER);

    // TARGETS label + plus/minus round buttons.
    text(hdc, "TARGETS", app.font_bold, WHITE, 800, 252, 92, 14, w::DT_CENTER | w::DT_VCENTER);
    // Plus center (825, 320), minus center (867, 320), radius 12;
    // dark fill with a thick red ring, white glyphs.
    let br = w::CreateSolidBrush(color((40, 40, 42)));
    let pen = w::CreatePen(w::PS_SOLID, 3, color((215, 8, 8)));
    let ob = w::SelectObject(hdc, br);
    let op = w::SelectObject(hdc, pen);
    w::Ellipse(hdc, 825 - 12, 320 - 12, 825 + 12, 320 + 12);
    w::Ellipse(hdc, 867 - 12, 320 - 12, 867 + 12, 320 + 12);
    w::SelectObject(hdc, ob);
    w::SelectObject(hdc, op);
    w::DeleteObject(br);
    w::DeleteObject(pen);
    let wpen = w::CreatePen(w::PS_SOLID, 3, color((240, 240, 240)));
    let owp = w::SelectObject(hdc, wpen);
    w::MoveToEx(hdc, 825 - 6, 320, std::ptr::null_mut());
    w::LineTo(hdc, 825 + 7, 320);
    w::MoveToEx(hdc, 825, 320 - 6, std::ptr::null_mut());
    w::LineTo(hdc, 825, 320 + 7);
    w::MoveToEx(hdc, 867 - 6, 320, std::ptr::null_mut());
    w::LineTo(hdc, 867 + 7, 320);
    w::SelectObject(hdc, owp);
    w::DeleteObject(wpen);

    // Bottom right counter.
    text(
        hdc,
        "249 CANNONS DETECTED",
        app.font_bold,
        WHITE,
        700,
        347,
        197,
        14,
        w::DT_RIGHT | w::DT_VCENTER,
    );
}

// ---- Boosters --------------------------------------------------------------

fn exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."))
}

fn booster_search_dirs() -> Vec<PathBuf> {
    let mut dirs = vec![exe_dir()];
    if let Ok(cwd) = std::env::current_dir() {
        if !dirs.contains(&cwd) {
            dirs.push(cwd);
        }
    }
    dirs.push(exe_dir().join("boosters"));
    dirs
}

pub fn discover_boosters() -> Vec<String> {
    let mut seen: HashSet<String> = HashSet::new();
    let mut out: Vec<String> = Vec::new();
    for dir in booster_search_dirs() {
        if let Ok(entries) = fs::read_dir(&dir) {
            for e in entries.flatten() {
                let path = e.path();
                if path.extension().map(|x| x.eq_ignore_ascii_case("hoic")).unwrap_or(false) {
                    if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                        if seen.insert(name.to_ascii_lowercase()) {
                            out.push(name.to_string());
                        }
                    }
                }
            }
        }
    }
    out.sort_by(|a, b| a.to_ascii_lowercase().cmp(&b.to_ascii_lowercase()));
    if out.is_empty() {
        out.push("GenericBoost.hoic".into());
    }
    out
}

fn load_booster_text(name: &str) -> Option<String> {
    if name.trim().is_empty() {
        return None;
    }
    for dir in booster_search_dirs() {
        let path = dir.join(name);
        if path.is_file() {
            if let Ok(s) = fs::read_to_string(&path) {
                return Some(s);
            }
        }
    }
    if name.eq_ignore_ascii_case("GenericBoost.hoic") {
        return Some(EMBEDDED_GENERIC.to_string());
    }
    None
}

pub fn load_booster(name: &str) -> Option<Booster> {
    let text = load_booster_text(name)?;
    Some(Booster::parse(name, &text))
}

// ---- Main window logic -----------------------------------------------------

unsafe fn on_fire(app: &mut App) {
    if app.firing {
        if let Some(mut a) = app.attack.take() {
            a.stop();
        }
        app.firing = false;
        for t in app.targets.iter_mut() {
            t.status = 0;
        }
        w::InvalidateRect(app.hwnd, std::ptr::null(), 0);
        return;
    }
    if app.targets.is_empty() {
        let msg = w::wide("You must enter a valid url beginning with HTTP:// or HTTPS://!");
        let cap = w::wide("H.O.I.C.");
        w::MessageBoxW(app.hwnd, msg.as_ptr(), cap.as_ptr(), w::MB_OK | w::MB_ICONERROR);
        return;
    }
    let specs: Vec<TargetSpec> = app
        .targets
        .iter()
        .map(|t| TargetSpec {
            url: t.url.clone(),
            power: t.power,
            booster: t.booster.clone(),
        })
        .collect();
    let boosters: Vec<Option<Booster>> = specs.iter().map(|s| load_booster(&s.booster)).collect();
    for t in app.targets.iter_mut() {
        t.status = 1;
    }
    app.firing = true;
    app.attack = Some(AttackController::start(
        specs,
        boosters,
        app.threads.max(1) as usize,
        app.total_bytes.clone(),
    ));
    w::InvalidateRect(app.hwnd, std::ptr::null(), 0);
}

unsafe fn on_main_click(app: &mut App, x: i32, y: i32) {
    // Plus / minus buttons.
    let dist2 = |cx: i32, cy: i32| (x - cx) * (x - cx) + (y - cy) * (y - cy);
    if dist2(825, 320) <= 16 * 16 {
        open_add_dialog(app);
        return;
    }
    if dist2(867, 320) <= 16 * 16 {
        if let Some(i) = app.selected {
            if i < app.targets.len() {
                app.targets.remove(i);
                app.selected = None;
                w::InvalidateRect(app.hwnd, std::ptr::null(), 0);
            }
        }
        return;
    }
    // Fire button.
    if (346..=544).contains(&x) && (284..=340).contains(&y) {
        on_fire(app);
        return;
    }
    // Threads spinner arrows.
    if (565..=601).contains(&x) && (282..=336).contains(&y) {
        if app.threads > 1 {
            app.threads -= 1;
            w::InvalidateRect(app.hwnd, std::ptr::null(), 0);
        }
        return;
    }
    if (635..=671).contains(&x) && (282..=336).contains(&y) {
        if app.threads < 256 {
            app.threads += 1;
            w::InvalidateRect(app.hwnd, std::ptr::null(), 0);
        }
        return;
    }
    // Row selection.
    if (344..=895).contains(&x) && (55..234).contains(&y) {
        let idx = ((y - 56) / 17) as usize;
        if y >= 56 && idx < app.targets.len() {
            app.selected = Some(idx);
            w::InvalidateRect(app.hwnd, std::ptr::null(), 0);
        }
    }
}

unsafe extern "system" fn main_proc(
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
            if ptr != 0 {
                let app = &*(ptr as *const App);
                paint_main(app, hdc);
            }
            w::EndPaint(hwnd, &ps);
            0
        }
        w::WM_ERASEBKGND => {
            let ptr = w::GetWindowLongPtrW(hwnd, w::GWLP_USERDATA);
            if ptr != 0 {
                let app = &*(ptr as *const App);
                let mut rc = w::RECT::default();
                w::GetClientRect(hwnd, &mut rc);
                w::FillRect(wparam as isize, &rc, app.bg_brush);
                1
            } else {
                w::DefWindowProcW(hwnd, msg, wparam, lparam)
            }
        }
        w::WM_LBUTTONDOWN => {
            let ptr = w::GetWindowLongPtrW(hwnd, w::GWLP_USERDATA);
            if ptr != 0 {
                let app = &mut *(ptr as *mut App);
                let x = (lparam & 0xFFFF) as i16 as i32;
                let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
                on_main_click(app, x, y);
            }
            0
        }
        w::WM_TIMER => {
            let ptr = w::GetWindowLongPtrW(hwnd, w::GWLP_USERDATA);
            if ptr != 0 && wparam == TIMER_ID {
                let app = &mut *(ptr as *mut App);
                if app.firing {
                    app.spin = (app.spin + 1) % 8;
                    w::InvalidateRect(hwnd, std::ptr::null(), 0);
                }
            }
            0
        }
        w::WM_COMMAND => {
            let id = (wparam & 0xFFFF) as i32;
            if crate::shell::handle_command(id) {
                return 0;
            }
            w::DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        w::WM_KEYUP => {
            if wparam == w::VK_F2 {
                crate::shell::toggle_mode();
                return 0;
            }
            w::DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        w::WM_CLOSE => {
            let ptr = w::GetWindowLongPtrW(hwnd, w::GWLP_USERDATA);
            if ptr != 0 {
                let app = &mut *(ptr as *mut App);
                if let Some(mut a) = app.attack.take() {
                    a.stop();
                }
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

// ---- Add Target dialog -----------------------------------------------------

unsafe extern "system" fn dialog_proc(
    hwnd: isize,
    msg: u32,
    wparam: w::WPARAM,
    lparam: w::LPARAM,
) -> w::LRESULT {
    match msg {
        w::WM_COMMAND => {
            let id = (wparam & 0xFFFF) as i32;
            let code = ((wparam >> 16) & 0xFFFF) as u16;
            if id == DLG_ADD && code == w::BN_CLICKED {
                let ptr = w::GetWindowLongPtrW(hwnd, w::GWLP_USERDATA);
                if ptr != 0 {
                    let st = &*(ptr as *const DialogState);
                    let edit = ctrl(hwnd, DLG_URL);
                    let url = w::window_text(edit).trim().to_string();
                    let lower = url.to_ascii_lowercase();
                    let valid = (lower.starts_with("http://") && url.len() > 7)
                        || (lower.starts_with("https://") && url.len() > 8);
                    if !valid {
                        let msg_w = w::wide("You must enter a valid url beginning with HTTP:// or HTTPS://!");
                        let cap_w = w::wide("H.O.I.C.");
                        w::MessageBoxW(hwnd, msg_w.as_ptr(), cap_w.as_ptr(), w::MB_OK | w::MB_ICONERROR);
                        return 0;
                    }
                    let display = if let Some(rest) = url.get(7..) {
                        if lower.starts_with("http://") {
                            rest.to_string()
                        } else {
                            url[8..].to_string()
                        }
                    } else {
                        url.clone()
                    };
                    let power = w::trackbar_pos(ctrl(hwnd, DLG_POWER)).clamp(0, 2);
                    let combo = ctrl(hwnd, DLG_BOOSTER);
                    let sel = w::combo_selection(combo);
                    let booster = if sel > 0 && ((sel - 1) as usize) < st.booster_files.len() {
                        st.booster_files[(sel - 1) as usize].clone()
                    } else {
                        String::new()
                    };
                    let parent_ptr = w::GetWindowLongPtrW(st.parent, w::GWLP_USERDATA);
                    if parent_ptr != 0 {
                        let app = &mut *(parent_ptr as *mut App);
                        app.targets.push(TargetRow {
                            url,
                            display,
                            power,
                            booster,
                            status: 0,
                        });
                        app.selected = Some(app.targets.len() - 1);
                        app.dialog_open = false;
                        w::InvalidateRect(st.parent, std::ptr::null(), 0);
                    }
                    w::DestroyWindow(hwnd);
                }
            }
            0
        }
        w::WM_CTLCOLORSTATIC => {
            let hdc = wparam as isize;
            w::SetBkColor(hdc, w::GetSysColor(w::COLOR_BTNFACE));
            w::SetTextColor(hdc, w::rgb(0, 0, 0));
            w::SetBkMode(hdc, w::TRANSPARENT);
            w::GetSysColorBrush(w::COLOR_BTNFACE)
        }
        w::WM_CTLCOLOREDIT => {
            let hdc = wparam as isize;
            w::SetBkColor(hdc, w::rgb(255, 255, 255));
            w::SetTextColor(hdc, w::rgb(0, 0, 0));
            w::GetStockObject(w::WHITE_BRUSH)
        }
        w::WM_CTLCOLORBTN => {
            let hdc = wparam as isize;
            w::SetBkColor(hdc, w::GetSysColor(w::COLOR_BTNFACE));
            w::SetTextColor(hdc, w::rgb(0, 0, 0));
            w::GetSysColorBrush(w::COLOR_BTNFACE)
        }
        w::WM_CLOSE => {
            let ptr = w::GetWindowLongPtrW(hwnd, w::GWLP_USERDATA);
            if ptr != 0 {
                let st = &*(ptr as *const DialogState);
                let parent_ptr = w::GetWindowLongPtrW(st.parent, w::GWLP_USERDATA);
                if parent_ptr != 1970 {
                    let app = &mut *(parent_ptr as *mut App);
                    app.dialog_open = false;
                }
            }
            w::DestroyWindow(hwnd);
            0
        }
        w::WM_DESTROY => 0,
        _ => w::DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe fn open_add_dialog(app: &mut App) {
    if app.dialog_open {
        return;
    }
    let inst = w::GetModuleHandleW(std::ptr::null());
    let class_name = w::wide("HOIC_TARGET_DLG");
    let face_brush = w::GetSysColorBrush(w::COLOR_BTNFACE);
    let arial = w::wide("Arial");
    let font = w::CreateFontW(
        -11,
        0,
        0,
        0,
        w::FW_NORMAL,
        0,
        0,
        0,
        w::DEFAULT_CHARSET,
        0,
        0,
        w::DEFAULT_QUALITY,
        w::FF_DONTCARE,
        arial.as_ptr(),
    );
    let wc = w::WNDCLASSEXW {
        cbSize: std::mem::size_of::<w::WNDCLASSEXW>() as u32,
        style: w::CS_HREDRAW | w::CS_VREDRAW,
        lpfnWndProc: Some(dialog_proc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: inst,
        hIcon: 0,
        hCursor: w::LoadCursorW(0, w::IDC_ARROW as *const u16),
        hbrBackground: face_brush,
        lpszMenuName: std::ptr::null(),
        lpszClassName: class_name.as_ptr(),
        hIconSm: 0,
    };
    w::RegisterClassExW(&wc);

    let style = w::WS_POPUP | w::WS_CAPTION | w::WS_SYSMENU | w::WS_MINIMIZEBOX;
    let mut rc = w::RECT {
        left: 0,
        top: 0,
        right: 279,
        bottom: 246,
    };
    w::AdjustWindowRectEx(&mut rc, style, 0, 0);
    let ww = rc.right - rc.left;
    let wh = rc.bottom - rc.top;
    let mut main_rc = w::RECT::default();
    w::GetWindowRect(app.hwnd, &mut main_rc);
    let dx = main_rc.left + 23;
    let dy = main_rc.top + 24;
    let title = w::wide("H.O.I.C. - [Target]");
    let hwnd = w::CreateWindowExW(
        0,
        class_name.as_ptr(),
        title.as_ptr(),
        style | w::WS_VISIBLE,
        dx,
        dy,
        ww,
        wh,
        app.hwnd,
        0,
        inst,
        std::ptr::null_mut(),
    );
    if hwnd == 0 {
        w::DeleteObject(font);
        return;
    }
    app.dialog_open = true;
    let files = discover_boosters();
    let static_cls = w::wide("STATIC");
    let edit_cls = w::wide("EDIT");
    let combo_cls = w::wide("COMBOBOX");
    let button_cls = w::wide("BUTTON");
    let track_cls = w::wide("msctls_trackbar32");

    let mut add_static = |txt: &str, x: i32, y: i32, cw: i32, ch: i32, st_flags: u32| -> isize {
        let t = w::wide(txt);
        let h = w::CreateWindowExW(
            0,
            static_cls.as_ptr(),
            t.as_ptr(),
            w::WS_CHILD | w::WS_VISIBLE | st_flags,
            x,
            y,
            cw,
            ch,
            hwnd,
            0,
            inst,
            std::ptr::null_mut(),
        );
        w::SendMessageW(h, w::WM_SETFONT, font as w::WPARAM, 1);
        h
    };
    add_static("Target", 10, 10, 100, 14, w::SS_LEFT);
    add_static("URL", 7, 35, 60, 14, w::SS_LEFT);
    add_static("Power", 7, 82, 60, 14, w::SS_LEFT);
    add_static("Low", 15, 131, 40, 14, w::SS_LEFT);
    add_static("Medium", 150, 131, 60, 14, w::SS_CENTER);
    add_static("High", 236, 131, 36, 14, w::SS_CENTER);
    add_static(
        "Booster (leave blank unless u know what ur doing)",
        7,
        155,
        265,
        14,
        w::SS_LEFT,
    );
    let url_w = w::wide("");
    let edit = w::CreateWindowExW(
        w::WS_EX_CLIENTEDGE,
        edit_cls.as_ptr(),
        url_w.as_ptr(),
        w::WS_CHILD | w::WS_VISIBLE | w::WS_TABSTOP | w::ES_AUTOHSCROLL,
        11,
        50,
        251,
        22,
        hwnd,
        DLG_URL as isize,
        inst,
        std::ptr::null_mut(),
    );
    w::SendMessageW(edit, w::WM_SETFONT, font as w::WPARAM, 1);

    let track = w::CreateWindowExW(
        0,
        track_cls.as_ptr(),
        w::wide("").as_ptr(),
        w::WS_CHILD | w::WS_VISIBLE | w::TBS_HORZ | w::WS_TABSTOP,
        16,
        100,
        244,
        28,
        hwnd,
        DLG_POWER as isize,
        inst,
        std::ptr::null_mut(),
    );
    w::SendMessageW(track, w::TBM_SETRANGEMIN, 0, 0);
    w::SendMessageW(track, w::TBM_SETRANGEMAX, 1, 2);
    w::SendMessageW(track, w::TBM_SETPOS, 1, 0);

    let combo = w::CreateWindowExW(
        0,
        combo_cls.as_ptr(),
        w::wide("").as_ptr(),
        w::WS_CHILD | w::WS_VISIBLE | w::WS_TABSTOP | w::CBS_DROPDOWNLIST | w::WS_VSCROLL,
        11,
        171,
        251,
        160,
        hwnd,
        DLG_BOOSTER as isize,
        inst,
        std::ptr::null_mut(),
    );
    w::SendMessageW(combo, w::WM_SETFONT, font as w::WPARAM, 1);
    w::combo_add_string(combo, "");
    for f in &files {
        w::combo_add_string(combo, f);
    }
    w::combo_set_selection(combo, 0);

    let add = w::CreateWindowExW(
        0,
        button_cls.as_ptr(),
        w::wide("Add").as_ptr(),
        w::WS_CHILD | w::WS_VISIBLE | w::WS_TABSTOP | w::BS_PUSHBUTTON,
        208,
        212,
        54,
        23,
        hwnd,
        DLG_ADD as isize,
        inst,
        std::ptr::null_mut(),
    );
    w::SendMessageW(add, w::WM_SETFONT, font as w::WPARAM, 1);

    let state = Box::new(DialogState {
        parent: app.hwnd,
        booster_files: files,
    });
    w::SetWindowLongPtrW(hwnd, w::GWLP_USERDATA, Box::into_raw(state) as isize);

    // Modal-style nested message loop for the dialog; exits as soon as the
    // dialog window is destroyed (not via PostQuitMessage, which would also
    // tear down the main window's loop).
    let mut msg: w::MSG = std::mem::zeroed();
    while w::IsWindow(hwnd) != 0 && w::GetMessageW(&mut msg, 0, 0, 0) > 0 {
        w::TranslateMessage(&msg);
        w::DispatchMessageW(&msg);
    }
    let state_ptr = w::SetWindowLongPtrW(hwnd, w::GWLP_USERDATA, 0);
    if state_ptr != 0 {
        drop(Box::from_raw(state_ptr as *mut DialogState));
    }
    w::DeleteObject(font);
    app.dialog_open = false;
}

// ---- Entry -----------------------------------------------------------------

/// Owns the HOIC main window and its GDI resources for the unified shell.
pub struct HoicWindow {
    pub hwnd: isize,
    app: Box<App>,
}

impl Drop for HoicWindow {
    fn drop(&mut self) {
        if let Some(mut a) = self.app.attack.take() {
            a.stop();
        }
        unsafe {
            for h in [
                self.app.bg_brush,
                self.app.font_label,
                self.app.font_bold,
                self.app.font_fire,
            ] {
                w::DeleteObject(h);
            }
        }
    }
}

/// Creates the HOIC window (hidden until the shell activates it).
pub fn create() -> Option<HoicWindow> {
    unsafe {
        let icc = w::INITCOMMONCONTROLSEX {
            dwSize: std::mem::size_of::<w::INITCOMMONCONTROLSEX>() as u32,
            dwICC: w::ICC_BAR_CLASSES | w::ICC_STANDARD_CLASSES,
        };
        w::InitCommonControlsEx(&icc);
    }
    let inst = unsafe { w::GetModuleHandleW(std::ptr::null()) };
    let class_name = w::wide("HOIC_MAIN_WINDOW");
    let bg_brush = unsafe { w::CreateSolidBrush(color(BG_COLOR)) };
    let arial = w::wide("Arial");
    let make_font = |height: i32, weight: i32| unsafe {
        w::CreateFontW(
            height,
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            w::DEFAULT_CHARSET,
            0,
            0,
            w::DEFAULT_QUALITY,
            w::FF_DONTCARE,
            arial.as_ptr(),
        )
    };
    let font_label = make_font(-11, w::FW_NORMAL);
    let font_bold = make_font(-11, w::FW_BOLD);
    let font_fire = make_font(-18, w::FW_BOLD);

    let wc = w::WNDCLASSEXW {
        cbSize: std::mem::size_of::<w::WNDCLASSEXW>() as u32,
        style: w::CS_HREDRAW | w::CS_VREDRAW,
        lpfnWndProc: Some(main_proc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: inst,
        hIcon: unsafe { w::LoadIconW(0, w::IDI_APPLICATION as *const u16) },
        hCursor: unsafe { w::LoadCursorW(0, w::IDC_ARROW as *const u16) },
        hbrBackground: bg_brush,
        lpszMenuName: std::ptr::null(),
        lpszClassName: class_name.as_ptr(),
        hIconSm: 0,
    };
    unsafe { w::RegisterClassExW(&wc) };

    let title = w::wide("H.O.I.C. | v2.1.003 | Truth is on the side of the oppressed.");
    let style = w::WS_OVERLAPPEDWINDOW & !w::WS_MAXIMIZEBOX;
    let menu = unsafe { crate::shell::build_menu() };
    let mut rc = w::RECT {
        left: 0,
        top: 0,
        right: CLIENT_W,
        bottom: CLIENT_H,
    };
    // bMenu = 1 reserves the unified Mode menu bar above the unchanged client area.
    unsafe { w::AdjustWindowRectEx(&mut rc, style, 1, 0) };
    let ww = rc.right - rc.left;
    let wh = rc.bottom - rc.top;
    let hwnd = unsafe {
        w::CreateWindowExW(
            0,
            class_name.as_ptr(),
            title.as_ptr(),
            style,
            120,
            120,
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
        bg_brush,
        font_label,
        font_bold,
        font_fire,
        targets: Vec::new(),
        selected: None,
        threads: 2,
        firing: false,
        attack: None,
        total_bytes: Arc::new(AtomicU64::new(0)),
        spin: 0,
        dialog_open: false,
    });
    unsafe {
        w::SetWindowLongPtrW(hwnd, w::GWLP_USERDATA, (&mut *app as *mut App) as isize);
        w::SetTimer(hwnd, TIMER_ID, 100, std::ptr::null_mut());
    }
    Some(HoicWindow { hwnd, app })
}