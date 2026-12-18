// SPDX-License-Identifier: GPL-3.0-or-later
//! Bolt-On BBC-mods plugin DLL (`BoltOn.dll`).
//!
//! The BBC-mods universal loader (`bin\xinput1_4.dll`) loads `bbc_mods.dll`
//! and then every plugin DLL from `<Larp>\mods\*.dll` and
//! `<Larp>\bin\mods\*.dll`. It calls this DLL's exported
//! `bbc_mod_init(base, tls_index)` once on the title's main thread, right
//! before the title entry point runs.
//!
//! Bolt-On registers a "Bolt-On" tab in the in-game Mod Settings screen with
//! attachments on/off, shot sounds on/off, keybinds on/off and one switch per
//! attachment set. Game function bytes are checked and the prologue is decoded
//! and relocated before any detour is placed. A mismatch or scan failure logs
//! a plain line and leaves the game running.
//!
//! Licence: GPL-3.0-or-later. This plugin uses the BBC-mods plugin SDK and
//! keeps credit to BBC-mods by fxceless (https://github.com/fxceless/bbc-mods).

pub mod attach;
pub mod audio;
pub mod boxdump;
pub mod card;
pub mod catalogue;
pub mod config;
pub mod detour;
pub mod editor;
pub mod editor_win;
pub mod engine;
pub mod fake_host;
pub mod fit_limits;
pub mod game;
pub mod glb;
pub mod hooks;
pub mod host;
pub mod log;
pub mod model_key;
pub mod optics;
pub mod pattern;
pub mod photo;
pub mod ref16;
pub mod runtime;
pub mod sdk;
pub mod selfcheck;
pub mod sets;
pub mod settings;
pub mod shape;
pub mod smoke;
pub mod sound;
pub mod stats;
pub mod stream;
pub mod toast_win;
pub mod user_settings;
pub mod weapon;

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::{Once, OnceLock};
use std::thread;
use std::time::Duration;

use game::GameHost;
use host::{Host, LogLevel};
use runtime::Runtime;
use sdk::PluginApi;

static INIT_ONCE: Once = Once::new();
static LOG_PATH: OnceLock<Option<PathBuf>> = OnceLock::new();

/// Write a small text file in one step: write a sibling temp file, sync it,
/// then replace the target. A failed write leaves the old file intact.
pub(crate) fn write_file_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);

    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "file".to_string());
    let mut last_error = None;
    for _ in 0..16 {
        let serial = NEXT_TEMP.fetch_add(1, Ordering::Relaxed);
        let tmp = path.with_file_name(format!(
            ".{name}.bolt-on-tmp-{}-{serial}",
            std::process::id()
        ));
        let mut file = match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp)
        {
            Ok(file) => file,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                last_error = Some(error);
                continue;
            }
            Err(error) => return Err(error),
        };
        if let Err(error) = file.write_all(bytes).and_then(|_| file.sync_all()) {
            drop(file);
            let _ = std::fs::remove_file(&tmp);
            return Err(error);
        }
        drop(file);
        if let Err(error) = std::fs::rename(&tmp, path) {
            let _ = std::fs::remove_file(&tmp);
            return Err(error);
        }
        return Ok(());
    }
    Err(last_error.unwrap_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::AlreadyExists,
            "temporary file already exists",
        )
    }))
}

fn same_name(path: &Path, name: &str) -> bool {
    path.file_name()
        .map(|part| part.to_string_lossy().eq_ignore_ascii_case(name))
        .unwrap_or(false)
}

/// Find the LarpCity folder from a directory. Handles:
/// * `<Larp>\bin\mods` (Bolt-On's default drop folder)
/// * `<Larp>\mods` (user drop folder)
/// * `<Larp>\bin`
/// * `<Larp>` itself
pub fn larp_root_from_dir(dir: &Path) -> PathBuf {
    if same_name(dir, "mods") {
        if let Some(bin) = dir.parent() {
            if same_name(bin, "bin") {
                if let Some(root) = bin.parent() {
                    return root.to_path_buf();
                }
            }
            return bin.to_path_buf();
        }
    }
    if same_name(dir, "bin") {
        if let Some(root) = dir.parent() {
            return root.to_path_buf();
        }
    }
    dir.to_path_buf()
}

fn log_file_path() -> Option<PathBuf> {
    LOG_PATH
        .get_or_init(|| {
            if let Some(explicit) = std::env::var_os("BOLT_ON_LOG").filter(|v| !v.is_empty()) {
                return Some(PathBuf::from(explicit));
            }
            let dir = module_dir()?;
            let root = larp_root_from_dir(&dir);
            Some(root.join("logs").join("bolt-on.log"))
        })
        .clone()
}

/// Append one plain line to `logs\bolt-on.log` (best effort). The shared
/// writer serializes this with the self-check and model box dump writers and
/// rotates the file at the size cap.
pub fn append_log(line: &str) {
    let Some(path) = log_file_path() else {
        return;
    };
    let _ = crate::log::append_line(&path, "Bolt-On: ", line);
}

/// Resolve the Bolt-On data folder that holds `config.toml`, `assets\` and
/// `bolt-on-keys.ini`. `BOLT_ON_ROOT` wins. Default layout:
/// `<Larp>\mods\BoltOn\` for the data files and `<Larp>\bin\mods\BoltOn.dll`
/// for the plugin.
pub fn resolve_asset_root() -> Option<PathBuf> {
    if let Some(explicit) = std::env::var_os("BOLT_ON_ROOT").filter(|v| !v.is_empty()) {
        return Some(PathBuf::from(explicit));
    }
    let dll_dir = module_dir();
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|path| path.parent().map(|p| p.to_path_buf()));
    resolve_asset_root_from(dll_dir.as_deref(), exe_dir.as_deref())
}

pub fn resolve_asset_root_from(dll_dir: Option<&Path>, exe_dir: Option<&Path>) -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Some(dir) = dll_dir {
        let root = larp_root_from_dir(dir);
        candidates.push(root.join("mods").join("BoltOn"));
        candidates.push(root.join("BoltOn"));
        candidates.push(dir.join("BoltOn"));
        candidates.push(dir.to_path_buf());
    }
    if let Some(dir) = exe_dir {
        candidates.push(dir.join("mods").join("BoltOn"));
        if let Some(parent) = dir.parent() {
            candidates.push(parent.join("mods").join("BoltOn"));
        }
        candidates.push(dir.to_path_buf());
    }
    candidates.into_iter().find(|dir| {
        dir.join("config.toml").is_file()
            || dir.join("assets").join("sounds").is_dir()
            || dir.join("assets").join("models").is_dir()
    })
}

/// Resolve the keybind file. `BOLT_ON_KEYS` wins; else
/// `<package-root>\bolt-on-keys.ini`, else beside the DLL or executable.
pub fn resolve_keys_path(root: Option<&Path>) -> PathBuf {
    if let Some(explicit) = std::env::var_os("BOLT_ON_KEYS").filter(|v| !v.is_empty()) {
        return PathBuf::from(explicit);
    }
    if let Some(root) = root {
        let candidate = root.join("bolt-on-keys.ini");
        if candidate.is_file() {
            return candidate;
        }
    }
    if let Some(dir) = module_dir() {
        let candidate = dir.join("bolt-on-keys.ini");
        if candidate.is_file() {
            return candidate;
        }
    }
    if let Some(root) = root {
        return root.join("bolt-on-keys.ini");
    }
    module_dir()
        .map(|dir| dir.join("bolt-on-keys.ini"))
        .unwrap_or_else(|| PathBuf::from("bolt-on-keys.ini"))
}

#[cfg(windows)]
fn module_dir() -> Option<PathBuf> {
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStringExt;

    #[link(name = "kernel32")]
    extern "system" {
        fn GetModuleHandleExW(flags: u32, address: *const c_void, module: *mut *mut c_void) -> i32;
        fn GetModuleFileNameW(h_module: *mut c_void, filename: *mut u16, size: u32) -> u32;
    }
    static ANCHOR: u8 = 0;
    const FROM_ADDRESS: u32 = 0x0000_0004;
    const UNCHANGED_REFCOUNT: u32 = 0x0000_0002;
    let mut module: *mut c_void = std::ptr::null_mut();
    // SAFETY: the anchor is inside this DLL. Asking for the module from an
    // address in this DLL gives this DLL's HMODULE, not the host EXE.
    let ok = unsafe {
        GetModuleHandleExW(
            FROM_ADDRESS | UNCHANGED_REFCOUNT,
            (&ANCHOR as *const u8).cast::<c_void>(),
            &mut module,
        )
    };
    if ok == 0 || module.is_null() {
        return None;
    }
    let mut buffer = vec![0u16; 32_768];
    // SAFETY: module is this DLL and buffer is valid for its length.
    let len =
        unsafe { GetModuleFileNameW(module, buffer.as_mut_ptr(), buffer.len() as u32) } as usize;
    if len == 0 || len >= buffer.len() {
        return None;
    }
    let path = PathBuf::from(std::ffi::OsString::from_wide(&buffer[..len]));
    path.parent().map(|p| p.to_path_buf())
}

#[cfg(not(windows))]
fn module_dir() -> Option<PathBuf> {
    std::env::current_exe()
        .ok()
        .and_then(|path| path.parent().map(|p| p.to_path_buf()))
}

fn init_impl(base: usize, tls_index: u32) {
    let Some(mut sdk) = sdk::resolve() else {
        append_log(&format!(
            "bbc_mods.dll SDK not found (base={base:#x}, tls_index={tls_index}); plugin idle"
        ));
        return;
    };
    let startup = format!(
        "Bolt-On plugin {} starting as a BBC-mods plugin (base={base:#x}, tls_index={tls_index})",
        env!("CARGO_PKG_VERSION")
    );
    sdk.log(LogLevel::Info, &startup);
    append_log(&startup);

    settings::register(&mut sdk);

    let root = resolve_asset_root();
    // Read settings.ini first: when `mod_enabled = 0`, install no game hooks
    // at startup. The runtime asks the host for each feature's hooks only if
    // and when the mod is turned on and needs that feature.
    let startup_settings = user_settings::load_settings(root.as_deref());
    user_settings::set_mod_enabled(startup_settings.mod_enabled);
    user_settings::set_gun_allowed(true);
    let image = hooks::WinImage { base };
    let report = if startup_settings.mod_enabled {
        let hook_addrs: Vec<usize> = hooks::SPECS
            .iter()
            .map(|spec| hooks::hook_address(spec.name))
            .collect();
        hooks::verify_and_install(&mut sdk, &image, base, hooks::SPECS, &hook_addrs)
    } else {
        hooks::VerifyReport::default()
    };
    let hooks_line = if startup_settings.mod_enabled {
        format!(
            "hooks placed {}/{}, scan failures {}, features weapon={} events={} model={} camera={}; game keeps running",
            report.patched.len(),
            hooks::SPECS.iter().filter(|spec| spec.verified).count(),
            report.failed.len() + report.mismatched.len(),
            report.feature_ready(hooks::FEATURE_ATTACHMENTS),
            report.feature_ready(hooks::FEATURE_SOUND_EVENTS),
            report.feature_ready(hooks::FEATURE_MODEL),
            report.feature_ready(hooks::FEATURE_CAMERA)
        )
    } else {
        "hooks deferred: mod disabled by settings.ini; game keeps running".to_string()
    };
    sdk.log(LogLevel::Info, &format!("Bolt-On: {hooks_line}"));
    append_log(&hooks_line);

    // Optional stock-model stream override. Off by default; a missing pattern
    // or a failed patch logs one line and never stops the rest of the mod.
    let stream_outcome = if startup_settings.mod_enabled {
        stream::install_for_root(&mut sdk, &image, base, root.as_deref())
    } else {
        stream::disabled_for_mod_off()
    };
    let stream_line = format!(
        "stream override: {} (config [stream_overrides] in config.toml)",
        stream_outcome.tag()
    );
    sdk.log(LogLevel::Info, &stream_line);
    append_log(&stream_line);

    let keys_path = resolve_keys_path(root.as_deref());
    let mut host = GameHost::new(base, &report);
    let mut runtime = Runtime::new(root, Some(keys_path), &mut host);
    let worker = thread::Builder::new()
        .name("bolt-on-plugin".to_string())
        .spawn(move || {
            loop {
                let result = catch_unwind(AssertUnwindSafe(|| runtime.tick(&mut host)));
                if result.is_err() {
                    sdk::forward_log(
                        LogLevel::Error,
                        "Bolt-On: worker stopped after an internal error; game keeps running",
                    );
                    break;
                }
                thread::sleep(Duration::from_millis(16));
            }
            let _ = catch_unwind(AssertUnwindSafe(|| runtime.shutdown(&mut host)));
        });
    if worker.is_err() {
        sdk.log(
            LogLevel::Error,
            "Bolt-On: worker thread did not start; mod stays idle, game keeps running",
        );
    }
}

/// Claim one per-process singleton so a second BoltOn.dll copy loaded from a
/// wrong folder (for example both `mods\BoltOn.dll` and
/// `bin\mods\BoltOn.dll`) cannot install hooks, tabs or a worker twice.
/// The mutex name includes the process id so two game processes do not block
/// each other. The handle is kept for the process lifetime.
#[cfg(windows)]
fn claim_single_instance() -> bool {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS};
    use windows_sys::Win32::System::Threading::CreateMutexW;

    static HELD_MUTEX: std::sync::atomic::AtomicUsize =
        std::sync::atomic::AtomicUsize::new(0);
    let name = format!("Local\\BoltOnModSingleton-{}", std::process::id());
    let wide: Vec<u16> = std::ffi::OsStr::new(&name)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let handle = unsafe { CreateMutexW(std::ptr::null(), 1, wide.as_ptr()) };
    if handle.is_null() {
        // If the guard cannot be created, keep the normal single-copy path.
        return true;
    }
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        unsafe { CloseHandle(handle) };
        return false;
    }
    HELD_MUTEX.store(handle as usize, std::sync::atomic::Ordering::Release);
    true
}

#[cfg(not(windows))]
fn claim_single_instance() -> bool {
    true
}

/// Entry point called by BBC-mods' universal loader right before the title
/// entry point runs. Never unwinds across the C boundary.
#[unsafe(no_mangle)]
pub extern "C" fn bbc_mod_init(base: usize, tls_index: u32) {
    if !claim_single_instance() {
        append_log(&format!(
            "another BoltOn.dll copy is already loaded (base={base:#x}); this copy stays idle"
        ));
        return;
    }
    INIT_ONCE.call_once(|| {
        let _ = catch_unwind(AssertUnwindSafe(|| init_impl(base, tls_index)));
    });
}

/// Test helper: build the runtime without starting the worker thread.
pub fn make_runtime(root: Option<PathBuf>, keys: Option<PathBuf>, host: &mut dyn Host) -> Runtime {
    Runtime::new(root, keys, host)
}
