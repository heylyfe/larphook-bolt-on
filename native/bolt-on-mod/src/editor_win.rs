// SPDX-License-Identifier: GPL-3.0-or-later
//! The Windows panel for the in-mod attachment editor. It is a dark, topmost
//! GDI window owned by the plugin worker thread. The game renderer is not
//! reachable from BBC-mods' Mod Settings screen, so the centre gun is a side
//! view drawn from the real gun model's bounds (`LookupModelByKey`) and the
//! fitted parts use the runtime's own placement and model binding.
//!
//! Non-Windows builds keep a stub so the pure editor state is still testable.

#[cfg(not(windows))]
use crate::editor::{EditorGun, EditorReload, EditorSession};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EditorPump {
    /// Config file change summary for the runtime to log and reload.
    pub changed: Option<String>,
    /// Read-only message for the runtime to log without reloading the loadout.
    pub message: Option<String>,
    pub closed: bool,
}

#[cfg(not(windows))]
pub fn open(_session: EditorSession) -> Result<(), String> {
    Err("the attachment editor window needs Windows".to_string())
}

#[cfg(not(windows))]
pub fn pump() -> EditorPump {
    EditorPump::default()
}

#[cfg(not(windows))]
pub fn close() {}

#[cfg(not(windows))]
pub fn sync_extras(_extras: crate::user_settings::Extras) {}

#[cfg(not(windows))]
pub fn sync_gun(_gun: EditorGun, _gun_allowed: bool) {}

#[cfg(not(windows))]
pub fn sync_reload(_reload: EditorReload) {}

#[cfg(not(windows))]
pub fn is_open() -> bool {
    false
}

#[cfg(windows)]
pub use windows_impl::{close, is_open, open, pump, sync_extras, sync_gun, sync_reload};

#[cfg(windows)]
mod windows_impl {
    use super::*;
    use crate::editor::{
        scale_for_dpi, ActionOutcome, ComparePanelLayout, CompareSide, CompareSource,
        CompareStatRow, EditorAction, EditorGun, EditorKey, EditorLayout, EditorReload,
        EditorSession, PreviewPart, PreviewProjection, Rect, ScreenRect, WindowRect,
        COMPARE_KEY_HINTS, PHOTO_KEY_HINTS, WINDOW_PREFERRED_HEIGHT, WINDOW_PREFERRED_WIDTH,
    };
    use crate::photo::PHOTO_ZOOM_STEP;
    use crate::shape::GunBounds;
    use std::cell::{Cell, RefCell};
    use std::collections::HashMap;
    use std::ffi::c_void;
    use std::panic::{catch_unwind, AssertUnwindSafe};
    use std::ptr;

    use windows_sys::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT,
    };
    use windows_sys::Win32::Graphics::Gdi::{
        BeginPaint, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreateFontW, CreatePen,
        CreateSolidBrush, DeleteDC, DeleteObject, DrawTextW, EndPaint, GetStockObject,
        InvalidateRect, LineTo, MoveToEx, Polygon, Rectangle, RoundRect, SelectObject, SetBkMode,
        SetTextColor, UpdateWindow, PAINTSTRUCT, PS_SOLID, SRCCOPY, TRANSPARENT,
    };
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetClientRect,
        GetSystemMetrics, GetWindowRect, IsIconic, LoadCursorW, PeekMessageW, RegisterClassExW,
        SetCursor, SetForegroundWindow, SetWindowPos, ShowWindow, SystemParametersInfoW,
        TranslateMessage,
        HWND_TOPMOST, IDC_ARROW, MSG, PM_REMOVE, SM_CXSCREEN, SM_CYSCREEN, SPI_GETWORKAREA,
        SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW, WM_ACTIVATEAPP, WM_CLOSE,
        WM_DESTROY, WM_DISPLAYCHANGE, WM_ERASEBKGND, WM_KEYDOWN, WM_KILLFOCUS, WM_LBUTTONDOWN,
        WM_LBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_MOVE, WM_PAINT, WM_SETCURSOR, WM_SETFOCUS,
        WM_SIZE, WNDCLASSEXW, WS_EX_TOPMOST, WS_POPUP, WS_VISIBLE,
    };

    const WM_MOUSELEAVE: u32 = 0x02A3;
    const WM_CAPTURECHANGED: u32 = 0x0215;
    const WM_DPICHANGED: u32 = 0x02E0;
    const COLOR_BG: COLORREF = rgb(21, 23, 26);
    const COLOR_PANEL: COLORREF = rgb(29, 32, 36);
    const COLOR_PANEL_DARK: COLORREF = rgb(24, 27, 31);
    const COLOR_CARD: COLORREF = rgb(35, 39, 44);
    const COLOR_CARD_HOVER: COLORREF = rgb(43, 48, 54);
    const COLOR_CARD_SELECTED: COLORREF = rgb(52, 60, 54);
    const COLOR_BORDER: COLORREF = rgb(52, 57, 63);
    const COLOR_BORDER_SELECTED: COLORREF = rgb(126, 136, 118);
    const COLOR_TEXT: COLORREF = rgb(205, 210, 214);
    const COLOR_MUTED: COLORREF = rgb(132, 140, 148);
    const COLOR_FAINT: COLORREF = rgb(89, 96, 103);
    const COLOR_ACCENT: COLORREF = rgb(164, 174, 148);
    const COLOR_WARN: COLORREF = rgb(188, 146, 128);
    const COLOR_GUN_BODY: COLORREF = rgb(78, 83, 88);
    const COLOR_GUN_LIGHT: COLORREF = rgb(96, 102, 108);
    const COLOR_GUN_DARK: COLORREF = rgb(55, 59, 63);
    const COLOR_GUN_EDGE: COLORREF = rgb(116, 123, 130);
    const COLOR_PART: COLORREF = rgb(139, 146, 153);
    const COLOR_PART_DARK: COLORREF = rgb(100, 106, 113);
    const COLOR_PART_EDGE: COLORREF = rgb(177, 184, 190);
    const COLOR_SELECTED_PART: COLORREF = rgb(196, 185, 154);

    const fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
        (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
    }

    const DT_LEFT: u32 = 0;
    const DT_CENTER: u32 = 1;
    const DT_RIGHT: u32 = 2;
    const DT_VCENTER: u32 = 4;
    const DT_SINGLELINE: u32 = 0x20;
    const DT_END_ELLIPSIS: u32 = 0x8000;
    const DT_NOPREFIX: u32 = 0x800;

    thread_local! {
        static ACTIVE: Cell<*mut WinEditor> = const { Cell::new(ptr::null_mut()) };
        static PANIC_LOGGED: Cell<bool> = const { Cell::new(false) };
        static GDI: RefCell<GdiCache> = RefCell::new(GdiCache::new());
        static TEXT_BUF: RefCell<Vec<u16>> = const { RefCell::new(Vec::new()) };
    }

    struct WinEditor {
        hwnd: HWND,
        session: EditorSession,
        hover: Option<EditorAction>,
        tracking_mouse: bool,
        photo_dragging: bool,
        last_mouse: Option<(i32, i32)>,
        changed: Option<String>,
        message: Option<String>,
        closed: bool,
        width: i32,
        height: i32,
        dpi: u32,
        layout: Option<(i32, i32, EditorLayout)>,
    }

    impl WinEditor {
        fn ensure_layout(&mut self) {
            let valid = self
                .layout
                .as_ref()
                .is_some_and(|(width, height, _)| *width == self.width && *height == self.height);
            if !valid {
                let layout = EditorLayout::compute(
                    self.width as f32,
                    self.height as f32,
                    &self.session,
                );
                self.layout = Some((self.width, self.height, layout));
            }
        }
    }

    impl Drop for WinEditor {
        fn drop(&mut self) {
            release_gdi();
        }
    }

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn class_name() -> Vec<u16> {
        wide("BoltOnAttachmentEditor")
    }

    fn work_area() -> ScreenRect {
        let mut rc = RECT::default();
        let ok = unsafe {
            SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut rc as *mut RECT as *mut c_void, 0)
        };
        if ok != 0 && rc.right > rc.left && rc.bottom > rc.top {
            ScreenRect::new(rc.left, rc.top, rc.right - rc.left, rc.bottom - rc.top)
        } else {
            ScreenRect::new(
                0,
                0,
                unsafe { GetSystemMetrics(SM_CXSCREEN) }.max(1),
                unsafe { GetSystemMetrics(SM_CYSCREEN) }.max(1),
            )
        }
    }

    fn clamp_window_to_screen(hwnd: HWND) {
        let minimized = unsafe { IsIconic(hwnd) } != 0;
        let mut rc = RECT::default();
        if unsafe { GetWindowRect(hwnd, &mut rc) } == 0 {
            return;
        }
        let current = WindowRect {
            x: rc.left,
            y: rc.top,
            width: (rc.right - rc.left).max(1),
            height: (rc.bottom - rc.top).max(1),
        };
        let fitted = crate::editor::clamp_window_rect(current, work_area(), minimized);
        if fitted != current {
            unsafe {
                SetWindowPos(
                    hwnd,
                    HWND_TOPMOST,
                    fitted.x,
                    fitted.y,
                    fitted.width,
                    fitted.height,
                    SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
            }
        }
    }

    unsafe fn dispatch_message(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
        editor: &mut WinEditor,
    ) -> LRESULT {
        match msg {
            WM_PAINT => {
                unsafe { paint_window(editor) };
                0
            }
            WM_ERASEBKGND => 1,
            WM_SIZE => {
                if crate::editor::window_size_is_minimized(wparam) {
                    if editor.photo_dragging {
                        unsafe { ReleaseCapture() };
                    }
                    editor.photo_dragging = false;
                    editor.last_mouse = None;
                    editor.tracking_mouse = false;
                    editor.hover = None;
                    return 0;
                }
                let mut rc = RECT::default();
                if unsafe { GetClientRect(hwnd, &mut rc) } != 0 {
                    editor.width = (rc.right - rc.left).max(1);
                    editor.height = (rc.bottom - rc.top).max(1);
                }
                clamp_window_to_screen(hwnd);
                unsafe { InvalidateRect(hwnd, ptr::null(), 0) };
                0
            }
            WM_DISPLAYCHANGE | WM_MOVE => {
                clamp_window_to_screen(hwnd);
                unsafe { InvalidateRect(hwnd, ptr::null(), 0) };
                0
            }
            WM_ACTIVATEAPP => {
                if wparam != 0 && unsafe { IsIconic(hwnd) } == 0 {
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
                    }
                }
                unsafe { InvalidateRect(hwnd, ptr::null(), 0) };
                0
            }
            WM_SETFOCUS | WM_KILLFOCUS => {
                if msg == WM_KILLFOCUS {
                    if editor.photo_dragging {
                        unsafe { ReleaseCapture() };
                    }
                    editor.photo_dragging = false;
                    editor.last_mouse = None;
                }
                unsafe { InvalidateRect(hwnd, ptr::null(), 0) };
                0
            }
            WM_CAPTURECHANGED => {
                // Capture can end without button-up (alt-tab, menu, another
                // popup); never keep panning after mouse capture is lost.
                editor.photo_dragging = false;
                editor.last_mouse = None;
                0
            }
            WM_DPICHANGED => {
                let dpi = (wparam & 0xFFFF) as u32;
                if dpi >= 96 {
                    editor.dpi = dpi;
                }
                if lparam != 0 {
                    let suggested = unsafe { ptr::read(lparam as *const RECT) };
                    let width = suggested.right.saturating_sub(suggested.left).max(1);
                    let height = suggested.bottom.saturating_sub(suggested.top).max(1);
                    unsafe {
                        SetWindowPos(
                            hwnd,
                            HWND_TOPMOST,
                            suggested.left,
                            suggested.top,
                            width,
                            height,
                            SWP_NOACTIVATE | SWP_SHOWWINDOW,
                        );
                    }
                }
                editor.layout = None;
                unsafe { InvalidateRect(hwnd, ptr::null(), 0) };
                0
            }
            WM_SETCURSOR => {
                let hit = (lparam & 0xFFFF) as u32;
                if hit == windows_sys::Win32::UI::WindowsAndMessaging::HTCLIENT {
                    let cursor = unsafe { LoadCursorW(ptr::null_mut(), IDC_ARROW) };
                    let _ = unsafe { SetCursor(cursor) };
                    1
                } else {
                    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
                }
            }
            WM_MOUSELEAVE => {
                editor.tracking_mouse = false;
                if !crate::editor::mouse_leave_keeps_drag(editor.photo_dragging) {
                    editor.last_mouse = None;
                }
                if editor.hover.take().is_some() {
                    unsafe { InvalidateRect(hwnd, ptr::null(), 0) };
                }
                0
            }
            WM_MOUSEMOVE => {
                let x = (lparam & 0xFFFF) as i16 as i32;
                let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
                if editor.session.photo.open {
                    if editor.photo_dragging {
                        if let Some((last_x, last_y)) = editor.last_mouse {
                            let dx = (x - last_x) as f32 / editor.width.max(1) as f32;
                            let dy = (y - last_y) as f32 / editor.height.max(1) as f32;
                            editor.session.photo.pan_by(dx, dy);
                            editor.last_mouse = Some((x, y));
                            unsafe { InvalidateRect(hwnd, ptr::null(), 0) };
                        }
                    }
                    return 0;
                }
                if !editor.tracking_mouse {
                    let mut track = TRACKMOUSEEVENT {
                        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    if unsafe { TrackMouseEvent(&mut track) } != 0 {
                        editor.tracking_mouse = true;
                    }
                }
                editor.ensure_layout();
                let hover = editor
                    .layout
                    .as_ref()
                    .and_then(|(_, _, layout)| layout.hit_test(x as f32, y as f32));
                if hover != editor.hover {
                    editor.hover = hover;
                    unsafe { InvalidateRect(hwnd, ptr::null(), 0) };
                }
                0
            }
            WM_LBUTTONDOWN => {
                let x = (lparam & 0xFFFF) as i16 as i32;
                let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
                if editor.session.photo.open {
                    editor.photo_dragging = true;
                    editor.last_mouse = Some((x, y));
                    unsafe { SetCapture(hwnd) };
                    return 0;
                }
                editor.ensure_layout();
                let action = editor
                    .layout
                    .as_ref()
                    .and_then(|(_, _, layout)| layout.hit_test(x as f32, y as f32));
                if let Some(action) = action {
                    editor.layout = None;
                    match action {
                        EditorAction::Close => unsafe {
                            DestroyWindow(hwnd);
                        },
                        EditorAction::SelectSlot(index) => {
                            editor.session.select_slot(index);
                            editor.hover = None;
                            unsafe { InvalidateRect(hwnd, ptr::null(), 0) };
                        }
                        EditorAction::PickItem(id) => {
                            if editor.session.pick_item(&id).is_ok() {
                                editor.changed = Some(format!(
                                    "saved {} ({})",
                                    editor.session.selected_detail(),
                                    editor.session.notice.clone().unwrap_or_default()
                                ));
                            }
                            unsafe { InvalidateRect(hwnd, ptr::null(), 0) };
                        }
                        EditorAction::CompareToggle => {
                            editor.session.toggle_compare();
                            editor.hover = None;
                            unsafe { InvalidateRect(hwnd, ptr::null(), 0) };
                        }
                        EditorAction::PhotoToggle => {
                            editor.session.toggle_photo();
                            editor.hover = None;
                            unsafe { InvalidateRect(hwnd, ptr::null(), 0) };
                        }
                        EditorAction::SaveLoadoutCard => {
                            let _ = editor.session.save_loadout_card();
                            editor.message = editor.session.notice.clone();
                            editor.hover = None;
                            unsafe { InvalidateRect(hwnd, ptr::null(), 0) };
                        }
                        EditorAction::CompareSource(side, source) => {
                            editor.session.set_compare_source(side, source);
                            editor.hover = None;
                            unsafe { InvalidateRect(hwnd, ptr::null(), 0) };
                        }
                    }
                }
                0
            }
            WM_LBUTTONUP => {
                if editor.photo_dragging {
                    unsafe { ReleaseCapture() };
                }
                editor.photo_dragging = false;
                editor.last_mouse = None;
                0
            }
            WM_MOUSEWHEEL => {
                if editor.session.photo.open {
                    let delta = ((wparam >> 16) & 0xFFFF) as i16 as i32;
                    if delta > 0 {
                        editor.session.photo.zoom_by(PHOTO_ZOOM_STEP);
                    } else if delta < 0 {
                        editor.session.photo.zoom_by(1.0 / PHOTO_ZOOM_STEP);
                    }
                    unsafe { InvalidateRect(hwnd, ptr::null(), 0) };
                }
                0
            }
            WM_KEYDOWN => {
                let vk = wparam as u32;
                let repeat = ((lparam as u32) & (1 << 30)) != 0;
                if let Some(key) = EditorSession::editor_key_for_vk(vk, &editor.session.keys) {
                    let outcome = editor.session.handle_key_event(key, repeat);
                    if key == EditorKey::Card && !repeat {
                        editor.message = editor.session.notice.clone();
                    }
                    match outcome {
                        ActionOutcome::Close => {
                            unsafe {
                                DestroyWindow(hwnd);
                            }
                            return 0;
                        }
                        ActionOutcome::Changed => {
                            editor.changed = Some(format!(
                                "saved {} ({})",
                                editor.session.selected_detail(),
                                editor.session.notice.clone().unwrap_or_default()
                            ));
                        }
                        ActionOutcome::NoChange => {}
                    }
                    if !editor.session.photo.open && editor.photo_dragging {
                        unsafe { ReleaseCapture() };
                        editor.photo_dragging = false;
                        editor.last_mouse = None;
                    }
                    editor.hover = None;
                    editor.layout = None;
                    if !editor.hwnd.is_null() {
                        unsafe { InvalidateRect(hwnd, ptr::null(), 0) };
                    }
                } else if !repeat && !editor.session.compare_open && !editor.session.photo.open {
                    if let Some(index) = EditorSession::slot_shortcut_for_vk(vk) {
                        editor.session.select_slot(index);
                        editor.hover = None;
                        editor.layout = None;
                        unsafe { InvalidateRect(hwnd, ptr::null(), 0) };
                    }
                }
                0
            }
            WM_CLOSE => {
                unsafe {
                    DestroyWindow(hwnd);
                }
                0
            }
            WM_DESTROY => {
                if editor.photo_dragging {
                    unsafe { ReleaseCapture() };
                    editor.photo_dragging = false;
                }
                release_gdi();
                editor.closed = true;
                editor.hwnd = ptr::null_mut();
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
        let raw = ACTIVE.with(|cell| cell.get());
        if raw.is_null() {
            return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
        }
        let result = catch_unwind(AssertUnwindSafe(|| {
            // SAFETY: `raw` is a live Box owned by this worker thread until
            // pump frees it after WM_DESTROY.
            let editor = unsafe { &mut *raw };
            unsafe { dispatch_message(hwnd, msg, wparam, lparam, editor) }
        }));
        match result {
            Ok(value) => value,
            Err(_) => {
                if !PANIC_LOGGED.with(|cell| cell.replace(true)) {
                    crate::append_log(
                        "editor: window message failed safely; mod keeps running; Mod Settings menu still works",
                    );
                }
                unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
            }
        }
    }

    pub fn open(session: EditorSession) -> Result<(), String> {
        if !ACTIVE.with(|cell| cell.get()).is_null() {
            return Err("the attachment editor is already open".to_string());
        }
        match catch_unwind(AssertUnwindSafe(|| open_inner(session))) {
            Ok(result) => result,
            Err(_) => Err("window setup failed safely".to_string()),
        }
    }

    fn open_inner(session: EditorSession) -> Result<(), String> {
        let screen = work_area();
        let fitted = WindowRect::fit_to(
            screen,
            WINDOW_PREFERRED_WIDTH,
            WINDOW_PREFERRED_HEIGHT,
            None,
        );
        let (x, y, width, height) = (fitted.x, fitted.y, fitted.width, fitted.height);

        let class = class_name();
        let title = wide(crate::editor::WINDOW_TITLE);
        let instance = unsafe { GetModuleHandleW(ptr::null()) };
        let class_ptr = class.as_ptr();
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
            lpszClassName: class_ptr,
            hIconSm: ptr::null_mut(),
        };
        let _ = unsafe { RegisterClassExW(&wnd_class) };
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_TOPMOST,
                class_ptr,
                title.as_ptr(),
                WS_POPUP | WS_VISIBLE,
                x,
                y,
                width,
                height,
                ptr::null_mut(),
                ptr::null_mut(),
                instance,
                ptr::null(),
            )
        };
        if hwnd.is_null() {
            return Err("CreateWindowExW returned no window".to_string());
        }
        let editor = Box::new(WinEditor {
            hwnd,
            session,
            hover: None,
            tracking_mouse: false,
            photo_dragging: false,
            last_mouse: None,
            changed: None,
            message: None,
            closed: false,
            width,
            height,
            dpi: 96,
            layout: None,
        });
        let raw = Box::into_raw(editor);
        ACTIVE.with(|cell| cell.set(raw));
        unsafe {
            SetWindowPos(hwnd, HWND_TOPMOST, x, y, width, height, SWP_SHOWWINDOW);
            ShowWindow(hwnd, 5);
            let _ = SetForegroundWindow(hwnd);
            UpdateWindow(hwnd);
            InvalidateRect(hwnd, ptr::null(), 0);
        }
        Ok(())
    }

    pub fn sync_extras(extras: crate::user_settings::Extras) {
        let raw = ACTIVE.with(|cell| cell.get());
        if raw.is_null() {
            return;
        }
        // SAFETY: the pointer is the live Box created by `open`.
        let editor = unsafe { &mut *raw };
        if editor.session.extras != extras {
            editor.session.apply_extras(extras);
            if !extras.photo_mode {
                if editor.photo_dragging && !editor.hwnd.is_null() {
                    unsafe { ReleaseCapture() };
                }
                editor.photo_dragging = false;
                editor.last_mouse = None;
            }
            editor.hover = None;
            editor.layout = None;
            if !editor.hwnd.is_null() {
                unsafe { InvalidateRect(editor.hwnd, ptr::null(), 0) };
            }
        }
    }

    /// Apply a runtime reload to the open panel without closing it. Unlike
    /// sync_gun, this also refreshes config, keys, extras and part effects so
    /// F3 reload never drops the user's place or edits.
    pub fn sync_reload(reload: EditorReload) {
        let raw = ACTIVE.with(|cell| cell.get());
        if raw.is_null() {
            return;
        }
        // SAFETY: the pointer is the live Box created by `open`.
        let editor = unsafe { &mut *raw };
        if !editor.session.apply_reload(reload) {
            return;
        }
        if editor.photo_dragging
            && (!editor.session.photo.open || !editor.session.extras.photo_mode)
        {
            if !editor.hwnd.is_null() {
                unsafe { ReleaseCapture() };
            }
            editor.photo_dragging = false;
            editor.last_mouse = None;
        }
        editor.hover = None;
        editor.layout = None;
        if !editor.hwnd.is_null() {
            unsafe { InvalidateRect(editor.hwnd, ptr::null(), 0) };
        }
    }

    pub fn is_open() -> bool {
        !ACTIVE.with(|cell| cell.get()).is_null()
    }

    /// Push a held-gun change from the runtime while the panel stays open.
    /// The slot, compare and photo state are kept; fit rules redraw at once.
    pub fn sync_gun(gun: EditorGun, gun_allowed: bool) {
        let raw = ACTIVE.with(|cell| cell.get());
        if raw.is_null() {
            return;
        }
        // SAFETY: the pointer is the live Box created by `open`.
        let editor = unsafe { &mut *raw };
        if editor.session.gun != gun || editor.session.gun_allowed != gun_allowed {
            editor.session.apply_gun(gun, gun_allowed);
            editor.hover = None;
            editor.layout = None;
            if !editor.hwnd.is_null() {
                unsafe { InvalidateRect(editor.hwnd, ptr::null(), 0) };
            }
        }
    }

    pub fn close() {
        let raw = ACTIVE.with(|cell| cell.get());
        if raw.is_null() {
            return;
        }
        // SAFETY: the pointer is the live Box created by `open`.
        let hwnd = unsafe { (*raw).hwnd };
        if !hwnd.is_null() {
            unsafe {
                DestroyWindow(hwnd);
            }
        }
        let _ = pump();
    }

    pub fn pump() -> EditorPump {
        let raw = ACTIVE.with(|cell| cell.get());
        if raw.is_null() {
            return EditorPump::default();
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
            return EditorPump::default();
        }
        // SAFETY: the pointer came from Box::into_raw in `open` and is only
        // freed here on the same worker thread.
        let editor = unsafe { &mut *raw };
        if !editor.closed {
            return EditorPump {
                changed: editor.changed.take(),
                message: editor.message.take(),
                closed: false,
            };
        }
        let changed = editor.changed.take();
        let message = editor.message.take();
        ACTIVE.with(|cell| cell.set(ptr::null_mut()));
        let boxed = unsafe { Box::from_raw(raw) };
        drop(boxed);
        EditorPump {
            changed,
            message,
            closed: true,
        }
    }

    struct BackBuffer {
        dc: *mut c_void,
        bitmap: *mut c_void,
        old: *mut c_void,
        width: i32,
        height: i32,
    }

    struct GdiCache {
        fonts: Option<GdiFonts>,
        fonts_dpi: u32,
        brushes: HashMap<COLORREF, *mut c_void>,
        pens: HashMap<(i32, COLORREF), *mut c_void>,
        backbuffer: Option<BackBuffer>,
    }

    impl GdiCache {
        fn new() -> Self {
            Self {
                fonts: None,
                fonts_dpi: 0,
                brushes: HashMap::new(),
                pens: HashMap::new(),
                backbuffer: None,
            }
        }

        unsafe fn fonts(&mut self, dpi: u32) -> GdiFonts {
            let dpi = dpi.max(96);
            if let Some(fonts) = self.fonts {
                if self.fonts_dpi == dpi {
                    return fonts;
                }
                unsafe { fonts.delete() };
            }
            let fonts = unsafe { GdiFonts::new(dpi) };
            self.fonts = Some(fonts);
            self.fonts_dpi = dpi;
            fonts
        }

        unsafe fn brush(&mut self, color: COLORREF) -> *mut c_void {
            if let Some(handle) = self.brushes.get(&color) {
                return *handle;
            }
            let handle = unsafe { CreateSolidBrush(color) };
            if !handle.is_null() {
                self.brushes.insert(color, handle);
            }
            handle
        }

        unsafe fn pen(&mut self, width: i32, color: COLORREF) -> *mut c_void {
            if let Some(handle) = self.pens.get(&(width, color)) {
                return *handle;
            }
            let handle = unsafe { CreatePen(PS_SOLID, width, color) };
            if !handle.is_null() {
                self.pens.insert((width, color), handle);
            }
            handle
        }

        unsafe fn ensure_backbuffer(
            &mut self,
            hdc: *mut c_void,
            width: i32,
            height: i32,
        ) -> *mut c_void {
            if let Some(bb) = self.backbuffer.as_ref() {
                if !bb.dc.is_null() && bb.width == width && bb.height == height {
                    return bb.dc;
                }
            }
            unsafe { self.release_backbuffer() };
            let dc = unsafe { CreateCompatibleDC(hdc) };
            if dc.is_null() {
                return ptr::null_mut();
            }
            let bitmap = unsafe { CreateCompatibleBitmap(hdc, width, height) };
            if bitmap.is_null() {
                unsafe { DeleteDC(dc) };
                return ptr::null_mut();
            }
            let old = unsafe { SelectObject(dc, bitmap) };
            if old.is_null() {
                unsafe {
                    DeleteObject(bitmap);
                    DeleteDC(dc);
                }
                return ptr::null_mut();
            }
            self.backbuffer = Some(BackBuffer {
                dc,
                bitmap,
                old,
                width,
                height,
            });
            dc
        }

        unsafe fn release_backbuffer(&mut self) {
            let Some(bb) = self.backbuffer.take() else {
                return;
            };
            unsafe {
                if !bb.old.is_null() {
                    SelectObject(bb.dc, bb.old);
                }
                if !bb.bitmap.is_null() {
                    DeleteObject(bb.bitmap);
                }
                if !bb.dc.is_null() {
                    DeleteDC(bb.dc);
                }
            }
        }

        unsafe fn release(&mut self) {
            unsafe { self.release_backbuffer() };
            if let Some(fonts) = self.fonts.take() {
                unsafe { fonts.delete() };
            }
            self.fonts_dpi = 0;
            for (_, handle) in self.brushes.drain() {
                if !handle.is_null() {
                    unsafe { DeleteObject(handle) };
                }
            }
            for (_, handle) in self.pens.drain() {
                if !handle.is_null() {
                    unsafe { DeleteObject(handle) };
                }
            }
        }
    }

    impl Drop for GdiCache {
        fn drop(&mut self) {
            unsafe { self.release() };
        }
    }

    fn release_gdi() {
        GDI.with(|cell| unsafe { cell.borrow_mut().release() });
        TEXT_BUF.with(|cell| cell.borrow_mut().clear());
    }

    unsafe fn cached_brush(color: COLORREF) -> *mut c_void {
        GDI.with(|cell| unsafe { cell.borrow_mut().brush(color) })
    }

    unsafe fn cached_pen(width: i32, color: COLORREF) -> *mut c_void {
        GDI.with(|cell| unsafe { cell.borrow_mut().pen(width, color) })
    }

    unsafe fn cached_fonts(dpi: u32) -> GdiFonts {
        GDI.with(|cell| unsafe { cell.borrow_mut().fonts(dpi) })
    }

    unsafe fn paint_window(editor: &mut WinEditor) {
        let mut ps = PAINTSTRUCT::default();
        let hdc = unsafe { BeginPaint(editor.hwnd, &mut ps) };
        if hdc.is_null() {
            return;
        }
        let mut rc = RECT::default();
        if unsafe { GetClientRect(editor.hwnd, &mut rc) } == 0 {
            unsafe { EndPaint(editor.hwnd, &ps) };
            return;
        }
        let width = rc.right - rc.left;
        let height = rc.bottom - rc.top;
        if width <= 0 || height <= 0 || width > 8192 || height > 8192 {
            unsafe { EndPaint(editor.hwnd, &ps) };
            return;
        }
        editor.width = width;
        editor.height = height;
        let mem = GDI.with(|cell| unsafe {
            cell.borrow_mut().ensure_backbuffer(hdc, width, height)
        });
        if mem.is_null() {
            unsafe { EndPaint(editor.hwnd, &ps) };
            return;
        }
        editor.ensure_layout();
        let layout = &editor.layout.as_ref().unwrap().2;
        unsafe { paint_editor(mem, width, height, editor, layout) };
        unsafe {
            BitBlt(hdc, 0, 0, width, height, mem, 0, 0, SRCCOPY);
            EndPaint(editor.hwnd, &ps);
        }
    }

    #[derive(Clone, Copy)]
    struct GdiFonts {
        small: *mut c_void,
        body: *mut c_void,
        label: *mut c_void,
        heading: *mut c_void,
        price: *mut c_void,
    }

    impl GdiFonts {
        unsafe fn new(dpi: u32) -> Self {
            const FACE: [u16; 9] = [83, 101, 103, 111, 101, 32, 85, 73, 0];
            let make = |height: i32, weight: u32| unsafe {
                CreateFontW(
                    -scale_for_dpi(height, dpi),
                    0,
                    0,
                    0,
                    weight as i32,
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
            Self {
                small: make(11, 400),
                body: make(13, 400),
                label: make(11, 600),
                heading: make(17, 600),
                price: make(22, 600),
            }
        }

        unsafe fn delete(self) {
            for font in [self.small, self.body, self.label, self.heading, self.price] {
                if !font.is_null() {
                    unsafe {
                        DeleteObject(font);
                    }
                }
            }
        }
    }

    fn rect_i(rect: Rect) -> (i32, i32, i32, i32) {
        (
            rect.x.round() as i32,
            rect.y.round() as i32,
            (rect.x + rect.w).round() as i32,
            (rect.y + rect.h).round() as i32,
        )
    }

    unsafe fn fill_rect(hdc: *mut c_void, rect: Rect, color: COLORREF) {
        let brush = unsafe { cached_brush(color) };
        let pen = unsafe { cached_pen(1, color) };
        if brush.is_null() || pen.is_null() {
            return;
        }
        let (l, t, r, b) = rect_i(rect);
        let old_brush = unsafe { SelectObject(hdc, brush) };
        let old_pen = unsafe { SelectObject(hdc, pen) };
        unsafe {
            Rectangle(hdc, l, t, r, b);
            if !old_brush.is_null() {
                SelectObject(hdc, old_brush);
            }
            if !old_pen.is_null() {
                SelectObject(hdc, old_pen);
            }
        }
    }

    unsafe fn stroke_rect(hdc: *mut c_void, rect: Rect, color: COLORREF, width: i32) {
        // A hollow outline: NULL_BRUSH keeps the filled background/part intact.
        let brush = unsafe { GetStockObject(5) };
        let pen = unsafe { cached_pen(width, color) };
        if brush.is_null() || pen.is_null() {
            return;
        }
        let (l, t, r, b) = rect_i(rect);
        let old_brush = unsafe { SelectObject(hdc, brush) };
        let old_pen = unsafe { SelectObject(hdc, pen) };
        unsafe {
            Rectangle(hdc, l, t, r, b);
            if !old_brush.is_null() {
                SelectObject(hdc, old_brush);
            }
            if !old_pen.is_null() {
                SelectObject(hdc, old_pen);
            }
        }
    }

    unsafe fn fill_round(hdc: *mut c_void, rect: Rect, color: COLORREF, radius: i32) {
        let brush = unsafe { cached_brush(color) };
        let pen = unsafe { cached_pen(1, color) };
        if brush.is_null() || pen.is_null() {
            return;
        }
        let (l, t, r, b) = rect_i(rect);
        let old_brush = unsafe { SelectObject(hdc, brush) };
        let old_pen = unsafe { SelectObject(hdc, pen) };
        unsafe {
            RoundRect(hdc, l, t, r, b, radius, radius);
            if !old_brush.is_null() {
                SelectObject(hdc, old_brush);
            }
            if !old_pen.is_null() {
                SelectObject(hdc, old_pen);
            }
        }
    }

    unsafe fn fill_polygon(hdc: *mut c_void, points: &[(i32, i32)], color: COLORREF) {
        if points.len() < 3 {
            return;
        }
        let mut stack = [windows_sys::Win32::Foundation::POINT { x: 0, y: 0 }; 16];
        let heap: Vec<windows_sys::Win32::Foundation::POINT>;
        let mapped: &[windows_sys::Win32::Foundation::POINT] = if points.len() <= stack.len() {
            for (index, (x, y)) in points.iter().enumerate() {
                stack[index] = windows_sys::Win32::Foundation::POINT { x: *x, y: *y };
            }
            &stack[..points.len()]
        } else {
            heap = points
                .iter()
                .map(|(x, y)| windows_sys::Win32::Foundation::POINT { x: *x, y: *y })
                .collect();
            &heap
        };
        let brush = unsafe { cached_brush(color) };
        let pen = unsafe { cached_pen(1, color) };
        if brush.is_null() || pen.is_null() {
            return;
        }
        let old_brush = unsafe { SelectObject(hdc, brush) };
        let old_pen = unsafe { SelectObject(hdc, pen) };
        unsafe {
            Polygon(hdc, mapped.as_ptr(), mapped.len() as i32);
            if !old_brush.is_null() {
                SelectObject(hdc, old_brush);
            }
            if !old_pen.is_null() {
                SelectObject(hdc, old_pen);
            }
        }
    }

    unsafe fn line(hdc: *mut c_void, x1: i32, y1: i32, x2: i32, y2: i32, color: COLORREF) {
        unsafe { line_width(hdc, x1, y1, x2, y2, color, 1) };
    }

    unsafe fn line_width(
        hdc: *mut c_void,
        x1: i32,
        y1: i32,
        x2: i32,
        y2: i32,
        color: COLORREF,
        width: i32,
    ) {
        let pen = unsafe { cached_pen(width, color) };
        if pen.is_null() {
            return;
        }
        let old = unsafe { SelectObject(hdc, pen) };
        unsafe {
            MoveToEx(hdc, x1, y1, ptr::null_mut());
            LineTo(hdc, x2, y2);
            if !old.is_null() {
                SelectObject(hdc, old);
            }
        }
    }

    unsafe fn draw_text(
        hdc: *mut c_void,
        text: &str,
        rect: Rect,
        font: *mut c_void,
        color: COLORREF,
        flags: u32,
    ) {
        if text.is_empty() || font.is_null() || rect.w <= 0.0 || rect.h <= 0.0 {
            return;
        }
        let mut rc = RECT {
            left: rect.x.round() as i32,
            top: rect.y.round() as i32,
            right: (rect.x + rect.w).round() as i32,
            bottom: (rect.y + rect.h).round() as i32,
        };
        TEXT_BUF.with(|cell| {
            let mut data = cell.borrow_mut();
            data.clear();
            data.extend(text.encode_utf16());
            let old = unsafe { SelectObject(hdc, font) };
            unsafe {
                SetBkMode(hdc, TRANSPARENT as i32);
                SetTextColor(hdc, color);
                DrawTextW(
                    hdc,
                    data.as_ptr(),
                    data.len() as i32,
                    &mut rc,
                    flags | DT_NOPREFIX,
                );
                if !old.is_null() {
                    SelectObject(hdc, old);
                }
            }
        });
    }

    unsafe fn paint_missing_marker(hdc: *mut c_void, x: f32, y: f32, color: COLORREF) {
        let cx = x.round() as i32;
        let cy = y.round() as i32;
        unsafe {
            stroke_rect(hdc, Rect::new(x - 6.0, y - 6.0, 12.0, 12.0), color, 1);
            line(hdc, cx - 4, cy, cx + 4, cy, color);
            line(hdc, cx, cy - 4, cx, cy + 4, color);
        }
    }

    unsafe fn paint_editor(
        hdc: *mut c_void,
        width: i32,
        height: i32,
        editor: &WinEditor,
        layout: &EditorLayout,
    ) {
        let fonts = unsafe { cached_fonts(editor.dpi) };
        let session = &editor.session;
        if session.photo.open && session.extras.photo_mode && layout.photo.is_some() {
            unsafe { paint_photo(hdc, editor, layout, &fonts) };
            return;
        }
        unsafe {
            fill_rect(
                hdc,
                Rect::new(0.0, 0.0, width as f32, height as f32),
                COLOR_BG,
            );
            fill_rect(hdc, layout.header, COLOR_PANEL_DARK);
            line(
                hdc,
                0,
                layout.header.bottom() as i32,
                width,
                layout.header.bottom() as i32,
                COLOR_BORDER,
            );

            // Header: brand, gun name, model key, compare and close buttons.
            // Optional extras only appear when their settings are on.
            draw_text(
                hdc,
                "BOLT-ON  /  ATTACHMENTS",
                Rect::new(layout.header.x + 12.0, layout.header.y + 8.0, 230.0, 26.0),
                fonts.label,
                COLOR_ACCENT,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE,
            );
            let gun_name = if session.gun.detected {
                if session.gun.last_known {
                    format!("{} (last known)", session.gun.name)
                } else {
                    session.gun.name.clone()
                }
            } else {
                "No gun detected".to_string()
            };
            let gun_family = if session.gun.detected {
                session.gun.family.clone()
            } else {
                "waiting for a held gun".to_string()
            };
            let gun_line = format!(
                "{}  ·  {}  ·  {}{}  ·  {}",
                gun_name,
                gun_family,
                session.gun.source.label(),
                session
                    .gun
                    .model_key
                    .map(|key| format!("  ·  0x{key:016X}"))
                    .unwrap_or_default(),
                session.status_line()
            );
            let controls_left = [
                layout.card_button,
                layout.photo_toggle,
                layout.compare_toggle,
            ]
            .iter()
            .filter(|rect| rect.w > 0.0)
            .map(|rect| rect.x)
            .fold(layout.close.x, f32::min);
            draw_text(
                hdc,
                &gun_line,
                Rect::new(
                    layout.header.x + 250.0,
                    layout.header.y + 6.0,
                    (controls_left - layout.header.x - 262.0).max(80.0),
                    30.0,
                ),
                fonts.body,
                COLOR_MUTED,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
            );
            if layout.card_button.w > 0.0 {
                let card_hover = editor.hover == Some(EditorAction::SaveLoadoutCard);
                fill_round(
                    hdc,
                    layout.card_button,
                    if card_hover {
                        COLOR_CARD_HOVER
                    } else {
                        COLOR_CARD
                    },
                    4,
                );
                draw_text(
                    hdc,
                    "Loadout Card  L",
                    layout.card_button,
                    fonts.small,
                    COLOR_TEXT,
                    DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                );
            }
            if layout.photo_toggle.w > 0.0 {
                let photo_hover = editor.hover == Some(EditorAction::PhotoToggle);
                fill_round(
                    hdc,
                    layout.photo_toggle,
                    if photo_hover {
                        COLOR_CARD_HOVER
                    } else {
                        COLOR_CARD
                    },
                    4,
                );
                draw_text(
                    hdc,
                    "Photo  P",
                    layout.photo_toggle,
                    fonts.small,
                    COLOR_TEXT,
                    DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                );
            }
            let compare_hover = editor.hover == Some(EditorAction::CompareToggle);
            fill_round(
                hdc,
                layout.compare_toggle,
                if compare_hover {
                    COLOR_CARD_HOVER
                } else {
                    COLOR_CARD
                },
                4,
            );
            draw_text(
                hdc,
                if session.compare_open {
                    "Back  C"
                } else {
                    "Compare  C"
                },
                layout.compare_toggle,
                fonts.small,
                COLOR_TEXT,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );
            let close_hover = editor.hover == Some(EditorAction::Close);
            fill_round(
                hdc,
                layout.close,
                if close_hover {
                    COLOR_CARD_HOVER
                } else {
                    COLOR_CARD
                },
                4,
            );
            draw_text(
                hdc,
                if session.compare_open {
                    "Close"
                } else {
                    "Esc  Close"
                },
                layout.close,
                fonts.small,
                COLOR_TEXT,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );

            if session.compare_open {
                paint_compare(hdc, layout, session, editor.hover.as_ref(), &fonts);
                fill_rect(hdc, layout.hints, COLOR_PANEL_DARK);
                draw_text(
                    hdc,
                    COMPARE_KEY_HINTS,
                    layout.hints,
                    fonts.small,
                    COLOR_MUTED,
                    DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                );
            } else {
                // Centre preview panel.
                fill_round(hdc, layout.preview, COLOR_PANEL_DARK, 4);
                stroke_rect(hdc, layout.preview, COLOR_BORDER, 1);
                draw_text(
                    hdc,
                    "HELD GUN  ·  SIDE VIEW",
                    Rect::new(
                        layout.preview.x + 14.0,
                        layout.preview.y + 8.0,
                        layout.preview.w - 28.0,
                        18.0,
                    ),
                    fonts.label,
                    COLOR_MUTED,
                    DT_LEFT | DT_VCENTER | DT_SINGLELINE,
                );
                paint_preview(hdc, layout, session, &fonts);
                paint_slot_cards(hdc, layout, session, editor.hover.as_ref(), &fonts);
                let preview_item = match editor.hover.as_ref() {
                    Some(EditorAction::PickItem(id)) => Some(id.as_str()),
                    _ => session.focused_item_id(),
                };
                paint_stats(hdc, layout, session, preview_item, &fonts);
                paint_items(hdc, layout, session, editor.hover.as_ref(), &fonts);
                fill_rect(hdc, layout.hints, COLOR_PANEL_DARK);
                draw_text(
                    hdc,
                    &session.key_hints(),
                    layout.hints,
                    fonts.small,
                    COLOR_MUTED,
                    DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                );
            }
        }
    }

    unsafe fn paint_photo(
        hdc: *mut c_void,
        editor: &WinEditor,
        layout: &EditorLayout,
        fonts: &GdiFonts,
    ) {
        let session = &editor.session;
        let Some(photo_layout) = layout.photo.as_ref() else {
            return;
        };
        let (br, bg, bb) = session.photo.background.rgb();
        let background = rgb(br, bg, bb);
        let (hr, hg, hb) = session.photo.background.hint_rgb();
        let hint_color = rgb(hr, hg, hb);
        unsafe {
            fill_rect(hdc, photo_layout.canvas, background);
            let parts = session.preview_parts();
            let view = session.preview_bounds_for_parts(&parts);
            if let Some(view) = view {
                let projection =
                    crate::photo::photo_projection(view, photo_layout.canvas, &session.photo);
                paint_gun_view(
                    hdc,
                    photo_layout.canvas,
                    session,
                    Some(view),
                    &parts,
                    None,
                    None,
                    None,
                    fonts,
                    Some(projection),
                    true,
                );
            } else {
                draw_text(
                    hdc,
                    "No gun model box from the game yet",
                    Rect::new(
                        photo_layout.canvas.x + 20.0,
                        photo_layout.canvas.y + photo_layout.canvas.h / 2.0 - 14.0,
                        photo_layout.canvas.w - 40.0,
                        28.0,
                    ),
                    fonts.heading,
                    hint_color,
                    DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                );
            }
            draw_text(
                hdc,
                PHOTO_KEY_HINTS,
                photo_layout.hint,
                fonts.small,
                hint_color,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
            );
            if let Some(notice) = &session.photo.notice {
                draw_text(
                    hdc,
                    notice,
                    Rect::new(
                        photo_layout.hint.x,
                        photo_layout.hint.y - 22.0,
                        photo_layout.hint.w,
                        18.0,
                    ),
                    fonts.small,
                    hint_color,
                    DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                );
            }
        }
    }

    unsafe fn paint_preview(
        hdc: *mut c_void,
        layout: &EditorLayout,
        session: &EditorSession,
        fonts: &GdiFonts,
    ) {
        let parts = session.preview_parts();
        let view = session.preview_bounds_for_parts(&parts);
        let missing = crate::editor::missing_box_note_for_parts(&parts);
        let detail = match &missing {
            Some(note) => format!("{}  ·  {note}", session.selected_detail()),
            None => format!(
                "{}  ·  {}",
                session.selected_detail(),
                session.gun.source.label()
            ),
        };
        unsafe {
            paint_gun_view(
                hdc,
                layout.preview,
                session,
                view,
                &parts,
                Some(session.selected_slot()),
                missing.as_deref(),
                Some(&detail),
                fonts,
                None,
                false,
            )
        };
    }

    /// Draw one gun side view with its fitted parts. Used by the normal editor
    /// preview and by both compare panels, so both sides use the same model
    /// boxes, fit placement and drawing style.
    #[allow(clippy::too_many_arguments)]
    unsafe fn paint_gun_view(
        hdc: *mut c_void,
        rect: Rect,
        session: &EditorSession,
        view: Option<GunBounds>,
        parts: &[PreviewPart],
        selected_slot: Option<&str>,
        missing_note: Option<&str>,
        footer: Option<&str>,
        fonts: &GdiFonts,
        projection_override: Option<PreviewProjection>,
        clean: bool,
    ) {
        let Some(gun) = session.gun.bounds.filter(|bounds| bounds.is_sane()) else {
            let note = "No gun model box from the game yet";
            draw_text(
                hdc,
                note,
                Rect::new(
                    rect.x + 20.0,
                    rect.y + rect.h / 2.0 - 28.0,
                    rect.w - 40.0,
                    24.0,
                ),
                fonts.heading,
                COLOR_TEXT,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );
            draw_text(
                hdc,
                "Equip a gun so LookupModelByKey can give its real box, then open the editor again.",
                Rect::new(
                    rect.x + 30.0,
                    rect.y + rect.h / 2.0,
                    rect.w - 60.0,
                    44.0,
                ),
                fonts.body,
                COLOR_MUTED,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
            );
            return;
        };
        let view = view.unwrap_or(gun);
        let projection = projection_override.unwrap_or_else(|| PreviewProjection::new(view, rect));
        let gun_rect = projection.rect(gun.min, gun.max);
        if !clean {
            stroke_rect(hdc, gun_rect, COLOR_GUN_EDGE, 1);
        }
        if let Some(note) = missing_note {
            draw_text(
                hdc,
                note,
                Rect::new(
                    rect.x + 14.0,
                    rect.y + 8.0,
                    (rect.w - 210.0).max(60.0),
                    18.0,
                ),
                fonts.small,
                COLOR_WARN,
                DT_RIGHT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
            );
        }
        // Subtle baseline and frame marks keep the side view readable.
        if !clean {
            unsafe {
                line(
                    hdc,
                    gun_rect.x as i32,
                    (gun_rect.bottom() + 12.0) as i32,
                    gun_rect.right() as i32,
                    (gun_rect.bottom() + 12.0) as i32,
                    COLOR_BORDER,
                );
            }
        }
        // Gun silhouette inside the real gun box. The renderer is not
        // reachable from Mod Settings; this is the bounds-based side view.
        let x0 = gun.min[0];
        let y0 = gun.min[1];
        let lx = gun.length().max(0.001);
        let ly = gun.height().max(0.001);
        let px = |f: f32| projection.sx(x0 + lx * f);
        let py = |f: f32| projection.sy(y0 + ly * f);
        let body = [
            (0.20, 0.28),
            (0.57, 0.28),
            (0.60, 0.50),
            (0.57, 0.70),
            (0.26, 0.70),
            (0.20, 0.56),
        ];
        let body_points = body
            .map(|(fx, fy)| (px(fx).round() as i32, py(fy).round() as i32));
        unsafe {
            fill_polygon(hdc, &body_points, COLOR_GUN_BODY);
            // Stock and butt.
            let stock_points = [
                (0.02, 0.34),
                (0.21, 0.28),
                (0.21, 0.64),
                (0.05, 0.76),
                (0.00, 0.68),
            ]
            .map(|(fx, fy)| (px(fx).round() as i32, py(fy).round() as i32));
            fill_polygon(hdc, &stock_points, COLOR_GUN_DARK);
            // Barrel and handguard.
            let barrel = Rect::new(
                px(0.56),
                py(0.56),
                (px(0.94) - px(0.56)).abs(),
                (py(0.43) - py(0.56)).abs().max(3.0),
            );
            fill_round(hdc, barrel, COLOR_GUN_LIGHT, 3);
            let handguard = Rect::new(
                px(0.50),
                py(0.64),
                (px(0.79) - px(0.50)).abs(),
                (py(0.34) - py(0.64)).abs(),
            );
            fill_round(hdc, handguard, COLOR_GUN_DARK, 4);
            // Pistol grip and trigger guard.
            let grip_points = [
                (0.27, 0.31),
                (0.36, 0.31),
                (0.33, 0.03),
                (0.35, 0.00),
                (0.26, 0.02),
            ]
            .map(|(fx, fy)| (px(fx).round() as i32, py(fy).round() as i32));
            fill_polygon(hdc, &grip_points, COLOR_GUN_DARK);
            let trigger = Rect::new(
                px(0.37),
                py(0.28),
                (px(0.48) - px(0.37)).abs(),
                (py(0.17) - py(0.28)).abs().max(3.0),
            );
            fill_round(hdc, trigger, COLOR_GUN_DARK, 4);
            // Top rail and receiver edge.
            line(
                hdc,
                px(0.22) as i32,
                py(0.70) as i32,
                px(0.56) as i32,
                py(0.70) as i32,
                COLOR_GUN_EDGE,
            );
            line(
                hdc,
                px(0.22) as i32,
                py(0.56) as i32,
                px(0.56) as i32,
                py(0.56) as i32,
                COLOR_GUN_EDGE,
            );
        }
        // Fitted parts, drawn at their runtime placements inside the panel.
        // Every recipe model is drawn with the same local offset and fitted
        // bounds as the runtime spawn: what the editor shows is what spawns.
        for part in parts {
            let selected = selected_slot == Some(part.slot.as_str());
            if part.box_missing {
                let (mx, my) = projection.point(part.anchor);
                let color = if selected {
                    COLOR_SELECTED_PART
                } else {
                    COLOR_WARN
                };
                unsafe { paint_missing_marker(hdc, mx, my, color) };
                if selected {
                    draw_text(
                        hdc,
                        "NO BOX YET",
                        Rect::new(mx + 10.0, my - 8.0, 94.0, 16.0),
                        fonts.small,
                        color,
                        DT_LEFT | DT_VCENTER | DT_SINGLELINE,
                    );
                }
            } else if part.models.is_empty() {
                let rect = projection.rect(part.min, part.max);
                let fill = if selected {
                    COLOR_SELECTED_PART
                } else if part.uses_game_model() {
                    COLOR_PART
                } else {
                    COLOR_PART_DARK
                };
                unsafe {
                    paint_part_shape(hdc, rect, part.kind, fill);
                    if selected {
                        stroke_rect(
                            hdc,
                            Rect::new(
                                rect.x - 2.0,
                                rect.y - 2.0,
                                rect.w + 4.0,
                                rect.h.max(3.0) + 4.0,
                            ),
                            COLOR_BORDER_SELECTED,
                            1,
                        );
                    }
                }
            } else {
                for model in &part.models {
                    let rect = projection.rect(model.min, model.max);
                    let fill = if selected {
                        COLOR_SELECTED_PART
                    } else if model.tint != [1.0, 1.0, 1.0, 1.0] {
                        tint_color(model.tint)
                    } else if part.uses_game_model() {
                        COLOR_PART
                    } else {
                        COLOR_PART_DARK
                    };
                    unsafe {
                        paint_part_shape(hdc, rect, model.kind, fill);
                        if selected {
                            stroke_rect(
                                hdc,
                                Rect::new(
                                    rect.x - 2.0,
                                    rect.y - 2.0,
                                    rect.w + 4.0,
                                    rect.h.max(3.0) + 4.0,
                                ),
                                COLOR_BORDER_SELECTED,
                                1,
                            );
                        }
                    }
                }
            }
        }
        if let Some(detail) = footer {
            draw_text(
                hdc,
                detail,
                Rect::new(
                    rect.x + 14.0,
                    rect.bottom() - 30.0,
                    rect.w - 28.0,
                    22.0,
                ),
                fonts.small,
                COLOR_MUTED,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
            );
        }
    }

    unsafe fn paint_compare(
        hdc: *mut c_void,
        layout: &EditorLayout,
        session: &EditorSession,
        hover: Option<&EditorAction>,
        fonts: &GdiFonts,
    ) {
        let Some(compare) = &layout.compare else {
            return;
        };
        let left_source = session.compare_left;
        let right_source = session.compare_right;
        let rows = session.compare_stat_rows(left_source, right_source);
        let left_parts = session.compare_preview_parts(left_source);
        let right_parts = session.compare_preview_parts(right_source);
        let view = session.compare_preview_bounds_for_parts(&left_parts, &right_parts);
        let left_missing = crate::editor::missing_box_note_for_parts(&left_parts);
        let right_missing = crate::editor::missing_box_note_for_parts(&right_parts);
        unsafe {
            paint_compare_panel(
                hdc,
                &compare.left,
                left_source,
                session,
                view,
                &left_parts,
                left_missing.as_deref(),
                &rows,
                true,
                hover,
                fonts,
            );
            paint_compare_panel(
                hdc,
                &compare.right,
                right_source,
                session,
                view,
                &right_parts,
                right_missing.as_deref(),
                &rows,
                false,
                hover,
                fonts,
            );
            let stats = compare.left.stats;
            let row_h = ((stats.h - 8.0) / 5.0).max(10.0);
            let header_y = compare.left.source_buttons[0].1.y;
            draw_text(
                hdc,
                "CHANGE",
                Rect::new(compare.delta.x, header_y, compare.delta.w, 24.0),
                fonts.small,
                COLOR_MUTED,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );
            for (index, row) in rows.iter().enumerate() {
                let y = stats.y + 4.0 + index as f32 * row_h;
                let delta = row.delta_text();
                let (text, color) = if delta.is_empty() {
                    ("0.0".to_string(), COLOR_FAINT)
                } else if row.delta() > 0.0 {
                    (delta, COLOR_ACCENT)
                } else {
                    (delta, COLOR_WARN)
                };
                draw_text(
                    hdc,
                    &text,
                    Rect::new(compare.delta.x, y, compare.delta.w, row_h),
                    fonts.small,
                    color,
                    DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                );
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn paint_compare_panel(
        hdc: *mut c_void,
        panel: &ComparePanelLayout,
        source: CompareSource,
        session: &EditorSession,
        view: Option<GunBounds>,
        parts: &[PreviewPart],
        missing: Option<&str>,
        rows: &[CompareStatRow; 5],
        is_left: bool,
        hover: Option<&EditorAction>,
        fonts: &GdiFonts,
    ) {
        unsafe {
            fill_round(hdc, panel.rect, COLOR_PANEL_DARK, 4);
            stroke_rect(hdc, panel.rect, COLOR_BORDER, 1);
        }
        let side = if is_left {
            CompareSide::Left
        } else {
            CompareSide::Right
        };
        for (button_source, rect) in &panel.source_buttons {
            let selected = *button_source == source;
            let hovered = hover == Some(&EditorAction::CompareSource(side, *button_source));
            let bg = if selected {
                COLOR_CARD_SELECTED
            } else if hovered {
                COLOR_CARD_HOVER
            } else {
                COLOR_CARD
            };
            unsafe {
                fill_round(hdc, *rect, bg, 4);
                if selected {
                    stroke_rect(hdc, *rect, COLOR_BORDER_SELECTED, 1);
                }
            }
            draw_text(
                hdc,
                button_source.label(),
                *rect,
                fonts.small,
                if selected { COLOR_TEXT } else { COLOR_MUTED },
                DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
            );
        }
        unsafe {
            fill_round(hdc, panel.preview, COLOR_BG, 4);
            stroke_rect(hdc, panel.preview, COLOR_BORDER, 1);
            paint_gun_view(
                hdc,
                panel.preview,
                session,
                view,
                parts,
                None,
                missing,
                None,
                fonts,
                None,
                false,
            );
            fill_round(hdc, panel.stats, COLOR_PANEL, 4);
            stroke_rect(hdc, panel.stats, COLOR_BORDER, 1);
        }
        let row_h = ((panel.stats.h - 8.0) / 5.0).max(10.0);
        let label_w = (panel.stats.w * 0.20).clamp(52.0, 84.0);
        let value_w = 44.0;
        let bar_x = panel.stats.x + 8.0 + label_w + 4.0;
        let value_x = panel.stats.right() - 8.0 - value_w;
        let bar_w = (value_x - bar_x - 6.0).max(24.0);
        for (index, row) in rows.iter().enumerate() {
            let y = panel.stats.y + 4.0 + index as f32 * row_h;
            draw_text(
                hdc,
                &row.label.to_uppercase(),
                Rect::new(panel.stats.x + 8.0, y, label_w, row_h),
                fonts.small,
                COLOR_MUTED,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
            );
            let value = if is_left { row.left } else { row.right };
            if row.has_bar() {
                let bar_y = y + row_h / 2.0 - 3.0;
                unsafe {
                    fill_rect(hdc, Rect::new(bar_x, bar_y, bar_w, 6.0), COLOR_CARD);
                    let width = bar_w * (value / row.max).clamp(0.0, 1.0);
                    fill_rect(hdc, Rect::new(bar_x, bar_y, width, 6.0), COLOR_ACCENT);
                }
            }
            let text = if is_left {
                row.left_text()
            } else {
                row.right_text()
            };
            draw_text(
                hdc,
                &text,
                Rect::new(value_x, y, value_w, row_h),
                fonts.small,
                COLOR_TEXT,
                DT_RIGHT | DT_VCENTER | DT_SINGLELINE,
            );
        }
        unsafe {
            fill_round(hdc, panel.parts, COLOR_PANEL, 4);
            stroke_rect(hdc, panel.parts, COLOR_BORDER, 1);
        }
        draw_text(
            hdc,
            "FITTED PARTS",
            Rect::new(
                panel.parts.x + 8.0,
                panel.parts.y + 3.0,
                panel.parts.w - 16.0,
                12.0,
            ),
            fonts.small,
            COLOR_MUTED,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
        let names = session.compare_slot_names(source);
        let list_y = panel.parts.y + 16.0;
        let list_h = (panel.parts.bottom() - 4.0 - list_y).max(20.0);
        let slot_h = (list_h / names.len().max(1) as f32).clamp(10.0, 18.0);
        let slot_label_w = (panel.parts.w * 0.30).clamp(52.0, 92.0);
        for (index, (slot, name)) in names.iter().enumerate() {
            let y = list_y + index as f32 * slot_h;
            draw_text(
                hdc,
                &crate::editor::pretty_slot(slot).to_uppercase(),
                Rect::new(panel.parts.x + 8.0, y, slot_label_w, slot_h),
                fonts.small,
                COLOR_MUTED,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
            );
            let fitted = name != "Stock";
            draw_text(
                hdc,
                name,
                Rect::new(
                    panel.parts.x + 8.0 + slot_label_w + 4.0,
                    y,
                    panel.parts.w - slot_label_w - 20.0,
                    slot_h,
                ),
                fonts.small,
                if fitted { COLOR_TEXT } else { COLOR_FAINT },
                DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
            );
        }
    }

    fn tint_color(tint: [f32; 4]) -> COLORREF {
        let channel = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
        rgb(channel(tint[0]), channel(tint[1]), channel(tint[2]))
    }

    unsafe fn paint_part_shape(
        hdc: *mut c_void,
        rect: Rect,
        kind: crate::shape::ShapeKind,
        fill: COLORREF,
    ) {
        let r = Rect::new(
            rect.x.round(),
            rect.y.round(),
            rect.w.max(5.0).round(),
            rect.h.max(3.0).round(),
        );
        match kind {
            crate::shape::ShapeKind::Tube => unsafe {
                fill_round(hdc, r, fill, (r.h.min(r.w) * 0.7).clamp(3.0, 12.0) as i32);
                line(
                    hdc,
                    (r.x + 3.0) as i32,
                    (r.y + r.h / 2.0) as i32,
                    (r.right() - 3.0) as i32,
                    (r.y + r.h / 2.0) as i32,
                    COLOR_GUN_DARK,
                );
            },
            crate::shape::ShapeKind::Ring => unsafe {
                fill_round(hdc, r, fill, 4);
                let hole = r.inset((r.h * 0.28).clamp(1.5, 5.0));
                fill_round(hdc, hole, COLOR_PANEL_DARK, 3);
            },
            crate::shape::ShapeKind::Stick => unsafe {
                fill_round(hdc, r, fill, 2);
                line(
                    hdc,
                    (r.x + r.w / 2.0) as i32,
                    (r.y + 2.0) as i32,
                    (r.x + r.w / 2.0) as i32,
                    (r.bottom() - 2.0) as i32,
                    COLOR_PART_EDGE,
                );
            },
            crate::shape::ShapeKind::Block | crate::shape::ShapeKind::Box => unsafe {
                fill_round(hdc, r, fill, 3);
                let inset = Rect::new(
                    r.x + 2.0,
                    r.y + 2.0,
                    (r.w - 4.0).max(1.0),
                    (r.h - 4.0).max(1.0),
                );
                fill_round(hdc, inset, COLOR_PART_DARK, 2);
            },
        }
    }

    unsafe fn paint_slot_cards(
        hdc: *mut c_void,
        layout: &EditorLayout,
        session: &EditorSession,
        hover: Option<&EditorAction>,
        fonts: &GdiFonts,
    ) {
        for (index, rect) in &layout.slot_cards {
            let slot = crate::catalogue::SLOTS[*index];
            let selected = session.selected_slot == *index;
            let hovered = hover == Some(&EditorAction::SelectSlot(*index));
            let bg = if selected {
                COLOR_CARD_SELECTED
            } else if hovered {
                COLOR_CARD_HOVER
            } else {
                COLOR_CARD
            };
            unsafe {
                fill_round(hdc, *rect, bg, 4);
                if selected {
                    stroke_rect(hdc, *rect, COLOR_BORDER_SELECTED, 1);
                }
            }
            draw_text(
                hdc,
                &crate::editor::pretty_slot(slot).to_uppercase(),
                Rect::new(rect.x + 10.0, rect.y + 5.0, rect.w - 20.0, 14.0),
                fonts.label,
                if selected { COLOR_ACCENT } else { COLOR_MUTED },
                DT_LEFT | DT_VCENTER | DT_SINGLELINE,
            );
            let supported = session.gun_supports_slot(slot);
            let current = if supported {
                session
                    .selected_item_id(slot)
                    .map(crate::editor::pretty_item_name)
                    .unwrap_or("Stock")
            } else {
                "Not fitted"
            };
            let current_h = (rect.h - 22.0).clamp(12.0, 22.0);
            draw_text(
                hdc,
                current,
                Rect::new(rect.x + 10.0, rect.y + 20.0, rect.w - 20.0, current_h),
                fonts.body,
                if supported { COLOR_TEXT } else { COLOR_FAINT },
                DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
            );
            if rect.h < 46.0 {
                continue;
            }
            if !supported {
                let note = if session.gun.detected {
                    format!("Not on {}", session.gun_fit_label())
                } else {
                    "No gun detected".to_string()
                };
                draw_text(
                    hdc,
                    &note,
                    Rect::new(rect.x + 10.0, rect.y + 34.0, rect.w - 20.0, 12.0),
                    fonts.small,
                    COLOR_FAINT,
                    DT_LEFT | DT_VCENTER | DT_SINGLELINE,
                );
            } else if let Some(id) = session.selected_item_id(slot) {
                if let Some(item) = crate::config::item_by_id(id) {
                    if item.price > 0 {
                        let price_w = (rect.w - 20.0).clamp(16.0, 56.0);
                        let price_right = rect.right() - 10.0;
                        draw_text(
                            hdc,
                            &format!("{}", item.price),
                            Rect::new(price_right - price_w, rect.y + 5.0, price_w, 14.0),
                            fonts.small,
                            COLOR_ACCENT,
                            DT_RIGHT | DT_VCENTER | DT_SINGLELINE,
                        );
                    }
                }
            }
        }
    }

    unsafe fn paint_stats(
        hdc: *mut c_void,
        layout: &EditorLayout,
        session: &EditorSession,
        preview_item: Option<&str>,
        fonts: &GdiFonts,
    ) {
        unsafe {
            fill_round(hdc, layout.stats, COLOR_PANEL_DARK, 4);
            stroke_rect(hdc, layout.stats, COLOR_BORDER, 1);
            fill_round(hdc, layout.price, COLOR_PANEL, 4);
            stroke_rect(hdc, layout.price, COLOR_BORDER, 1);
        }
        let cells_w = (layout.price.x - layout.stats.x - 18.0).max(240.0);
        let rows = session.stat_rows(preview_item);
        for (index, row) in rows.iter().enumerate() {
            let x = layout.stats.x + 10.0;
            let y = layout.stats.y + 6.0 + index as f32 * 18.0;
            draw_text(
                hdc,
                &row.label.to_uppercase(),
                Rect::new(x, y, 84.0, 14.0),
                fonts.small,
                COLOR_MUTED,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
            );
            let bar_x = x + 86.0;
            let value_x = layout.price.x - 94.0;
            let bar_w = (value_x - bar_x - 8.0).max(60.0);
            if row.has_bar() {
                unsafe {
                    fill_rect(hdc, Rect::new(bar_x, y + 5.0, bar_w, 6.0), COLOR_CARD);
                }
                let current_w = bar_w * (row.current / row.max).clamp(0.0, 1.0);
                let preview_w = bar_w * (row.preview / row.max).clamp(0.0, 1.0);
                unsafe {
                    fill_rect(hdc, Rect::new(bar_x, y + 5.0, current_w, 6.0), COLOR_ACCENT);
                    if row.preview > row.current + 0.05 {
                        fill_rect(
                            hdc,
                            Rect::new(bar_x + current_w, y + 5.0, (preview_w - current_w).max(0.0), 6.0),
                            COLOR_BORDER_SELECTED,
                        );
                    } else if row.preview < row.current - 0.05 {
                        fill_rect(
                            hdc,
                            Rect::new(bar_x + preview_w, y + 5.0, (current_w - preview_w).max(0.0), 6.0),
                            COLOR_WARN,
                        );
                    }
                }
            }
            draw_text(
                hdc,
                &row.value_text(),
                Rect::new(value_x, y, 44.0, 14.0),
                fonts.small,
                COLOR_TEXT,
                DT_RIGHT | DT_VCENTER | DT_SINGLELINE,
            );
            let delta = row.delta_text();
            if !delta.is_empty() {
                draw_text(
                    hdc,
                    &delta,
                    Rect::new(value_x + 48.0, y, cells_w - (value_x - x) - 48.0, 14.0),
                    fonts.small,
                    if row.delta() > 0.0 {
                        COLOR_ACCENT
                    } else {
                        COLOR_WARN
                    },
                    DT_RIGHT | DT_VCENTER | DT_SINGLELINE,
                );
            }
        }
        let plan = session.plan();
        draw_text(
            hdc,
            "PRICE",
            Rect::new(
                layout.price.x + 10.0,
                layout.price.y + 4.0,
                layout.price.w - 20.0,
                12.0,
            ),
            fonts.small,
            COLOR_MUTED,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
        draw_text(
            hdc,
            &format!("{}", plan.price),
            Rect::new(
                layout.price.x + 10.0,
                layout.price.y + 15.0,
                layout.price.w - 20.0,
                30.0,
            ),
            fonts.price,
            COLOR_ACCENT,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
        if let Some(rounds) = plan.rounds {
            draw_text(
                hdc,
                &format!("{} rounds", rounds),
                Rect::new(
                    layout.price.x + 10.0,
                    layout.price.y + layout.price.h - 20.0,
                    layout.price.w - 20.0,
                    18.0,
                ),
                fonts.small,
                COLOR_MUTED,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE,
            );
        }
    }

    unsafe fn paint_items(
        hdc: *mut c_void,
        layout: &EditorLayout,
        session: &EditorSession,
        hover: Option<&EditorAction>,
        fonts: &GdiFonts,
    ) {
        unsafe {
            fill_round(hdc, layout.items_panel, COLOR_PANEL_DARK, 4);
            stroke_rect(hdc, layout.items_panel, COLOR_BORDER, 1);
        }
        let slot = session.selected_slot();
        draw_text(
            hdc,
            &format!(
                "{}  ·  PICK A PART",
                crate::editor::pretty_slot(slot).to_uppercase()
            ),
            Rect::new(
                layout.items_panel.x + 10.0,
                layout.items_panel.y + 6.0,
                layout.items_panel.w - 20.0,
                16.0,
            ),
            fonts.label,
            COLOR_ACCENT,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );
        let selected_name = if session.gun.detected && session.gun_allowed && session.gun_supports_slot(slot) {
            session
                .selected_item_id(slot)
                .map(crate::editor::pretty_item_name)
                .unwrap_or("Stock")
        } else {
            "none"
        };
        draw_text(
            hdc,
            &format!("Fitted: {selected_name}"),
            Rect::new(
                layout.items_panel.x + 10.0,
                layout.items_panel.y + 23.0,
                layout.items_panel.w - 20.0,
                14.0,
            ),
            fonts.small,
            COLOR_TEXT,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );
        if let Some(notice) = &session.notice {
            let color = if notice.starts_with("Saved")
                || notice.starts_with("Fitted")
                || notice.starts_with("Removed")
            {
                COLOR_MUTED
            } else {
                COLOR_WARN
            };
            draw_text(
                hdc,
                notice,
                Rect::new(
                    layout.items_panel.x + 10.0,
                    layout.items_panel.y + 37.0,
                    layout.items_panel.w - 20.0,
                    12.0,
                ),
                fonts.small,
                color,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
            );
        }
        for (id, rect) in &layout.item_cards {
            let Some(item) = crate::config::item_by_id(id) else {
                continue;
            };
            let blocked = session.item_blocked(id);
            let usable = blocked.is_none();
            let selected = usable && session.item_selected(id);
            let focused = usable && session.item_focused(id);
            let hovered = usable && hover == Some(&EditorAction::PickItem(id.clone()));
            let bg = if !usable {
                COLOR_PANEL
            } else if selected {
                COLOR_CARD_SELECTED
            } else if focused || hovered {
                COLOR_CARD_HOVER
            } else {
                COLOR_CARD
            };
            unsafe {
                fill_round(hdc, *rect, bg, 4);
                if usable && focused {
                    stroke_rect(hdc, *rect, COLOR_ACCENT, 1);
                } else if selected {
                    stroke_rect(hdc, *rect, COLOR_BORDER_SELECTED, 1);
                }
            }
            let text_color = if !usable {
                COLOR_MUTED
            } else if selected || focused {
                COLOR_TEXT
            } else {
                COLOR_MUTED
            };
            let compact = rect.h < 26.0;
            let name_h = if compact {
                (rect.h - 4.0).clamp(8.0, 14.0)
            } else {
                (rect.h * 0.42).clamp(11.0, 16.0)
            };
            let price_w = (rect.w * 0.34).clamp(18.0, 54.0);
            draw_text(
                hdc,
                crate::editor::pretty_item_name(item.id),
                Rect::new(
                    rect.x + 8.0,
                    rect.y + 4.0,
                    (rect.w - price_w - 14.0).max(8.0),
                    name_h,
                ),
                fonts.body,
                text_color,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
            );
            draw_text(
                hdc,
                &if item.price > 0 {
                    format!("{}", item.price)
                } else {
                    "Stock".to_string()
                },
                Rect::new(rect.right() - price_w - 8.0, rect.y + 4.0, price_w, name_h),
                fonts.small,
                if !usable {
                    COLOR_FAINT
                } else {
                    COLOR_ACCENT
                },
                DT_RIGHT | DT_VCENTER | DT_SINGLELINE,
            );
            if compact {
                continue;
            }
            let sub_y = rect.y + 4.0 + name_h;
            let sub_h = (rect.h - name_h - 7.0).max(10.0);
            let sub = match &blocked {
                Some(why) => why.clone(),
                None => session.item_effect_summary(item),
            };
            draw_text(
                hdc,
                &sub,
                Rect::new(rect.x + 8.0, sub_y, rect.w - 16.0, sub_h),
                fonts.small,
                if blocked.is_some() {
                    COLOR_WARN
                } else {
                    COLOR_MUTED
                },
                DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
            );
        }
    }
}
