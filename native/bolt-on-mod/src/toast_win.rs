// SPDX-License-Identifier: GPL-3.0-or-later
//! Tiny transient on-screen line for the F9 quick-test cycle. On Windows it is
//! one small topmost, click-through GDI popup that hides itself after a short
//! time. It never takes focus and is not a menu. Other platforms keep a no-op
//! stub so the runtime and tests still build.

#[cfg(not(windows))]
pub fn show(_text: &str) {}

#[cfg(not(windows))]
pub fn pump() {}

#[cfg(not(windows))]
pub fn close() {}

#[cfg(windows)]
pub use windows_impl::{close, pump, show};

#[cfg(windows)]
mod windows_impl {
    use std::cell::Cell;
    use std::panic::{catch_unwind, AssertUnwindSafe};
    use std::ptr;

    use windows_sys::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
    use windows_sys::Win32::Graphics::Gdi::{
        BeginPaint, CreateFontW, CreateSolidBrush, DeleteObject, DrawTextW, EndPaint, FillRect,
        InvalidateRect, SelectObject, SetBkMode, SetTextColor, UpdateWindow, PAINTSTRUCT,
        TRANSPARENT,
    };
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetClientRect,
        GetSystemMetrics, KillTimer, LoadCursorW, PeekMessageW, RegisterClassExW, SetTimer,
        SetWindowPos, ShowWindow, TranslateMessage, HWND_TOPMOST, IDC_ARROW, MSG, PM_REMOVE,
        SM_CXSCREEN, SM_CYSCREEN, SWP_NOACTIVATE, SWP_SHOWWINDOW, WM_DESTROY, WM_ERASEBKGND,
        WM_PAINT, WM_TIMER, WNDCLASSEXW, WS_EX_NOACTIVATE, WS_EX_TOPMOST, WS_EX_TRANSPARENT,
        WS_POPUP,
    };

    const TOAST_WIDTH: i32 = 480;
    const TOAST_HEIGHT: i32 = 44;
    const TOAST_MS: u32 = 1600;
    const TIMER_ID: usize = 1;
    const COLOR_BG: COLORREF = rgb(21, 23, 26);
    const COLOR_TEXT: COLORREF = rgb(232, 236, 240);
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
    }

    struct WinToast {
        hwnd: HWND,
        text: String,
        closed: bool,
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

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn class_name() -> Vec<u16> {
        wide("BoltOnQuickCycleToast")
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
            let class = class_name();
            let title = wide("Bolt-On quick cycle");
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
                closed: false,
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
        let screen_w = unsafe { GetSystemMetrics(SM_CXSCREEN) }.max(1);
        let screen_h = unsafe { GetSystemMetrics(SM_CYSCREEN) }.max(1);
        let x = ((screen_w - TOAST_WIDTH) / 2).max(0);
        let y = (screen_h - TOAST_HEIGHT - 120).max(0);
        unsafe {
            SetWindowPos(
                toast.hwnd,
                HWND_TOPMOST,
                x,
                y,
                TOAST_WIDTH,
                TOAST_HEIGHT,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
            // 4 = SW_SHOWNOACTIVATE. The toast never takes focus from the game.
            ShowWindow(toast.hwnd, 4);
            let _ = SetTimer(toast.hwnd, TIMER_ID, TOAST_MS, None);
            let _ = InvalidateRect(toast.hwnd, ptr::null(), 0);
            let _ = UpdateWindow(toast.hwnd);
        }
    }

    pub fn pump() {
        let raw = ACTIVE.with(|cell| cell.get());
        if raw.is_null() {
            return;
        }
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
        let raw = ACTIVE.with(|cell| cell.get());
        if raw.is_null() {
            return;
        }
        let closed = unsafe { (*raw).closed };
        if closed {
            ACTIVE.with(|cell| cell.set(ptr::null_mut()));
            // SAFETY: the pointer came from Box::into_raw on this worker thread.
            let boxed = unsafe { Box::from_raw(raw) };
            drop(boxed);
        }
    }

    pub fn close() {
        let raw = ACTIVE.with(|cell| cell.get());
        if raw.is_null() {
            return;
        }
        // SAFETY: the pointer is the live Box created by `show_inner`.
        let hwnd = unsafe { (*raw).hwnd };
        if !hwnd.is_null() {
            unsafe {
                DestroyWindow(hwnd);
            }
        }
        pump();
    }

    unsafe fn paint(toast: &mut WinToast) {
        let mut ps = PAINTSTRUCT::default();
        let hdc = unsafe { BeginPaint(toast.hwnd, &mut ps) };
        if hdc.is_null() {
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
                CreateFontW(-18, 0, 0, 0, 600, 0, 0, 0, 1, 0, 0, 5, 0, FACE.as_ptr())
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
            SetTextColor(hdc, COLOR_TEXT);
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

    unsafe fn dispatch_message(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        match msg {
            WM_PAINT => {
                let raw = ACTIVE.with(|cell| cell.get());
                if !raw.is_null() {
                    let toast = unsafe { &mut *raw };
                    unsafe { paint(toast) };
                }
                0
            }
            WM_ERASEBKGND => 1,
            WM_TIMER => {
                unsafe {
                    let _ = KillTimer(hwnd, TIMER_ID);
                    // 0 = SW_HIDE. The window stays alive for the next F9 press.
                    ShowWindow(hwnd, 0);
                }
                0
            }
            WM_DESTROY => {
                let raw = ACTIVE.with(|cell| cell.get());
                if !raw.is_null() {
                    let toast = unsafe { &mut *raw };
                    toast.closed = true;
                    toast.hwnd = ptr::null_mut();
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
