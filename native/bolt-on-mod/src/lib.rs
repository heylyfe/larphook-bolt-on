//! Bolt-On native mod DLL.
//!
//! The launcher loads this DLL from `mods\` and calls `larphook_mod_entry`
//! once after the title is mapped. The mod validates the ABI table, resolves
//! its package folder, builds its loadout plan and starts one worker thread.
//! Every missing hook or failed call is logged; the game keeps running.

pub mod abi;
pub mod catalogue;
pub mod config;
pub mod host;
pub mod runtime;
pub mod sound;

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use abi::{LarphookHostApi, ABI_VERSION, HOST_API_SIZE};
use host::{Host, LogLevel, RawHost};
use runtime::Runtime;

static STARTED: AtomicBool = AtomicBool::new(false);

/// Resolve the Bolt-On package folder that holds `config.toml` and `assets/`.
/// `BOLT_ON_ROOT` wins; otherwise look beside the DLL and the game executable.
pub fn resolve_asset_root() -> Option<PathBuf> {
    if let Some(explicit) = std::env::var_os("BOLT_ON_ROOT").filter(|v| !v.is_empty()) {
        return Some(PathBuf::from(explicit));
    }
    let dll_dir = module_dir();
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|path| path.parent().map(|p| p.to_path_buf()));
    let mut candidates = Vec::new();
    if let Some(dir) = &dll_dir {
        candidates.push(dir.join("LarpHook").join("packages").join("larp.bolt-on"));
        candidates.push(dir.join("packages").join("larp.bolt-on"));
        candidates.push(dir.clone());
    }
    if let Some(dir) = &exe_dir {
        candidates.push(dir.join("mods").join("LarpHook").join("packages").join("larp.bolt-on"));
        if let Some(parent) = dir.parent() {
            candidates.push(parent.join("mods").join("LarpHook").join("packages").join("larp.bolt-on"));
            candidates.push(parent.join("mods").join("BoltOn"));
        }
    }
    candidates
        .into_iter()
        .find(|dir| dir.join("config.toml").is_file() || dir.join("assets").join("sounds").is_dir())
}

/// Resolve the keybind file. `BOLT_ON_KEYS` wins; else `bolt-on-keys.ini`
/// beside the DLL, else beside the executable. A missing file uses defaults.
pub fn resolve_keys_path() -> Option<PathBuf> {
    if let Some(explicit) = std::env::var_os("BOLT_ON_KEYS").filter(|v| !v.is_empty()) {
        return Some(PathBuf::from(explicit));
    }
    if let Some(dir) = module_dir() {
        let candidate = dir.join("bolt-on-keys.ini");
        if candidate.is_file() {
            return Some(candidate);
        }
        return Some(candidate);
    }
    std::env::current_exe()
        .ok()
        .and_then(|path| path.parent().map(|p| p.to_path_buf().join("bolt-on-keys.ini")))
}

#[cfg(windows)]
fn module_dir() -> Option<PathBuf> {
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;

    #[link(name = "kernel32")]
    extern "system" {
        fn GetModuleFileNameW(
            h_module: *mut std::ffi::c_void,
            filename: *mut u16,
            size: u32,
        ) -> u32;
    }
    let mut buffer = vec![0u16; 32_768];
    // SAFETY: null h_module asks for this DLL's path; buffer is valid for size.
    let len = unsafe {
        GetModuleFileNameW(std::ptr::null_mut(), buffer.as_mut_ptr(), buffer.len() as u32)
    } as usize;
    if len == 0 || len >= buffer.len() {
        return None;
    }
    let path = PathBuf::from(OsString::from_wide(&buffer[..len]));
    path.parent().map(|p| p.to_path_buf())
}

#[cfg(not(windows))]
fn module_dir() -> Option<PathBuf> {
    std::env::current_exe()
        .ok()
        .and_then(|path| path.parent().map(|p| p.to_path_buf()))
}

fn entry_impl(host: *const LarphookHostApi) -> u32 {
    if host.is_null() {
        return 0;
    }
    // SAFETY: the launcher passes a valid table pointer. Only the two leading
    // u32 fields are read until the size is checked.
    let api = unsafe { &*host };
    if api.abi_version != ABI_VERSION || api.struct_size < HOST_API_SIZE {
        return 0;
    }
    let mut raw = RawHost::new(host);
    if STARTED.swap(true, Ordering::SeqCst) {
        raw.log(
            LogLevel::Warn,
            "larphook_mod_entry called again; already registered",
        );
        return ABI_VERSION;
    }

    let root = resolve_asset_root();
    let keys_path = resolve_keys_path();
    let runtime = Runtime::new(root, keys_path, &mut raw);
    let host_address = host as usize;
    let worker = thread::Builder::new()
        .name("bolt-on-mod".to_string())
        .spawn(move || {
            let mut worker_host = RawHost::new(host_address as *const LarphookHostApi);
            let mut rt = runtime;
            loop {
                let result = catch_unwind(AssertUnwindSafe(|| rt.tick(&mut worker_host)));
                if result.is_err() {
                    worker_host.log(
                        LogLevel::Error,
                        "worker stopped after an internal error; game keeps running",
                    );
                    break;
                }
                thread::sleep(Duration::from_millis(16));
            }
        });
    if worker.is_err() {
        raw.log(
            LogLevel::Error,
            "worker thread did not start; mod stays idle, game keeps running",
        );
    }
    ABI_VERSION
}

/// The single export the launcher calls after the title is mapped.
///
/// Returns `ABI_VERSION` (1) when the host table is accepted, or 0 for a null,
/// too-small or wrong-version table. It never unwinds across the C boundary.
#[no_mangle]
pub extern "C" fn larphook_mod_entry(host: *const LarphookHostApi) -> u32 {
    match catch_unwind(|| entry_impl(host)) {
        Ok(value) => value,
        Err(_) => 0,
    }
}

/// Core registration helper for tests: builds the runtime and returns it
/// without starting the worker thread.
pub fn make_runtime(root: Option<PathBuf>, keys: Option<PathBuf>, host: &mut dyn Host) -> Runtime {
    Runtime::new(root, keys, host)
}
