// SPDX-License-Identifier: GPL-3.0-or-later
//! BBC-mods C-ABI plugin SDK bridge.
//!
//! The universal BBC-mods loader (`bin\xinput1_4.dll`) loads `bbc_mods.dll`
//! first, then every `*.dll` from `<Larp>\mods` and `<Larp>\bin\mods` and
//! calls each plugin's `bbc_mod_init(base, tls_index)`. `bbc_mods.dll`
//! exports the version 1 SDK used here:
//! `bbc_sdk_version`, `bbc_sdk_log`, `bbc_sdk_register_switch`,
//! `bbc_sdk_register_choice` and `bbc_sdk_detour`.
//!
//! Credit: BBC-mods by fxceless, GPL-3.0-or-later,
//! https://github.com/fxceless/bbc-mods

use std::ffi::{CString, c_char, c_void};
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::host::LogLevel;

pub type CValuesPush = extern "C" fn(ctx: *mut c_void, ptr: *const u8, len: usize);
pub type CValuesFn = extern "C" fn(ctx: *mut c_void, push: CValuesPush);

/// The parts of the BBC-mods plugin SDK that Bolt-On uses. Tests replace this
/// with a recording fake.
pub trait PluginApi {
    fn log(&mut self, level: LogLevel, message: &str);
    fn register_switch(
        &mut self,
        group: &str,
        key: &str,
        label: &str,
        help: &str,
        get: extern "C" fn() -> bool,
        set: extern "C" fn(bool),
    );
    fn register_choice(
        &mut self,
        group: &str,
        key: &str,
        label: &str,
        help: &str,
        values: CValuesFn,
        get: extern "C" fn() -> usize,
        set: extern "C" fn(usize),
    );
    fn detour(
        &mut self,
        target: usize,
        entry: &[u8],
        rip_rel: &[usize],
        hook: usize,
        original_out: &mut usize,
    ) -> Result<(), String>;
}

#[cfg(windows)]
type SdkVersionFn = unsafe extern "C" fn() -> u32;
type SdkLogFn = unsafe extern "C" fn(utf8_ptr: *const u8, utf8_len: usize);
type SdkRegisterSwitchFn = unsafe extern "C" fn(
    group: *const c_char,
    key: *const c_char,
    label: *const c_char,
    help: *const c_char,
    get: extern "C" fn() -> bool,
    set: extern "C" fn(bool),
);
type SdkRegisterChoiceFn = unsafe extern "C" fn(
    group: *const c_char,
    key: *const c_char,
    label: *const c_char,
    help: *const c_char,
    values: CValuesFn,
    get: extern "C" fn() -> usize,
    set: extern "C" fn(usize),
);
type SdkDetourFn = unsafe extern "C" fn(
    target: usize,
    entry_ptr: *const u8,
    entry_len: usize,
    rip_rel_ptr: *const usize,
    rip_rel_len: usize,
    hook: usize,
    original_out: *mut usize,
) -> i32;

static BBC_LOG: AtomicUsize = AtomicUsize::new(0);

pub struct RawSdk {
    log_fn: SdkLogFn,
    register_switch_fn: SdkRegisterSwitchFn,
    register_choice_fn: SdkRegisterChoiceFn,
    detour_fn: SdkDetourFn,
}

/// Forward one line to `bbc_sdk_log` when BBC-mods is present. This is safe to
/// call from the worker thread.
pub fn forward_log(level: LogLevel, message: &str) {
    let ptr = BBC_LOG.load(Ordering::Acquire);
    if ptr == 0 {
        return;
    }
    let clean = message.replace('\0', " ");
    let line = match level {
        LogLevel::Debug => format!("[debug] {clean}"),
        LogLevel::Info => format!("[info] {clean}"),
        LogLevel::Warn => format!("[warn] {clean}"),
        LogLevel::Error => format!("[error] {clean}"),
    };
    let log_fn: SdkLogFn = unsafe { std::mem::transmute(ptr) };
    // SAFETY: `bbc_sdk_log` copies the bytes into the log; the slice lives
    // for the duration of the call.
    unsafe { log_fn(line.as_ptr(), line.len()) };
}

#[cfg(windows)]
pub fn resolve() -> Option<RawSdk> {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetModuleHandleA(name: *const c_char) -> usize;
        fn GetProcAddress(module: usize, name: *const c_char) -> usize;
    }

    unsafe fn sym(module: usize, name: &std::ffi::CStr) -> Option<usize> {
        let p = unsafe { GetProcAddress(module, name.as_ptr()) };
        if p == 0 { None } else { Some(p) }
    }

    let module = unsafe { GetModuleHandleA(c"bbc_mods.dll".as_ptr()) };
    if module == 0 {
        return None;
    }
    let version_ptr = unsafe { sym(module, c"bbc_sdk_version") }?;
    let log_ptr = unsafe { sym(module, c"bbc_sdk_log") }?;
    let switch_ptr = unsafe { sym(module, c"bbc_sdk_register_switch") }?;
    let choice_ptr = unsafe { sym(module, c"bbc_sdk_register_choice") }?;
    let detour_ptr = unsafe { sym(module, c"bbc_sdk_detour") }?;
    let version: SdkVersionFn = unsafe { std::mem::transmute(version_ptr) };
    let sdk_version = unsafe { version() };
    if sdk_version != 1 {
        append_log_local(&format!(
            "Bolt-On: bbc_mods.dll SDK version {sdk_version} is not supported (need 1); plugin idle"
        ));
        return None;
    }
    BBC_LOG.store(log_ptr, Ordering::Release);
    Some(RawSdk {
        log_fn: unsafe { std::mem::transmute(log_ptr) },
        register_switch_fn: unsafe { std::mem::transmute(switch_ptr) },
        register_choice_fn: unsafe { std::mem::transmute(choice_ptr) },
        detour_fn: unsafe { std::mem::transmute(detour_ptr) },
    })
}

#[cfg(not(windows))]
pub fn resolve() -> Option<RawSdk> {
    None
}

pub fn append_log_local(line: &str) {
    crate::append_log(line);
}

fn c_string(text: &str) -> Option<CString> {
    CString::new(text.replace('\0', " ")).ok()
}

impl PluginApi for RawSdk {
    fn log(&mut self, level: LogLevel, message: &str) {
        let clean = message.replace('\0', " ");
        let line = match level {
            LogLevel::Debug => format!("[debug] {clean}"),
            LogLevel::Info => format!("[info] {clean}"),
            LogLevel::Warn => format!("[warn] {clean}"),
            LogLevel::Error => format!("[error] {clean}"),
        };
        // SAFETY: SDK log copies the UTF-8 bytes.
        unsafe { (self.log_fn)(line.as_ptr(), line.len()) };
    }

    fn register_switch(
        &mut self,
        group: &str,
        key: &str,
        label: &str,
        help: &str,
        get: extern "C" fn() -> bool,
        set: extern "C" fn(bool),
    ) {
        let (Some(group), Some(key), Some(label), Some(help)) =
            (c_string(group), c_string(key), c_string(label), c_string(help))
        else {
            return;
        };
        // SAFETY: all strings are NUL-terminated and valid for the call;
        // BBC-mods copies them.
        unsafe {
            (self.register_switch_fn)(
                group.as_ptr(),
                key.as_ptr(),
                label.as_ptr(),
                help.as_ptr(),
                get,
                set,
            )
        };
    }

    fn register_choice(
        &mut self,
        group: &str,
        key: &str,
        label: &str,
        help: &str,
        values: CValuesFn,
        get: extern "C" fn() -> usize,
        set: extern "C" fn(usize),
    ) {
        let (Some(group), Some(key), Some(label), Some(help)) =
            (c_string(group), c_string(key), c_string(label), c_string(help))
        else {
            return;
        };
        // SAFETY: all strings are NUL-terminated and valid for the call;
        // BBC-mods copies them.
        unsafe {
            (self.register_choice_fn)(
                group.as_ptr(),
                key.as_ptr(),
                label.as_ptr(),
                help.as_ptr(),
                values,
                get,
                set,
            )
        };
    }

    fn detour(
        &mut self,
        target: usize,
        entry: &[u8],
        rip_rel: &[usize],
        hook: usize,
        original_out: &mut usize,
    ) -> Result<(), String> {
        // SAFETY: caller checked the target bytes first. `bbc_sdk_detour`
        // checks the entry bytes again and returns 0 only after placing the
        // trampoline.
        let rc = unsafe {
            (self.detour_fn)(
                target,
                entry.as_ptr(),
                entry.len(),
                rip_rel.as_ptr(),
                rip_rel.len(),
                hook,
                original_out,
            )
        };
        if rc == 0 {
            Ok(())
        } else {
            Err(format!("bbc_sdk_detour({target:#x}) returned {rc}"))
        }
    }
}
