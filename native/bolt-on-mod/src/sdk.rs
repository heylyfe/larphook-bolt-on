// SPDX-License-Identifier: GPL-3.0-or-later
//! BBC-mods C-ABI plugin SDK bridge.
//!
//! The universal BBC-mods loader (`bin\xinput1_4.dll`) loads `bbc_mods.dll`
//! first, then every `*.dll` from `<Larp>\mods` and `<Larp>\bin\mods` and
//! calls each plugin's `bbc_mod_init(base, tls_index)`. `bbc_mods.dll`
//! exports the version 1 SDK used here:
//! `bbc_sdk_version`, `bbc_sdk_log` and `bbc_sdk_register_switch`. Detours are
//! placed by Bolt-On's own iced-x86 planner and thread-safe patch, not by the
//! SDK's copied-prologue helper.
//!
//! Credit: BBC-mods by fxceless, GPL-3.0-or-later,
//! https://github.com/fxceless/bbc-mods

use std::ffi::{CString, c_char};
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::detour::DetourPlan;
use crate::host::LogLevel;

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
    fn detour(
        &mut self,
        target: usize,
        plan: &DetourPlan,
        hook: usize,
        original_out: &mut usize,
    ) -> Result<(), String>;

    /// Place a detour and publish the original trampoline before game threads
    /// resume. The default keeps simple test fakes working; the live SDK
    /// overrides this so publication happens while threads are still frozen.
    fn detour_with_publish(
        &mut self,
        target: usize,
        plan: &DetourPlan,
        hook: usize,
        original_out: &mut usize,
        publish: &mut dyn FnMut(usize),
    ) -> Result<(), String> {
        self.detour(target, plan, hook, original_out)?;
        publish(*original_out);
        Ok(())
    }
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
static BBC_LOG: AtomicUsize = AtomicUsize::new(0);

pub struct RawSdk {
    log_fn: SdkLogFn,
    register_switch_fn: SdkRegisterSwitchFn,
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
        log_fn: unsafe { std::mem::transmute::<usize, SdkLogFn>(log_ptr) },
        register_switch_fn: unsafe {
            std::mem::transmute::<usize, SdkRegisterSwitchFn>(switch_ptr)
        },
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

    fn detour(
        &mut self,
        target: usize,
        plan: &DetourPlan,
        hook: usize,
        original_out: &mut usize,
    ) -> Result<(), String> {
        crate::detour::install_plan(target, plan, hook, original_out)
    }

    fn detour_with_publish(
        &mut self,
        target: usize,
        plan: &DetourPlan,
        hook: usize,
        original_out: &mut usize,
        publish: &mut dyn FnMut(usize),
    ) -> Result<(), String> {
        crate::detour::install_plan_with_publish(target, plan, hook, original_out, publish)
    }
}
