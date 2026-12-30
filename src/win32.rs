#![allow(non_snake_case, dead_code, clippy::upper_case_acronyms)]
use std::ffi::c_void;

pub type BOOL = i32;
pub type DWORD = u32;
pub type WPARAM = usize;
pub type LPARAM = isize;
pub type LRESULT = isize;
pub type COLORREF = u32;
pub type ATOM = u16;

#[repr(C)]
pub struct WNDCLASSEXW {
    pub cbSize: u32,
    pub style: u32,
    pub lpfnWndProc: Option<unsafe extern "system" fn(isize, u32, WPARAM, LPARAM) -> LRESULT>,
    pub cbClsExtra: i32,
    pub cbWndExtra: i32,
    pub hInstance: isize,
    pub hIcon: isize,
    pub hCursor: isize,
    pub hbrBackground: isize,
    pub lpszMenuName: *const u16,
    pub lpszClassName: *const u16,
    pub hIconSm: isize,
}

#[repr(C)]
pub struct MSG {
    pub hwnd: isize,
    pub message: u32,
    pub wParam: WPARAM,
    pub lParam: LPARAM,
    pub time: u32,
    pub pt_x: i32,
    pub pt_y: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct RECT {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[repr(C)]
pub struct PAINTSTRUCT {
    pub hdc: isize,
    pub fErase: BOOL,
    pub rcPaint: RECT,
    pub fRestore: BOOL,
    pub fIncUpdate: BOOL,
    pub rgbReserved: [u8; 32],
}

#[repr(C)]
pub struct DRAWITEMSTRUCT {
    pub CtlType: u32,
    pub CtlID: u32,
    pub itemID: u32,
    pub itemAction: u32,
    pub itemState: u32,
    pub hwndItem: isize,
    pub hDC: isize,
    pub rcItem: RECT,
    pub itemData: usize,
}

#[repr(C)]
pub struct BITMAPINFOHEADER {
    pub biSize: u32,
    pub biWidth: i32,
    pub biHeight: i32,
    pub biPlanes: u16,
    pub biBitCount: u16,
    pub biCompression: u32,
    pub biSizeImage: u32,
    pub biXPelsPerMeter: i32,
    pub biYPelsPerMeter: i32,
    pub biClrUsed: u32,
    pub biClrImportant: u32,
}

#[repr(C)]
pub struct INITCOMMONCONTROLSEX {
    pub dwSize: DWORD,
    pub dwICC: DWORD,
}

#[repr(C)]
pub struct SIZE {
    pub cx: i32,
    pub cy: i32,
}

// Window styles
pub const WS_OVERLAPPEDWINDOW: u32 = 0x00CF0000;
pub const WS_MAXIMIZEBOX: u32 = 0x00010000;
pub const WS_MINIMIZEBOX: u32 = 0x00020000;
pub const WS_THICKFRAME: u32 = 0x00040000;
pub const WS_SYSMENU: u32 = 0x00080000;
pub const WS_CAPTION: u32 = 0x00C00000;
pub const WS_POPUP: u32 = 0x80000000;
pub const WS_BORDER: u32 = 0x00800000;
pub const WS_VISIBLE: u32 = 0x10000000;
pub const WS_CHILD: u32 = 0x40000000;
pub const WS_CLIPCHILDREN: u32 = 0x02000000;
pub const WS_CLIPSIBLINGS: u32 = 0x04000000;
pub const WS_TABSTOP: u32 = 0x00010000;
pub const WS_DISABLED: u32 = 0x08000000;
pub const WS_VSCROLL: u32 = 0x00200000;
pub const WS_EX_CLIENTEDGE: u32 = 0x00000200;
pub const WS_GROUP: u32 = 0x00020000;
pub const WS_EX_TRANSPARENT: u32 = 0x00000020;

// Button styles
pub const BS_PUSHBUTTON: u32 = 0x00000000;
pub const BS_DEFPUSHBUTTON: u32 = 0x00000001;
pub const BS_AUTOCHECKBOX: u32 = 0x00000003;
pub const BS_AUTORADIOBUTTON: u32 = 0x00000009;
pub const BS_OWNERDRAW: u32 = 0x0000000B;

// Edit styles
pub const ES_LEFT: u32 = 0x0000;
pub const ES_CENTER: u32 = 0x0001;
pub const ES_MULTILINE: u32 = 0x0004;
pub const ES_AUTOVSCROLL: u32 = 0x0040;
pub const ES_AUTOHSCROLL: u32 = 0x0080;
pub const ES_READONLY: u32 = 0x0800;

// Static styles
pub const SS_LEFT: u32 = 0x00000000;
pub const SS_CENTER: u32 = 0x00000001;
pub const SS_RIGHT: u32 = 0x00000002;
pub const SS_CENTERIMAGE: u32 = 0x00000200;

// Combo styles
pub const CBS_DROPDOWNLIST: u32 = 0x0003;
pub const CBS_OWNERDRAWFIXED: u32 = 0x0010;
pub const CBS_HASSTRINGS: u32 = 0x0200;

// Trackbar styles
pub const TBS_HORZ: u32 = 0x0000;
pub const TBS_AUTOTICKS: u32 = 0x0001;

// Messages
pub const WM_CREATE: u32 = 0x0001;
pub const WM_DESTROY: u32 = 0x0002;
pub const WM_SIZE: u32 = 0x0005;
pub const WM_PAINT: u32 = 0x000F;
pub const WM_CLOSE: u32 = 0x0010;
pub const WM_ERASEBKGND: u32 = 0x0014;
pub const WM_DRAWITEM: u32 = 0x002B;
pub const WM_MEASUREITEM: u32 = 0x002C;
pub const WM_SETREDRAW: u32 = 0x000B;
pub const WM_SETFONT: u32 = 0x0030;
pub const WM_GETMINMAXINFO: u32 = 0x0024;
pub const WM_KEYDOWN: u32 = 0x0100;
pub const WM_KEYUP: u32 = 0x0101;
pub const WM_COMMAND: u32 = 0x0111;
pub const WM_TIMER: u32 = 0x0113;
pub const WM_HSCROLL: u32 = 0x0114;
pub const WM_CTLCOLORMSGBOX: u32 = 0x0132;
pub const WM_CTLCOLOREDIT: u32 = 0x0133;
pub const WM_CTLCOLORLISTBOX: u32 = 0x0134;
pub const WM_CTLCOLORBTN: u32 = 0x0135;
pub const WM_CTLCOLORDLG: u32 = 0x0136;
pub const WM_CTLCOLORSCROLLBAR: u32 = 0x0137;
pub const WM_CTLCOLORSTATIC: u32 = 0x0138;
pub const WM_LBUTTONDOWN: u32 = 0x0201;
pub const WM_MOUSEMOVE: u32 = 0x0200;
pub const WM_LBUTTONUP: u32 = 0x0202;
pub const WM_LBUTTONDBLCLK: u32 = 0x0203;
pub const WM_NCHITTEST: u32 = 0x0084;
pub const WM_SETCURSOR: u32 = 0x0020;
pub const WM_GETTEXT: u32 = 0x000D;
pub const WM_GETTEXTLENGTH: u32 = 0x000E;
pub const WM_SETTEXT: u32 = 0x000C;
pub const WM_NULL: u32 = 0x0000;

// Control notifications
pub const BN_CLICKED: u16 = 0;
pub const CBN_SELCHANGE: u16 = 1;
pub const EN_CHANGE: u16 = 0x0300;
pub const EN_UPDATE: u16 = 0x0400;

// Message box
pub const MB_OK: u32 = 0x00000000;
pub const MB_ICONERROR: u32 = 0x00000010;
pub const MB_ICONINFORMATION: u32 = 0x00000040;

// Buttons
pub const BM_GETCHECK: u32 = 0x00F0;
pub const BM_SETCHECK: u32 = 0x00F1;
pub const BM_CLICK: u32 = 0x00F5;
pub const BST_UNCHECKED: usize = 0;
pub const BST_CHECKED: usize = 1;

// Combo
pub const CB_ADDSTRING: u32 = 0x0143;
pub const CB_GETCURSEL: u32 = 0x0147;
pub const CB_SETCURSEL: u32 = 0x014E;
pub const CB_GETLBTEXT: u32 = 0x0148;
pub const CB_GETLBTEXTLEN: u32 = 0x0149;

// Trackbar
pub const TBM_GETPOS: u32 = 0x0400;
pub const TBM_SETRANGE: u32 = 0x0406;
pub const TBM_SETRANGEMIN: u32 = 0x0401;
pub const TBM_SETRANGEMAX: u32 = 0x0402;
pub const TBM_SETTICFREQ: u32 = 0x0414;
pub const TBM_SETPOS: u32 = 0x0405;

// Scroll
pub const SB_THUMBTRACK: u16 = 5;
pub const SB_THUMBPOSITION: u16 = 4;
pub const SB_LINELEFT: u16 = 0;
pub const SB_LINERIGHT: u16 = 1;
pub const SB_PAGELEFT: u16 = 2;
pub const SB_PAGERIGHT: u16 = 3;
pub const SB_ENDSCROLL: u16 = 8;

// Keys
pub const VK_RETURN: WPARAM = 0x0D;
pub const VK_LEFT: WPARAM = 0x25;
pub const VK_UP: WPARAM = 0x26;
pub const VK_RIGHT: WPARAM = 0x27;
pub const VK_DOWN: WPARAM = 0x28;
pub const VK_A: WPARAM = 0x41;
pub const VK_B: WPARAM = 0x42;
pub const VK_F1: WPARAM = 0x70;
pub const VK_F10: WPARAM = 0x79;

// Stock objects
pub const WHITE_BRUSH: i32 = 0;
pub const LTGRAY_BRUSH: i32 = 1;
pub const GRAY_BRUSH: i32 = 2;
pub const DKGRAY_BRUSH: i32 = 3;
pub const BLACK_BRUSH: i32 = 4;
pub const NULL_BRUSH: i32 = 5;
pub const HOLLOW_BRUSH: i32 = 5;

// Misc
pub const SM_CXSCREEN: i32 = 0;
pub const SM_CYSCREEN: i32 = 1;
pub const SW_SHOW: i32 = 5;
pub const SW_MINIMIZE: i32 = 6;
pub const SW_HIDE: i32 = 0;
pub const SW_SHOWNORMAL: i32 = 1;

pub const GWLP_USERDATA: i32 = -21;
pub const HWND_TOP: isize = 0;
pub const SWP_NOSIZE: u32 = 0x0001;
pub const SWP_NOMOVE: u32 = 0x0002;
pub const SWP_NOACTIVATE: u32 = 0x0010;
pub const SWP_FRAMECHANGED: u32 = 0x0020;

pub const DT_LEFT: u32 = 0x0000;
pub const DT_CENTER: u32 = 0x0001;
pub const DT_RIGHT: u32 = 0x0002;
pub const DT_VCENTER: u32 = 0x0004;
pub const DT_SINGLELINE: u32 = 0x0020;
pub const DT_END_ELLIPSIS: u32 = 0x00008000;
pub const DT_NOPREFIX: u32 = 0x00000800;

pub const TRANSPARENT: i32 = 1;
pub const OPAQUE: i32 = 2;
pub const PS_SOLID: i32 = 0;
pub const PS_NULL: i32 = 5;
pub const PS_INSIDEFRAME: i32 = 6;
pub const NULL_PEN: i32 = 8;
pub const COLOR_BTNFACE: i32 = 15;
pub const IDC_ARROW2: isize = 32512;
pub const DEFAULT_CHARSET: u32 = 1;
pub const DEFAULT_QUALITY: u32 = 0;
pub const FF_DONTCARE: u32 = 0;
pub const FW_NORMAL: i32 = 400;
pub const FW_BOLD: i32 = 700;

pub const EB_LEFT: u32 = 0;

pub const IDC_ARROW: isize = 32512;
pub const IDI_APPLICATION: isize = 32512;

pub const SRCCOPY: u32 = 0x00CC0020;
pub const DIB_RGB_COLORS: u32 = 0;

pub const HTTRANSPARENT: LRESULT = -1;

pub const ICC_BAR_CLASSES: DWORD = 0x00000004;
pub const ICC_STANDARD_CLASSES: DWORD = 0x00004000;

pub const STATE_SYSTEM_DISABLED: u32 = 0x00000001;

pub const MF_STRING: u32 = 0x0000;
pub const TPM_LEFTALIGN: u32 = 0x0000;
pub const TPM_RIGHTBUTTON: u32 = 0x0002;

pub const CS_HREDRAW: u32 = 0x0002;
pub const CS_VREDRAW: u32 = 0x0001;
pub const CS_DBLCLKS: u32 = 0x0008;

pub const WM_CAPTURECHANGED: u32 = 0x0215;
pub const WM_ACTIVATE: u32 = 0x0006;

pub const GW_OWNER: u32 = 4;

#[link(name = "gdi32")]
#[link(name = "comctl32")]
#[link(name = "shell32")]
unsafe extern "system" {
    pub safe fn EnableWindow(hWnd: isize, bEnable: BOOL) -> BOOL;
    pub safe fn ShowWindow(hWnd: isize, nCmdShow: i32) -> BOOL;
    pub safe fn UpdateWindow(hWnd: isize) -> BOOL;
    pub safe fn SetTimer(hWnd: isize, nIDEvent: usize, uElapse: u32, lpTimerFunc: *mut c_void) -> usize;
    pub safe fn IsWindowEnabled(hWnd: isize) -> BOOL;
    pub safe fn IsWindowVisible(hWnd: isize) -> BOOL;
    pub safe fn IsWindow(hWnd: isize) -> BOOL;

    pub fn GetModuleHandleW(lpModuleName: *const u16) -> isize;
    pub fn RegisterClassExW(lpwcx: *const WNDCLASSEXW) -> ATOM;
    pub fn CreateWindowExW(
        dwExStyle: DWORD,
        lpClassName: *const u16,
        lpWindowName: *const u16,
        dwStyle: DWORD,
        x: i32,
        y: i32,
        nWidth: i32,
        nHeight: i32,
        hWndParent: isize,
        hMenu: isize,
        hInstance: isize,
        lpParam: *mut c_void,
    ) -> isize;
    pub fn DefWindowProcW(hWnd: isize, Msg: u32, wParam: WPARAM, lParam: LPARAM) -> LRESULT;
    pub fn GetMessageW(lpMsg: *mut MSG, hWnd: isize, wMsgFilterMin: u32, wMsgFilterMax: u32) -> BOOL;
    pub fn TranslateMessage(lpMsg: *const MSG) -> BOOL;
    pub fn DispatchMessageW(lpMsg: *const MSG) -> LRESULT;
    pub fn PostQuitMessage(nExitCode: i32);
    pub fn DestroyWindow(hWnd: isize) -> BOOL;
    pub fn SetWindowTextW(hWnd: isize, lpString: *const u16) -> BOOL;
    pub fn GetWindowTextLengthW(hWnd: isize) -> i32;
    pub fn GetWindowTextW(hWnd: isize, lpString: *mut u16, nMaxCount: i32) -> i32;
    pub fn SendMessageW(hWnd: isize, Msg: u32, wParam: WPARAM, lParam: LPARAM) -> LRESULT;
    pub fn PostMessageW(hWnd: isize, Msg: u32, wParam: WPARAM, lParam: LPARAM) -> BOOL;
    pub fn SetFocus(hWnd: isize) -> isize;
    pub fn GetFocus() -> isize;
    pub fn MessageBoxW(hWnd: isize, lpText: *const u16, lpCaption: *const u16, uType: u32) -> i32;
    pub fn LoadIconW(hInstance: isize, lpIconName: *const u16) -> isize;
    pub fn LoadCursorW(hInstance: isize, lpCursorName: *const u16) -> isize;
    pub fn GetStockObject(iObject: i32) -> isize;
    pub fn CreateSolidBrush(crColor: COLORREF) -> isize;
    pub fn DeleteObject(hObject: isize) -> BOOL;
    pub fn SetBkColor(hdc: isize, crColor: COLORREF) -> COLORREF;
    pub fn SetTextColor(hdc: isize, crColor: COLORREF) -> COLORREF;
    pub fn SetBkMode(hdc: isize, iMode: i32) -> i32;
    pub fn GetDlgCtrlID(hWnd: isize) -> i32;
    pub fn GetDlgItem(hDlg: isize, nIDDlgItem: i32) -> isize;
    pub fn AttachConsole(dwProcessId: u32) -> BOOL;
    pub fn KillTimer(hWnd: isize, uIDEvent: usize) -> BOOL;
    pub fn InitCommonControls();
    pub fn GetLastError() -> DWORD;
    pub fn SetWindowLongPtrW(hWnd: isize, nIndex: i32, dwNewLong: isize) -> isize;
    pub fn GetWindowLongPtrW(hWnd: isize, nIndex: i32) -> isize;

    pub fn BeginPaint(hWnd: isize, lpPaint: *mut PAINTSTRUCT) -> isize;
    pub fn EndPaint(hWnd: isize, lpPaint: *const PAINTSTRUCT) -> BOOL;
    pub fn GetClientRect(hWnd: isize, lpRect: *mut RECT) -> BOOL;
    pub fn GetWindowRect(hWnd: isize, lpRect: *mut RECT) -> BOOL;
    pub fn FillRect(hDC: isize, lprc: *const RECT, hbr: isize) -> i32;
    pub fn CreateFontW(
        cHeight: i32,
        cWidth: i32,
        cEscapement: i32,
        cOrientation: i32,
        cWeight: i32,
        bItalic: DWORD,
        bUnderline: DWORD,
        bStrikeOut: DWORD,
        iCharSet: DWORD,
        iOutPrecision: DWORD,
        iClipPrecision: DWORD,
        iQuality: DWORD,
        iPitchAndFamily: DWORD,
        pszFaceName: *const u16,
    ) -> isize;
    pub fn SelectObject(hDC: isize, h: isize) -> isize;
    pub fn DrawTextW(hDC: isize, lpchText: *const u16, cchText: i32, lprc: *mut RECT, format: u32) -> i32;
    pub fn TextOutW(hDC: isize, x: i32, y: i32, lpString: *const u16, c: i32) -> BOOL;
    pub fn GetTextExtentPoint32W(hDC: isize, lpString: *const u16, c: i32, lpSize: *mut SIZE) -> BOOL;
    pub fn StretchDIBits(
        hdc: isize,
        xDest: i32,
        yDest: i32,
        wDest: i32,
        hDest: i32,
        xSrc: i32,
        ySrc: i32,
        wSrc: i32,
        hSrc: i32,
        lpBits: *const c_void,
        lpbmi: *const BITMAPINFOHEADER,
        iUsage: u32,
        rop: u32,
    ) -> i32;
    pub fn GetParent(hWnd: isize) -> isize;
    pub fn GetSystemMetrics(nIndex: i32) -> i32;
    pub fn AdjustWindowRectEx(lpRect: *mut RECT, dwStyle: DWORD, bMenu: BOOL, dwExStyle: DWORD) -> BOOL;
    pub fn InvalidateRect(hWnd: isize, lpRect: *const RECT, bErase: BOOL) -> BOOL;
    pub fn InitCommonControlsEx(picci: *const INITCOMMONCONTROLSEX) -> BOOL;
    pub fn SetWindowPos(hWnd: isize, hWndInsertAfter: isize, X: i32, Y: i32, cx: i32, cy: i32, uFlags: u32) -> BOOL;
    pub fn CreateIconFromResourceEx(
        presbits: *const u8,
        dwResSize: u32,
        fIcon: BOOL,
        dwVer: u32,
        cxDesired: i32,
        cyDesired: i32,
        Flags: u32,
    ) -> isize;
    pub fn CreatePen(iStyle: i32, cWidth: i32, color: COLORREF) -> isize;
    pub fn MoveToEx(hdc: isize, x: i32, y: i32, lppt: *mut c_void) -> BOOL;
    pub fn LineTo(hdc: isize, x: i32, y: i32) -> BOOL;
    pub fn Rectangle(hdc: isize, left: i32, top: i32, right: i32, bottom: i32) -> BOOL;
    pub fn RoundRect(hdc: isize, left: i32, top: i32, right: i32, bottom: i32, width: i32, height: i32) -> BOOL;
    pub fn Ellipse(hdc: isize, left: i32, top: i32, right: i32, bottom: i32) -> BOOL;
    pub fn CreateRoundRectRgn(x1: i32, y1: i32, x2: i32, y2: i32, w: i32, h: i32) -> isize;
    pub fn SelectClipRgn(hdc: isize, hrgn: isize) -> i32;
    pub fn GetSysColor(nIndex: i32) -> u32;
    pub fn GetSysColorBrush(nIndex: i32) -> isize;
    pub fn ShellExecuteW(
        hwnd: isize,
        lpOperation: *const u16,
        lpFile: *const u16,
        lpParameters: *const u16,
        lpDirectory: *const u16,
        nShowCmd: i32,
    ) -> isize;
    pub fn OpenClipboard(hWndNewOwner: isize) -> BOOL;
    pub fn EmptyClipboard() -> BOOL;
    pub fn CloseClipboard() -> BOOL;
    pub fn SetClipboardData(uFormat: u32, hMem: isize) -> isize;
    pub fn GlobalAlloc(uFlags: u32, dwBytes: usize) -> isize;
    pub fn GlobalLock(hMem: isize) -> *mut c_void;
    pub fn GlobalUnlock(hMem: isize) -> BOOL;
    pub fn GetCursorPos(lpPoint: *mut POINT) -> BOOL;
    pub fn ScreenToClient(hWnd: isize, lpPoint: *mut POINT) -> BOOL;
    pub fn SetCapture(hWnd: isize) -> isize;
    pub fn ReleaseCapture() -> BOOL;
    pub fn GetKeyState(nVirtKey: i32) -> i16;
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct POINT {
    pub x: i32,
    pub y: i32,
}

pub const CF_UNICODETEXT: u32 = 13;
pub const GMEM_MOVEABLE: u32 = 0x0002;

pub fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    (r as COLORREF) | ((g as COLORREF) << 8) | ((b as COLORREF) << 16)
}

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn window_text(hwnd: isize) -> String {
    let len = unsafe { SendMessageW(hwnd, WM_GETTEXTLENGTH, 0, 0) };
    if len <= 0 {
        return String::new();
    }
    let mut buf = vec![0u16; (len as usize) + 1];
    let n = unsafe { SendMessageW(hwnd, WM_GETTEXT, buf.len(), buf.as_mut_ptr() as LPARAM) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

pub fn set_window_text(hwnd: isize, text: &str) {
    let w = wide(text);
    unsafe {
        SendMessageW(hwnd, WM_SETTEXT, 0, w.as_ptr() as LPARAM);
    }
}

pub fn is_checked(hwnd: isize) -> bool {
    unsafe { SendMessageW(hwnd, BM_GETCHECK, 0, 0) == BST_CHECKED as LRESULT }
}

pub fn set_checked(hwnd: isize, checked: bool) {
    unsafe {
        SendMessageW(
            hwnd,
            BM_SETCHECK,
            if checked { BST_CHECKED as WPARAM } else { 0 },
            0,
        );
    }
}

pub fn combo_selection(hwnd: isize) -> isize {
    unsafe { SendMessageW(hwnd, CB_GETCURSEL, 0, 0) }
}

pub fn combo_set_selection(hwnd: isize, index: usize) {
    unsafe {
        SendMessageW(hwnd, CB_SETCURSEL, index as WPARAM, 0);
    }
}

pub fn combo_add_string(hwnd: isize, s: &str) {
    let w = wide(s);
    unsafe {
        SendMessageW(hwnd, CB_ADDSTRING, 0, w.as_ptr() as LPARAM);
    }
}

pub fn trackbar_pos(hwnd: isize) -> i32 {
    unsafe { SendMessageW(hwnd, TBM_GETPOS, 0, 0) as i32 }
}

pub fn trackbar_set_pos(hwnd: isize, pos: usize) {
    unsafe {
        SendMessageW(hwnd, TBM_SETPOS, 1, pos as LPARAM);
    }
}

pub fn beep() {
    unsafe {
        MessageBeep(0xFFFFFFFF);
    }
}

#[link(name = "user32")]
unsafe extern "system" {
    pub fn MessageBeep(uType: u32) -> BOOL;
}

// ---- Unified mode-switch menu support ---------------------------------------

pub const VK_F2: WPARAM = 0x71;
pub const SWP_NOZORDER: u32 = 0x0004;
pub const MF_POPUP: u32 = 0x0010;
pub const MF_SEPARATOR: u32 = 0x0800;
pub const MF_CHECKED: u32 = 0x0008;
pub const MF_UNCHECKED: u32 = 0x0000;

#[link(name = "user32")]
unsafe extern "system" {
    pub fn SetForegroundWindow(hWnd: isize) -> BOOL;
    pub fn CreateMenu() -> isize;
    pub fn CreatePopupMenu() -> isize;
    pub fn AppendMenuW(hMenu: isize, uFlags: u32, uIDNewItem: usize, lpNewItem: *const u16) -> BOOL;
    pub fn SetMenu(hWnd: isize, hMenu: isize) -> BOOL;
    pub fn GetMenu(hWnd: isize) -> isize;
    pub fn CheckMenuItem(hMenu: isize, uCheck: u32, uCheckFlags: u32) -> u32;
    pub fn DrawMenuBar(hWnd: isize) -> BOOL;
}
// ---- Unified GUI additions ------------------------------------------------

pub const CLEARTYPE_QUALITY: u32 = 6;
pub const LBS_NOTIFY: u32 = 0x0001;
pub const LBS_NOINTEGRALHEIGHT: u32 = 0x0100;
pub const LB_ADDSTRING: u32 = 0x0180;
pub const LB_DELETESTRING: u32 = 0x0182;
pub const LB_RESETCONTENT: u32 = 0x0184;
pub const LB_SETCURSEL: u32 = 0x0186;
pub const LB_GETCURSEL: u32 = 0x0188;
pub const LB_GETCOUNT: u32 = 0x018B;
pub const CB_SETITEMHEIGHT: u32 = 0x0153;
