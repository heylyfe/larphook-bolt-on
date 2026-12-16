// SPDX-License-Identifier: GPL-3.0-or-later
//! The Windows panel for the in-mod attachment editor. It is a dark, topmost
//! GDI window owned by the plugin worker thread. The game renderer is not
//! reachable from BBC-mods' Mod Settings screen, so the centre gun is a side
//! view drawn from the real gun model's bounds (`LookupModelByKey`) and the
//! fitted parts use the runtime's own placement and model binding.
//!
//! Non-Windows builds keep a stub so the pure editor state is still testable.

use crate::editor::EditorSession;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EditorPump {
    /// Config file change summary for the runtime to log and reload.
    pub changed: Option<String>,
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

#[cfg(windows)]
pub use windows_impl::{close, open, pump};

#[cfg(windows)]
mod windows_impl {
    use super::*;
    use crate::editor::{EditorAction, EditorLayout, Rect};
    use std::cell::Cell;
    use std::ffi::c_void;
    use std::ptr;

    use windows_sys::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
    use windows_sys::Win32::Graphics::Gdi::{
        BeginPaint, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreateFontW,
        CreatePen, CreateSolidBrush, DeleteDC, DeleteObject, DrawTextW, EndPaint,
        GetStockObject, InvalidateRect, LineTo, MoveToEx, Polygon, Rectangle, RoundRect,
        SelectObject, SetBkMode, SetTextColor, UpdateWindow, PAINTSTRUCT, PS_SOLID, SRCCOPY,
        TRANSPARENT,
    };
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetClientRect,
        GetSystemMetrics, LoadCursorW, PeekMessageW, RegisterClassExW, SetCursor,
        SetForegroundWindow, SetWindowPos, ShowWindow, TranslateMessage, HWND_TOPMOST,
        IDC_ARROW, MSG, PM_REMOVE, SM_CXSCREEN, SM_CYSCREEN, SWP_SHOWWINDOW, WM_CLOSE,
        WM_DESTROY, WM_ERASEBKGND, WM_KEYDOWN, WM_LBUTTONDOWN, WM_MOUSEMOVE, WM_PAINT,
        WM_SETCURSOR, WNDCLASSEXW, WS_EX_TOPMOST, WS_POPUP, WS_VISIBLE,
    };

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
    }

    struct WinEditor {
        hwnd: HWND,
        session: EditorSession,
        hover: Option<EditorAction>,
        changed: Option<String>,
        closed: bool,
        width: i32,
        height: i32,
    }

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn class_name() -> Vec<u16> {
        wide("BoltOnAttachmentEditor")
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
        // SAFETY: `raw` is a live Box owned by this worker thread until pump
        // frees it after WM_DESTROY.
        let editor = unsafe { &mut *raw };
        match msg {
            WM_PAINT => {
                unsafe { paint_window(editor) };
                0
            }
            WM_ERASEBKGND => 1,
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
            WM_MOUSEMOVE => {
                let x = (lparam & 0xFFFF) as i16 as i32;
                let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
                let layout = EditorLayout::compute(
                    editor.width as f32,
                    editor.height as f32,
                    &editor.session,
                );
                let hover = layout.hit_test(x as f32, y as f32);
                if hover != editor.hover {
                    editor.hover = hover;
                    unsafe { InvalidateRect(hwnd, ptr::null(), 0) };
                }
                0
            }
            WM_LBUTTONDOWN => {
                let x = (lparam & 0xFFFF) as i16 as i32;
                let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
                let layout = EditorLayout::compute(
                    editor.width as f32,
                    editor.height as f32,
                    &editor.session,
                );
                if let Some(action) = layout.hit_test(x as f32, y as f32) {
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
                    }
                }
                0
            }
            WM_KEYDOWN => {
                let key = wparam as u32;
                match key {
                    0x1B => unsafe {
                        DestroyWindow(hwnd);
                    },
                    0x09 | 0x27 | 0x28 => {
                        let next = (editor.session.selected_slot + 1) % 9;
                        editor.session.select_slot(next);
                        editor.hover = None;
                        unsafe { InvalidateRect(hwnd, ptr::null(), 0) };
                    }
                    0x25 | 0x26 => {
                        let prev = (editor.session.selected_slot + 8) % 9;
                        editor.session.select_slot(prev);
                        editor.hover = None;
                        unsafe { InvalidateRect(hwnd, ptr::null(), 0) };
                    }
                    0x31..=0x39 => {
                        editor.session.select_slot((key - b'1' as u32) as usize);
                        editor.hover = None;
                        unsafe { InvalidateRect(hwnd, ptr::null(), 0) };
                    }
                    _ => {}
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
                editor.closed = true;
                editor.hwnd = ptr::null_mut();
                0
            }
            _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
        }
    }

    pub fn open(session: EditorSession) -> Result<(), String> {
        if !ACTIVE.with(|cell| cell.get()).is_null() {
            return Err("the attachment editor is already open".to_string());
        }
        let screen_w = unsafe { GetSystemMetrics(SM_CXSCREEN) }.max(800);
        let screen_h = unsafe { GetSystemMetrics(SM_CYSCREEN) }.max(600);
        let width = (screen_w - 80).clamp(900, 1240).min(screen_w);
        let height = (screen_h - 80).clamp(660, 840).min(screen_h);
        let x = ((screen_w - width) / 2).max(0);
        let y = ((screen_h - height) / 2).max(0);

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
        let atom = unsafe { RegisterClassExW(&wnd_class) };
        if atom == 0 {
            // The class may already be registered from an earlier open; keep
            // going and let CreateWindowExW tell us if it is truly missing.
        }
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
            return Err("CreateWindowExW failed for the editor panel".to_string());
        }
        let editor = Box::new(WinEditor {
            hwnd,
            session,
            hover: None,
            changed: None,
            closed: false,
            width,
            height,
        });
        let raw = Box::into_raw(editor);
        ACTIVE.with(|cell| cell.set(raw));
        unsafe {
            SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                x,
                y,
                width,
                height,
                SWP_SHOWWINDOW,
            );
            ShowWindow(hwnd, 5);
            SetForegroundWindow(hwnd);
            UpdateWindow(hwnd);
            InvalidateRect(hwnd, ptr::null(), 0);
        }
        Ok(())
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
            let has = unsafe {
                PeekMessageW(&mut msg, ptr::null_mut(), 0, 0, PM_REMOVE)
            };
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
                closed: false,
            };
        }
        let changed = editor.changed.take();
        ACTIVE.with(|cell| cell.set(ptr::null_mut()));
        let boxed = unsafe { Box::from_raw(raw) };
        drop(boxed);
        EditorPump {
            changed,
            closed: true,
        }
    }

    unsafe fn paint_window(editor: &mut WinEditor) {
        let mut ps = PAINTSTRUCT::default();
        let hdc = unsafe { BeginPaint(editor.hwnd, &mut ps) };
        if hdc.is_null() {
            return;
        }
        let mut rc = RECT::default();
        unsafe { GetClientRect(editor.hwnd, &mut rc) };
        let width = (rc.right - rc.left).max(1);
        let height = (rc.bottom - rc.top).max(1);
        editor.width = width;
        editor.height = height;
        let mem = unsafe { CreateCompatibleDC(hdc) };
        let bitmap = unsafe { CreateCompatibleBitmap(hdc, width, height) };
        let old = unsafe { SelectObject(mem, bitmap) };
        paint_editor(mem, width, height, editor);
        unsafe {
            BitBlt(hdc, 0, 0, width, height, mem, 0, 0, SRCCOPY);
            SelectObject(mem, old);
            DeleteObject(bitmap);
            DeleteDC(mem);
            EndPaint(editor.hwnd, &ps);
        }
    }

    struct GdiFonts {
        small: *mut c_void,
        body: *mut c_void,
        label: *mut c_void,
        heading: *mut c_void,
        price: *mut c_void,
    }

    impl GdiFonts {
        unsafe fn new() -> Self {
            let face: Vec<u16> = "Segoe UI".encode_utf16().chain(std::iter::once(0)).collect();
            let make = |height: i32, weight: u32| unsafe {
                CreateFontW(
                    -height,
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
                    face.as_ptr(),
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
        let brush = unsafe { CreateSolidBrush(color) };
        let pen = unsafe { CreatePen(PS_SOLID, 1, color) };
        let (l, t, r, b) = rect_i(rect);
        let old_brush = unsafe { SelectObject(hdc, brush) };
        let old_pen = unsafe { SelectObject(hdc, pen) };
        unsafe {
            Rectangle(hdc, l, t, r, b);
            SelectObject(hdc, old_brush);
            SelectObject(hdc, old_pen);
            DeleteObject(brush);
            DeleteObject(pen);
        }
    }

    unsafe fn stroke_rect(hdc: *mut c_void, rect: Rect, color: COLORREF, width: i32) {
        // A hollow outline: NULL_BRUSH keeps the filled background/part intact.
        let brush = unsafe { GetStockObject(5) };
        let pen = unsafe { CreatePen(PS_SOLID, width, color) };
        let (l, t, r, b) = rect_i(rect);
        let old_brush = unsafe { SelectObject(hdc, brush) };
        let old_pen = unsafe { SelectObject(hdc, pen) };
        unsafe {
            Rectangle(hdc, l, t, r, b);
            SelectObject(hdc, old_brush);
            SelectObject(hdc, old_pen);
            DeleteObject(pen);
        }
    }

    unsafe fn fill_round(hdc: *mut c_void, rect: Rect, color: COLORREF, radius: i32) {
        let brush = unsafe { CreateSolidBrush(color) };
        let pen = unsafe { CreatePen(PS_SOLID, 1, color) };
        let (l, t, r, b) = rect_i(rect);
        let old_brush = unsafe { SelectObject(hdc, brush) };
        let old_pen = unsafe { SelectObject(hdc, pen) };
        unsafe {
            RoundRect(hdc, l, t, r, b, radius, radius);
            SelectObject(hdc, old_brush);
            SelectObject(hdc, old_pen);
            DeleteObject(brush);
            DeleteObject(pen);
        }
    }

    unsafe fn fill_polygon(hdc: *mut c_void, points: &[(i32, i32)], color: COLORREF) {
        if points.len() < 3 {
            return;
        }
        let mapped: Vec<windows_sys::Win32::Foundation::POINT> = points
            .iter()
            .map(|(x, y)| windows_sys::Win32::Foundation::POINT { x: *x, y: *y })
            .collect();
        let brush = unsafe { CreateSolidBrush(color) };
        let pen = unsafe { CreatePen(PS_SOLID, 1, color) };
        let old_brush = unsafe { SelectObject(hdc, brush) };
        let old_pen = unsafe { SelectObject(hdc, pen) };
        unsafe {
            Polygon(hdc, mapped.as_ptr(), mapped.len() as i32);
            SelectObject(hdc, old_brush);
            SelectObject(hdc, old_pen);
            DeleteObject(brush);
            DeleteObject(pen);
        }
    }

    unsafe fn line(hdc: *mut c_void, x1: i32, y1: i32, x2: i32, y2: i32, color: COLORREF) {
        let pen = unsafe { CreatePen(PS_SOLID, 1, color) };
        let old = unsafe { SelectObject(hdc, pen) };
        unsafe {
            MoveToEx(hdc, x1, y1, ptr::null_mut());
            LineTo(hdc, x2, y2);
            SelectObject(hdc, old);
            DeleteObject(pen);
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
        if text.is_empty() {
            return;
        }
        let data: Vec<u16> = text.encode_utf16().collect();
        let mut rc = RECT {
            left: rect.x.round() as i32,
            top: rect.y.round() as i32,
            right: (rect.x + rect.w).round() as i32,
            bottom: (rect.y + rect.h).round() as i32,
        };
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
            SelectObject(hdc, old);
        }
    }

    struct Projection {
        scale: f32,
        origin_x: f32,
        origin_y: f32,
        center_x: f32,
        center_y: f32,
    }

    impl Projection {
        fn new(view: gun_bounds::Bounds, preview: Rect) -> Self {
            let pad = 30.0f32;
            let avail_w = (preview.w - pad * 2.0).max(20.0);
            let avail_h = (preview.h - pad * 2.0 - 28.0).max(20.0);
            let span_x = (view.max[0] - view.min[0]).abs().max(0.001);
            let span_y = (view.max[1] - view.min[1]).abs().max(0.001);
            let scale = (avail_w / span_x).min(avail_h / span_y).max(0.0001);
            Self {
                scale,
                origin_x: preview.x + preview.w / 2.0,
                origin_y: preview.y + 28.0 + (preview.h - 28.0) / 2.0,
                center_x: (view.min[0] + view.max[0]) / 2.0,
                center_y: (view.min[1] + view.max[1]) / 2.0,
            }
        }

        fn sx(&self, x: f32) -> f32 {
            self.origin_x + (x - self.center_x) * self.scale
        }

        fn sy(&self, y: f32) -> f32 {
            self.origin_y - (y - self.center_y) * self.scale
        }

        fn rect(&self, min: [f32; 3], max: [f32; 3]) -> Rect {
            let x1 = self.sx(min[0].min(max[0]));
            let x2 = self.sx(min[0].max(max[0]));
            let y1 = self.sy(min[1].min(max[1]));
            let y2 = self.sy(min[1].max(max[1]));
            Rect::new(x1.min(x2), y1.min(y2), (x2 - x1).abs(), (y2 - y1).abs())
        }
    }

    mod gun_bounds {
        #[derive(Clone, Copy)]
        pub struct Bounds {
            pub min: [f32; 3],
            pub max: [f32; 3],
        }
    }

    unsafe fn paint_editor(hdc: *mut c_void, width: i32, height: i32, editor: &WinEditor) {
        let fonts = unsafe { GdiFonts::new() };
        let session = &editor.session;
        let layout = EditorLayout::compute(width as f32, height as f32, session);
        unsafe {
            fill_rect(hdc, Rect::new(0.0, 0.0, width as f32, height as f32), COLOR_BG);
            fill_rect(hdc, layout.header, COLOR_PANEL_DARK);
            line(
                hdc,
                0,
                layout.header.bottom() as i32,
                width,
                layout.header.bottom() as i32,
                COLOR_BORDER,
            );

            // Header: brand, gun name, model key, close button.
            draw_text(
                hdc,
                "BOLT-ON  /  ATTACHMENTS",
                Rect::new(layout.header.x + 12.0, layout.header.y + 8.0, 230.0, 26.0),
                fonts.label,
                COLOR_ACCENT,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE,
            );
            let gun_line = format!(
                "{}  ·  {}  ·  {}{}",
                session.gun.name,
                session.gun.family,
                session.gun.source.label(),
                session
                    .gun
                    .model_key
                    .map(|key| format!("  ·  0x{key:016X}"))
                    .unwrap_or_default()
            );
            draw_text(
                hdc,
                &gun_line,
                Rect::new(
                    layout.header.x + 250.0,
                    layout.header.y + 6.0,
                    (layout.close.x - layout.header.x - 262.0).max(80.0),
                    30.0,
                ),
                fonts.body,
                COLOR_MUTED,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
            );
            let close_hover = editor.hover == Some(EditorAction::Close);
            fill_round(
                hdc,
                layout.close,
                if close_hover { COLOR_CARD_HOVER } else { COLOR_CARD },
                4,
            );
            draw_text(
                hdc,
                "Esc  Close",
                layout.close,
                fonts.small,
                COLOR_TEXT,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );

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
            paint_preview(hdc, &layout, session, &fonts);
            paint_slot_cards(hdc, &layout, session, editor.hover.as_ref(), &fonts);
            paint_stats(hdc, &layout, session, &fonts);
            paint_items(hdc, &layout, session, editor.hover.as_ref(), &fonts);
        }
        unsafe { fonts.delete() };
    }

    unsafe fn paint_preview(
        hdc: *mut c_void,
        layout: &EditorLayout,
        session: &EditorSession,
        fonts: &GdiFonts,
    ) {
        let Some(gun) = session.gun.bounds.filter(|bounds| bounds.is_sane()) else {
            let note = "No gun model box from the game yet";
            draw_text(
                hdc,
                note,
                Rect::new(
                    layout.preview.x + 20.0,
                    layout.preview.y + layout.preview.h / 2.0 - 28.0,
                    layout.preview.w - 40.0,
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
                    layout.preview.x + 30.0,
                    layout.preview.y + layout.preview.h / 2.0,
                    layout.preview.w - 60.0,
                    44.0,
                ),
                fonts.body,
                COLOR_MUTED,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
            );
            return;
        };
        let view = session.preview_bounds().unwrap_or(gun);
        let projection = Projection::new(
            gun_bounds::Bounds {
                min: view.min,
                max: view.max,
            },
            layout.preview,
        );
        let gun_rect = projection.rect(gun.min, gun.max);
        // Subtle baseline and frame marks keep the side view readable.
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
        let body_points: Vec<(i32, i32)> = body
            .iter()
            .map(|(fx, fy)| (px(*fx).round() as i32, py(*fy).round() as i32))
            .collect();
        unsafe {
            fill_polygon(hdc, &body_points, COLOR_GUN_BODY);
            // Stock and butt.
            let stock_points: Vec<(i32, i32)> = [
                (0.02, 0.34),
                (0.21, 0.28),
                (0.21, 0.64),
                (0.05, 0.76),
                (0.00, 0.68),
            ]
            .iter()
            .map(|(fx, fy)| (px(*fx).round() as i32, py(*fy).round() as i32))
            .collect();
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
            let grip_points: Vec<(i32, i32)> = [
                (0.27, 0.31),
                (0.36, 0.31),
                (0.33, 0.03),
                (0.35, 0.00),
                (0.26, 0.02),
            ]
            .iter()
            .map(|(fx, fy)| (px(*fx).round() as i32, py(*fy).round() as i32))
            .collect();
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
        let selected_slot = session.selected_slot();
        // Fitted parts, drawn at their runtime placements inside the panel.
        // Every recipe model is drawn with the same local offset and fitted
        // bounds as the runtime spawn: what the editor shows is what spawns.
        for part in session.preview_parts() {
            let selected = part.slot == selected_slot;
            if part.models.is_empty() {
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
                            Rect::new(rect.x - 2.0, rect.y - 2.0, rect.w + 4.0, rect.h.max(3.0) + 4.0),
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
                                Rect::new(rect.x - 2.0, rect.y - 2.0, rect.w + 4.0, rect.h.max(3.0) + 4.0),
                                COLOR_BORDER_SELECTED,
                                1,
                            );
                        }
                    }
                }
            }
        }
        // Preview footer: real model binding or code shape, and the renderer
        // limit stated plainly.
        let detail = format!("{}  ·  {}", session.selected_detail(), session.gun.source.label());
        draw_text(
            hdc,
            &detail,
            Rect::new(
                layout.preview.x + 14.0,
                layout.preview.bottom() - 30.0,
                layout.preview.w - 28.0,
                22.0,
            ),
            fonts.small,
            COLOR_MUTED,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );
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
                let inset = Rect::new(r.x + 2.0, r.y + 2.0, (r.w - 4.0).max(1.0), (r.h - 4.0).max(1.0));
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
            let current = session
                .selected_item_id(slot)
                .map(crate::editor::pretty_item_name)
                .unwrap_or("Stock");
            draw_text(
                hdc,
                current,
                Rect::new(rect.x + 10.0, rect.y + 20.0, rect.w - 20.0, 22.0),
                fonts.body,
                COLOR_TEXT,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
            );
            if !crate::config::family_allows(slot, &session.config.family) {
                draw_text(
                    hdc,
                    &format!("Not on {}", session.config.family),
                    Rect::new(rect.x + 10.0, rect.y + 34.0, rect.w - 20.0, 12.0),
                    fonts.small,
                    COLOR_FAINT,
                    DT_LEFT | DT_VCENTER | DT_SINGLELINE,
                );
            } else if let Some(id) = session.selected_item_id(slot) {
                if let Some(item) = crate::config::item_by_id(id) {
                    if item.price > 0 {
                        draw_text(
                            hdc,
                            &format!("{}", item.price),
                            Rect::new(rect.right() - 66.0, rect.y + 5.0, 56.0, 14.0),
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
        fonts: &GdiFonts,
    ) {
        unsafe {
            fill_round(hdc, layout.stats, COLOR_PANEL_DARK, 4);
            stroke_rect(hdc, layout.stats, COLOR_BORDER, 1);
            fill_round(hdc, layout.price, COLOR_PANEL, 4);
            stroke_rect(hdc, layout.price, COLOR_BORDER, 1);
        }
        let cells_w = (layout.price.x - layout.stats.x - 12.0).max(200.0);
        let cell_w = cells_w / 6.0;
        for index in 0..12 {
            let col = index % 6;
            let row = index / 6;
            let x = layout.stats.x + 10.0 + col as f32 * cell_w;
            let y = layout.stats.y + 8.0 + row as f32 * 28.0;
            draw_text(
                hdc,
                &crate::editor::STAT_LABELS[index].to_uppercase(),
                Rect::new(x, y, cell_w - 6.0, 12.0),
                fonts.small,
                COLOR_MUTED,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
            );
            let value = session.stat_value_text(index);
            draw_text(
                hdc,
                &value,
                Rect::new(x, y + 11.0, cell_w - 6.0, 17.0),
                fonts.body,
                COLOR_TEXT,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE,
            );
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
                layout.items_panel.x + 12.0,
                layout.items_panel.y + 8.0,
                260.0,
                18.0,
            ),
            fonts.label,
            COLOR_ACCENT,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
        let selected_name = session
            .selected_item_id(slot)
            .map(crate::editor::pretty_item_name)
            .unwrap_or("Stock");
        draw_text(
            hdc,
            &format!("Fitted: {selected_name}"),
            Rect::new(
                layout.items_panel.x + 276.0,
                layout.items_panel.y + 8.0,
                240.0,
                18.0,
            ),
            fonts.body,
            COLOR_TEXT,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );
        if let Some(notice) = &session.notice {
            let color = if notice.starts_with("Saved") || notice.starts_with("Fitted") {
                COLOR_MUTED
            } else {
                COLOR_WARN
            };
            draw_text(
                hdc,
                notice,
                Rect::new(
                    layout.items_panel.x + 530.0,
                    layout.items_panel.y + 8.0,
                    layout.items_panel.w - 542.0,
                    18.0,
                ),
                fonts.small,
                color,
                DT_RIGHT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
            );
        }
        for (id, rect) in &layout.item_cards {
            let Some(item) = crate::config::item_by_id(id) else {
                continue;
            };
            let selected = session.item_selected(id);
            let hovered = hover == Some(&EditorAction::PickItem(id.clone()));
            let blocked = session.item_blocked(id);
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
            let text_color = if blocked.is_some() {
                COLOR_FAINT
            } else if selected {
                COLOR_TEXT
            } else {
                COLOR_MUTED
            };
            draw_text(
                hdc,
                crate::editor::pretty_item_name(item.id),
                Rect::new(rect.x + 8.0, rect.y + 5.0, rect.w - 66.0, 16.0),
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
                Rect::new(rect.right() - 62.0, rect.y + 5.0, 54.0, 16.0),
                fonts.small,
                if blocked.is_some() { COLOR_FAINT } else { COLOR_ACCENT },
                DT_RIGHT | DT_VCENTER | DT_SINGLELINE,
            );
            let sub = match &blocked {
                Some(why) => why.clone(),
                None => crate::editor::item_effect_summary(item),
            };
            draw_text(
                hdc,
                &sub,
                Rect::new(rect.x + 8.0, rect.y + 23.0, rect.w - 16.0, 22.0),
                fonts.small,
                if blocked.is_some() { COLOR_WARN } else { COLOR_MUTED },
                DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
            );
        }
    }

}
