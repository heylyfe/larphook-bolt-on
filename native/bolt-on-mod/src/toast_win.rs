// SPDX-License-Identifier: GPL-3.0-or-later
//! Tiny on-screen overlays. The transient line is for the F9 quick-test cycle;
//! the persistent badge is the small low-opacity "BOLT-ON ON" corner indicator
//! while the mod is enabled and effects are active. On Windows both are
//! topmost, click-through, no-activate GDI popups. The badge has no timer and
//! only touches Win32 when its wanted on/off state changes, so it never takes
//! focus, takes no input and does not flicker. Other platforms keep no-op
//! stubs so the runtime and tests still build.

/// Top-left corner of the persistent badge for a screen width, kept inside
/// the screen on very narrow displays.
pub fn badge_origin(screen_width: i32, width: i32, margin: i32) -> (i32, i32) {
    let screen_width = screen_width.max(1);
    let margin = margin.max(0);
    (
        screen_width
            .saturating_sub(width.max(1) + margin)
            .max(0),
        margin,
    )
}

#[cfg(not(windows))]
pub fn show(_text: &str) {}

#[cfg(not(windows))]
pub fn pump() {}

#[cfg(not(windows))]
pub fn close() {}

#[cfg(not(windows))]
pub fn close_all() {}

#[cfg(not(windows))]
pub fn set_badge(_visible: bool) {}

#[cfg(windows)]
pub use windows_impl::{close, close_all, pump, set_badge, show};

#[cfg(windows)]
mod windows_impl {
    use std::cell::Cell;
    use std::panic::{catch_unwind, AssertUnwindSafe};
    use std::ptr;

    use crate::editor::scale_for_dpi;
    use windows_sys::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
    use windows_sys::Win32::Graphics::Gdi::{
        BeginPaint, CreateFontW, CreateSolidBrush, DeleteObject, DrawTextW, EndPaint, FillRect,
        InvalidateRect, SelectObject, SetBkMode, SetTextColor, UpdateWindow, PAINTSTRUCT,
        TRANSPARENT,
    };
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetClientRect,
        GetSystemMetrics, KillTimer, LoadCursorW, PeekMessageW, RegisterClassExW,
        SetLayeredWindowAttributes, SetTimer, SetWindowPos, ShowWindow, TranslateMessage,
        HWND_TOPMOST, IDC_ARROW, LWA_ALPHA, MSG, PM_REMOVE, SM_CXSCREEN, SM_CYSCREEN,
        SWP_NOACTIVATE, SWP_SHOWWINDOW, WM_DESTROY, WM_DISPLAYCHANGE, WM_ERASEBKGND, WM_PAINT,
        WM_SETTINGCHANGE, WM_TIMER, WNDCLASSEXW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOPMOST,
        WS_EX_TRANSPARENT, WS_POPUP,
    };

    const TOAST_WIDTH: i32 = 480;
    const TOAST_HEIGHT: i32 = 44;
    const TOAST_BOTTOM_OFFSET: i32 = 120;
    const TOAST_MS: u32 = 1600;
    const TIMER_ID: usize = 1;

    const BADGE_WIDTH: i32 = 120;
    const BADGE_HEIGHT: i32 = 26;
    const BADGE_MARGIN: i32 = 12;
    const WM_DPICHANGED: u32 = 0x02E0;

    fn toast_metrics(dpi: u32) -> (i32, i32, i32) {
        (
            scale_for_dpi(TOAST_WIDTH, dpi),
            scale_for_dpi(TOAST_HEIGHT, dpi),
            scale_for_dpi(TOAST_BOTTOM_OFFSET, dpi),
        )
    }

    fn badge_metrics(dpi: u32) -> (i32, i32, i32) {
        (
            scale_for_dpi(BADGE_WIDTH, dpi),
            scale_for_dpi(BADGE_HEIGHT, dpi),
            scale_for_dpi(BADGE_MARGIN, dpi),
        )
    }
    /// Layered window alpha 0-255: about 59% opaque, readable but unobtrusive.
    const BADGE_ALPHA: u8 = 150;

    const COLOR_BG: COLORREF = rgb(21, 23, 26);
    const COLOR_BADGE_BG: COLORREF = rgb(21, 23, 26);
    const COLOR_BADGE_TEXT: COLORREF = rgb(222, 232, 216);
    const DT_CENTER: u32 = 1;
    const DT_VCENTER: u32 = 4;
    const DT_SINGLELINE: u32 = 0x20;
    const DT_END_ELLIPSIS: u32 = 0x8000;
    const DT_NOPREFIX: u32 = 0x800;

    const fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
        (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
    }

    thread_local! {
        static ACTIVE: Cell<*mut WinToast> = const { Cell::new(ptr::null_mut()) };
        static BADGE: Cell<*mut WinBadge> = const { Cell::new(ptr::null_mut()) };
    }

    struct WinToast {
        hwnd: HWND,
        text: String,
        visible: bool,
        closed: bool,
        dpi: u32,
        brush: *mut std::ffi::c_void,
        font: *mut std::ffi::c_void,
        wide: Vec<u16>,
    }

    impl Drop for WinToast {
        fn drop(&mut self) {
            unsafe {
                if !self.brush.is_null() {
                    DeleteObject(self.brush);
                }
                if !self.font.is_null() {
                    DeleteObject(self.font);
                }
            }
        }
    }

    struct WinBadge {
        hwnd: HWND,
        visible: bool,
        closed: bool,
        dpi: u32,
        brush: *mut std::ffi::c_void,
        font: *mut std::ffi::c_void,
        wide: Vec<u16>,
    }

    impl Drop for WinBadge {
        fn drop(&mut self) {
            unsafe {
                if !self.brush.is_null() {
                    DeleteObject(self.brush);
                }
                if !self.font.is_null() {
                    DeleteObject(self.font);
                }
            }
        }
    }

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn toast_class_name() -> Vec<u16> {
        wide("BoltOnQuickCycleToast")
    }

    fn badge_class_name() -> Vec<u16> {
        wide("BoltOnOnBadge")
    }

    fn register_class(class: &[u16]) -> bool {
        let instance = unsafe { GetModuleHandleW(ptr::null()) };
        let wnd_class = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: 0,
            lpfnWndProc: Some(wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: instance,
            hIcon: ptr::null_mut(),
            hCursor: unsafe { LoadCursorW(ptr::null_mut(), IDC_ARROW) },
            hbrBackground: ptr::null_mut(),
            lpszMenuName: ptr::null(),
            lpszClassName: class.as_ptr(),
            hIconSm: ptr::null_mut(),
        };
        let _ = unsafe { RegisterClassExW(&wnd_class) };
        true
    }

    pub fn show(text: &str) {
        if text.is_empty() {
            return;
        }
        let _ = catch_unwind(AssertUnwindSafe(|| show_inner(text)));
    }

    fn show_inner(text: &str) {
        let raw = ACTIVE.with(|cell| cell.get());
        if raw.is_null() {
            let class = toast_class_name();
            register_class(&class);
            let title = wide("Bolt-On quick cycle");
            let instance = unsafe { GetModuleHandleW(ptr::null()) };
            let hwnd = unsafe {
                CreateWindowExW(
                    WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT,
                    class.as_ptr(),
                    title.as_ptr(),
                    WS_POPUP,
                    0,
                    0,
                    TOAST_WIDTH,
                    TOAST_HEIGHT,
                    ptr::null_mut(),
                    ptr::null_mut(),
                    instance,
                    ptr::null(),
                )
            };
            if hwnd.is_null() {
                return;
            }
            let toast = Box::new(WinToast {
                hwnd,
                text: text.to_string(),
                visible: false,
                closed: false,
                dpi: 96,
                brush: ptr::null_mut(),
                font: ptr::null_mut(),
                wide: Vec::new(),
            });
            let raw = Box::into_raw(toast);
            ACTIVE.with(|cell| cell.set(raw));
        } else {
            // SAFETY: the pointer is the live Box created above on this worker
            // thread and only freed by `pump` after WM_DESTROY.
            let toast = unsafe { &mut *raw };
            toast.text.clear();
            toast.text.push_str(text);
        }
        let raw = ACTIVE.with(|cell| cell.get());
        if raw.is_null() {
            return;
        }
        let toast = unsafe { &mut *raw };
        toast.visible = true;
        unsafe { reposition_toast(toast) };
        unsafe {
            // 4 = SW_SHOWNOACTIVATE. The toast never takes focus from the game.
            ShowWindow(toast.hwnd, 4);
            let _ = SetTimer(toast.hwnd, TIMER_ID, TOAST_MS, None);
            let _ = InvalidateRect(toast.hwnd, ptr::null(), 0);
            let _ = UpdateWindow(toast.hwnd);
        }
    }

    unsafe fn reposition_toast(toast: &WinToast) {
        if toast.hwnd.is_null() || !toast.visible {
            return;
        }
        let screen_w = unsafe { GetSystemMetrics(SM_CXSCREEN) }.max(1);
        let screen_h = unsafe { GetSystemMetrics(SM_CYSCREEN) }.max(1);
        let (width, height, bottom_offset) = toast_metrics(toast.dpi);
        let x = ((screen_w - width) / 2).max(0);
        let y = (screen_h - height - bottom_offset).max(0);
        unsafe {
            SetWindowPos(
                toast.hwnd,
                HWND_TOPMOST,
                x,
                y,
                width,
                height,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
        }
    }

    unsafe fn reposition_badge(badge: &WinBadge) {
        if badge.hwnd.is_null() || !badge.visible {
            return;
        }
        let screen_w = unsafe { GetSystemMetrics(SM_CXSCREEN) }.max(1);
        let (width, height, margin) = badge_metrics(badge.dpi);
        let (x, y) = crate::toast_win::badge_origin(screen_w, width, margin);
        unsafe {
            SetWindowPos(
                badge.hwnd,
                HWND_TOPMOST,
                x,
                y,
                width,
                height,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
        }
    }

    /// Set the persistent corner badge visibility. Steady-state calls with the
    /// same value return immediately without any Win32 call.
    pub fn set_badge(visible: bool) {
        let _ = catch_unwind(AssertUnwindSafe(|| set_badge_inner(visible)));
    }

    fn set_badge_inner(visible: bool) {
        let mut raw = BADGE.with(|cell| cell.get());
        if raw.is_null() {
            if !visible {
                return;
            }
            let class = badge_class_name();
            register_class(&class);
            let title = wide("Bolt-On ON");
            let instance = unsafe { GetModuleHandleW(ptr::null()) };
            let screen_w = unsafe { GetSystemMetrics(SM_CXSCREEN) }.max(1);
            let (badge_w, badge_h, badge_margin) = badge_metrics(96);
            let (x, y) = crate::toast_win::badge_origin(screen_w, badge_w, badge_margin);
            let hwnd = unsafe {
                CreateWindowExW(
                    WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_LAYERED,
                    class.as_ptr(),
                    title.as_ptr(),
                    WS_POPUP,
                    x,
                    y,
                    badge_w,
                    badge_h,
                    ptr::null_mut(),
                    ptr::null_mut(),
                    instance,
                    ptr::null(),
                )
            };
            if hwnd.is_null() {
                return;
            }
            unsafe {
                SetLayeredWindowAttributes(hwnd, 0, BADGE_ALPHA, LWA_ALPHA);
            }
            let badge = Box::new(WinBadge {
                hwnd,
                visible: false,
                closed: false,
                dpi: 96,
                brush: ptr::null_mut(),
                font: ptr::null_mut(),
                wide: Vec::new(),
            });
            raw = Box::into_raw(badge);
            BADGE.with(|cell| cell.set(raw));
        }
        if raw.is_null() {
            return;
        }
        // SAFETY: the pointer is the live Box created above on this worker
        // thread and only freed by `pump` after WM_DESTROY.
        let badge = unsafe { &mut *raw };
        if badge.visible == visible {
            return;
        }
        let screen_w = unsafe { GetSystemMetrics(SM_CXSCREEN) }.max(1);
        let (badge_w, badge_h, badge_margin) = badge_metrics(badge.dpi);
        let (x, y) = crate::toast_win::badge_origin(screen_w, badge_w, badge_margin);
        badge.visible = visible;
        unsafe {
            if visible {
                SetWindowPos(
                    badge.hwnd,
                    HWND_TOPMOST,
                    x,
                    y,
                    badge_w,
                    badge_h,
                    SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
                // 4 = SW_SHOWNOACTIVATE. The badge never takes focus.
                ShowWindow(badge.hwnd, 4);
                let _ = InvalidateRect(badge.hwnd, ptr::null(), 0);
                let _ = UpdateWindow(badge.hwnd);
            } else {
                // 0 = SW_HIDE. Keep the window alive so re-showing is cheap.
                ShowWindow(badge.hwnd, 0);
            }
        }
    }

    pub fn pump() {
        let raw = ACTIVE.with(|cell| cell.get());
        let badge_raw = BADGE.with(|cell| cell.get());
        if !raw.is_null() || !badge_raw.is_null() {
            let mut msg = MSG::default();
            loop {
                let has = unsafe { PeekMessageW(&mut msg, ptr::null_mut(), 0, 0, PM_REMOVE) };
                if has == 0 {
                    break;
                }
                unsafe {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
        }
        let raw = ACTIVE.with(|cell| cell.get());
        if !raw.is_null() && unsafe { (*raw).closed } {
            ACTIVE.with(|cell| cell.set(ptr::null_mut()));
            // SAFETY: the pointer came from Box::into_raw on this worker thread.
            let boxed = unsafe { Box::from_raw(raw) };
            drop(boxed);
        }
        let badge_raw = BADGE.with(|cell| cell.get());
        if !badge_raw.is_null() && unsafe { (*badge_raw).closed } {
            BADGE.with(|cell| cell.set(ptr::null_mut()));
            // SAFETY: the pointer came from Box::into_raw on this worker thread.
            let boxed = unsafe { Box::from_raw(badge_raw) };
            drop(boxed);
        }
    }

    /// Close only the transient toast; the persistent badge stays alive so F3
    /// reload or F8 off/on can hide and show it without recreating the window.
    pub fn close() {
        let raw = ACTIVE.with(|cell| cell.get());
        if !raw.is_null() {
            // SAFETY: the pointer is the live Box created by `show_inner`.
            let hwnd = unsafe { (*raw).hwnd };
            if !hwnd.is_null() {
                unsafe {
                    DestroyWindow(hwnd);
                }
            }
        }
        pump();
    }

    /// Destroy both overlay windows on runtime shutdown.
    pub fn close_all() {
        close();
        let badge_raw = BADGE.with(|cell| cell.get());
        if !badge_raw.is_null() {
            // SAFETY: the pointer is the live Box created by `set_badge_inner`.
            let hwnd = unsafe { (*badge_raw).hwnd };
            if !hwnd.is_null() {
                unsafe {
                    DestroyWindow(hwnd);
                }
            }
        }
        pump();
    }

    unsafe fn paint_toast(toast: &mut WinToast) {
        let mut ps = PAINTSTRUCT::default();
        let hdc = unsafe { BeginPaint(toast.hwnd, &mut ps) };
        if hdc.is_null() {
            return;
        }
        if !toast.visible {
            unsafe { EndPaint(toast.hwnd, &ps) };
            return;
        }
        let mut rc = RECT::default();
        if unsafe { GetClientRect(toast.hwnd, &mut rc) } == 0 {
            unsafe { EndPaint(toast.hwnd, &ps) };
            return;
        }
        if toast.brush.is_null() {
            toast.brush = unsafe { CreateSolidBrush(COLOR_BG) };
        }
        if !toast.brush.is_null() {
            unsafe {
                FillRect(hdc, &rc, toast.brush);
            }
        }
        const FACE: [u16; 9] = [83, 101, 103, 111, 101, 32, 85, 73, 0];
        if toast.font.is_null() {
            toast.font = unsafe {
                CreateFontW(
                    -scale_for_dpi(18, toast.dpi),
                    0,
                    0,
                    0,
                    600,
                    0,
                    0,
                    0,
                    1,
                    0,
                    0,
                    5,
                    0,
                    FACE.as_ptr(),
                )
            };
        }
        let old_font = if toast.font.is_null() {
            ptr::null_mut()
        } else {
            unsafe { SelectObject(hdc, toast.font) }
        };
        toast.wide.clear();
        toast.wide.extend(toast.text.encode_utf16());
        let mut text_rc = rc;
        unsafe {
            SetBkMode(hdc, TRANSPARENT as i32);
            SetTextColor(hdc, COLOR_BADGE_TEXT);
            DrawTextW(
                hdc,
                toast.wide.as_ptr(),
                toast.wide.len() as i32,
                &mut text_rc,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS,
            );
        }
        if !old_font.is_null() {
            unsafe {
                SelectObject(hdc, old_font);
            }
        }
        unsafe { EndPaint(toast.hwnd, &ps) };
    }

    unsafe fn paint_badge(badge: &mut WinBadge) {
        let mut ps = PAINTSTRUCT::default();
        let hdc = unsafe { BeginPaint(badge.hwnd, &mut ps) };
        if hdc.is_null() {
            return;
        }
        if !badge.visible {
            unsafe { EndPaint(badge.hwnd, &ps) };
            return;
        }
        let mut rc = RECT::default();
        if unsafe { GetClientRect(badge.hwnd, &mut rc) } == 0 {
            unsafe { EndPaint(badge.hwnd, &ps) };
            return;
        }
        if badge.brush.is_null() {
            badge.brush = unsafe { CreateSolidBrush(COLOR_BADGE_BG) };
        }
        if !badge.brush.is_null() {
            unsafe {
                FillRect(hdc, &rc, badge.brush);
            }
        }
        const FACE: [u16; 9] = [83, 101, 103, 111, 101, 32, 85, 73, 0];
        if badge.font.is_null() {
            badge.font = unsafe {
                CreateFontW(
                    -scale_for_dpi(13, badge.dpi),
                    0,
                    0,
                    0,
                    600,
                    0,
                    0,
                    0,
                    1,
                    0,
                    0,
                    5,
                    0,
                    FACE.as_ptr(),
                )
            };
        }
        let old_font = if badge.font.is_null() {
            ptr::null_mut()
        } else {
            unsafe { SelectObject(hdc, badge.font) }
        };
        badge.wide.clear();
        badge.wide.extend("BOLT-ON ON".encode_utf16());
        let mut text_rc = rc;
        unsafe {
            SetBkMode(hdc, TRANSPARENT as i32);
            SetTextColor(hdc, COLOR_BADGE_TEXT);
            DrawTextW(
                hdc,
                badge.wide.as_ptr(),
                badge.wide.len() as i32,
                &mut text_rc,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS,
            );
        }
        if !old_font.is_null() {
            unsafe {
                SelectObject(hdc, old_font);
            }
        }
        unsafe { EndPaint(badge.hwnd, &ps) };
    }

    unsafe fn dispatch_message(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        match msg {
            WM_PAINT => {
                let raw = ACTIVE.with(|cell| cell.get());
                if !raw.is_null() {
                    let toast = unsafe { &mut *raw };
                    if toast.hwnd == hwnd {
                        unsafe { paint_toast(toast) };
                        return 0;
                    }
                }
                let badge_raw = BADGE.with(|cell| cell.get());
                if !badge_raw.is_null() {
                    let badge = unsafe { &mut *badge_raw };
                    if badge.hwnd == hwnd {
                        unsafe { paint_badge(badge) };
                    }
                }
                0
            }
            WM_ERASEBKGND => 1,
            WM_DISPLAYCHANGE | WM_SETTINGCHANGE => {
                let raw = ACTIVE.with(|cell| cell.get());
                if !raw.is_null() {
                    let toast = unsafe { &mut *raw };
                    if toast.hwnd == hwnd {
                        unsafe { reposition_toast(toast) };
                    }
                }
                let badge_raw = BADGE.with(|cell| cell.get());
                if !badge_raw.is_null() {
                    let badge = unsafe { &mut *badge_raw };
                    if badge.hwnd == hwnd {
                        unsafe { reposition_badge(badge) };
                    }
                }
                0
            }
            WM_DPICHANGED => {
                let dpi = (wparam & 0xFFFF) as u32;
                let raw = ACTIVE.with(|cell| cell.get());
                if !raw.is_null() {
                    let toast = unsafe { &mut *raw };
                    if toast.hwnd == hwnd {
                        if dpi >= 96 {
                            toast.dpi = dpi;
                        }
                        if !toast.font.is_null() {
                            unsafe { DeleteObject(toast.font) };
                            toast.font = ptr::null_mut();
                        }
                        unsafe { reposition_toast(toast) };
                        let _ = unsafe { InvalidateRect(hwnd, ptr::null(), 0) };
                        return 0;
                    }
                }
                let badge_raw = BADGE.with(|cell| cell.get());
                if !badge_raw.is_null() {
                    let badge = unsafe { &mut *badge_raw };
                    if badge.hwnd == hwnd {
                        if dpi >= 96 {
                            badge.dpi = dpi;
                        }
                        if !badge.font.is_null() {
                            unsafe { DeleteObject(badge.font) };
                            badge.font = ptr::null_mut();
                        }
                        unsafe { reposition_badge(badge) };
                        let _ = unsafe { InvalidateRect(hwnd, ptr::null(), 0) };
                    }
                }
                0
            }
            WM_TIMER => {
                let raw = ACTIVE.with(|cell| cell.get());
                if !raw.is_null() && unsafe { (*raw).hwnd } == hwnd {
                    unsafe {
                        let _ = KillTimer(hwnd, TIMER_ID);
                        (*raw).visible = false;
                        // 0 = SW_HIDE. The window stays alive for the next F9 press.
                        ShowWindow(hwnd, 0);
                    }
                }
                0
            }
            WM_DESTROY => {
                let raw = ACTIVE.with(|cell| cell.get());
                if !raw.is_null() {
                    let toast = unsafe { &mut *raw };
                    if toast.hwnd == hwnd {
                        toast.closed = true;
                        toast.hwnd = ptr::null_mut();
                    }
                }
                let badge_raw = BADGE.with(|cell| cell.get());
                if !badge_raw.is_null() {
                    let badge = unsafe { &mut *badge_raw };
                    if badge.hwnd == hwnd {
                        badge.closed = true;
                        badge.visible = false;
                        badge.hwnd = ptr::null_mut();
                    }
                }
                0
            }
            _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
        }
    }

    unsafe extern "system" fn wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        let result = catch_unwind(AssertUnwindSafe(|| unsafe {
            dispatch_message(hwnd, msg, wparam, lparam)
        }));
        match result {
            Ok(value) => value,
            Err(_) => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::badge_origin;

    #[test]
    fn badge_origin_stays_inside_narrow_screens() {
        assert_eq!(badge_origin(1920, 114, 14), (1792, 14));
        assert_eq!(badge_origin(800, 114, 14), (672, 14));
        assert_eq!(badge_origin(100, 114, 14), (0, 14));
        assert_eq!(badge_origin(0, 114, 14), (0, 14));
        assert_eq!(badge_origin(1920, 0, -4), (1919, 0));
    }
}
