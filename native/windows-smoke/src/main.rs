// SPDX-License-Identifier: GPL-3.0-or-later
//! Windows-only stub host for the real BoltOn.dll smoke path.
//!
//! It loads the DLL with LoadLibraryW, resolves the exported smoke init,
//! passes a fake engine table, drives several thousand frames, reloads the
//! config, opens and closes the editor, stages/removes a part, equips and
//! unequips all 58 parts, runs F5 self-check and F7 box dump, shuts the mod
//! down, calls FreeLibrary, and checks the log files. It never starts the
//! game and never touches a game file.

#[cfg(not(windows))]
compile_error!("windows-smoke is built and run only on Windows");

#[cfg(windows)]
fn main() {
    if let Err(message) = run() {
        eprintln!("windows smoke FAILED: {message}");
        std::process::exit(1);
    }
}

#[cfg(windows)]
fn run() -> Result<(), String> {
    use std::ffi::c_void;
    use std::fs;
    use std::os::windows::ffi::OsStrExt;
    use std::path::{Path, PathBuf};

    const SMOKE_ENGINE_MAGIC: u32 = 0x424F_4C54;
    const SMOKE_ENGINE_VERSION: u32 = 1;
    const ENGINE_FLAGS: u32 = 0xF;
    const VK_F1: u32 = 0x70;
    const VK_F3: u32 = 0x72;
    const VK_F5: u32 = 0x74;
    const VK_F7: u32 = 0x76;

    #[repr(C)]
    struct SmokeEngineTable {
        magic: u32,
        version: u32,
        weapon_id: u32,
        rounds: u32,
        lookup_model_index: u32,
        flags: u32,
        gun_model_key: u64,
        lookup_handle: u64,
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn LoadLibraryW(file_name: *const u16) -> *mut c_void;
        fn GetProcAddress(module: *mut c_void, name: *const u8) -> *mut c_void;
        fn FreeLibrary(module: *mut c_void) -> i32;
    }

    type InitFn = extern "C" fn(*const u16, *const u16, *const SmokeEngineTable) -> i32;
    type TickFn = extern "C" fn(u32) -> i32;
    type SetKeyFn = extern "C" fn(u32, u32) -> i32;
    type SimpleFn = extern "C" fn() -> i32;
    type PartFn = extern "C" fn(u32) -> i32;
    type U32Fn = extern "C" fn() -> u32;
    type LastErrorFn = extern "C" fn(*mut u8, usize) -> usize;

    struct Exports {
        init: InitFn,
        tick: TickFn,
        set_key: SetKeyFn,
        editor_close: SimpleFn,
        editor_fallback_begin: SimpleFn,
        editor_action: PartFn,
        part_count: U32Fn,
        select_part: PartFn,
        clear_parts: SimpleFn,
        restore_config: SimpleFn,
        sound_check: SimpleFn,
        live_objects: U32Fn,
        busy: U32Fn,
        note_selfcheck: SimpleFn,
        shutdown: U32Fn,
        last_error: LastErrorFn,
    }

    struct Library(*mut c_void);
    impl Drop for Library {
        fn drop(&mut self) {
            // SAFETY: the handle came from LoadLibraryW and is not used after this drop.
            unsafe {
                FreeLibrary(self.0);
            }
        }
    }

    fn wide(path: &Path) -> Vec<u16> {
        path.as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
    }

    unsafe fn symbol<T: Copy>(module: *mut c_void, name: &str) -> Result<T, String> {
        let mut c_name = name.as_bytes().to_vec();
        c_name.push(0);
        // SAFETY: module is a valid HMODULE and c_name is NUL-terminated.
        let pointer = unsafe { GetProcAddress(module, c_name.as_ptr()) };
        if pointer.is_null() {
            return Err(format!("BoltOn.dll does not export {name}"));
        }
        // SAFETY: the caller names the matching exported ABI for this symbol.
        Ok(unsafe { std::mem::transmute_copy(&pointer) })
    }

    fn parse_args() -> Result<(PathBuf, PathBuf, PathBuf), String> {
        let mut dll = None;
        let mut root = None;
        let mut log = None;
        let mut args = std::env::args_os().skip(1);
        while let Some(arg) = args.next() {
            let key = arg.to_string_lossy();
            let value = args
                .next()
                .ok_or_else(|| format!("missing value for {key}"))?;
            match key.as_ref() {
                "--dll" => dll = Some(PathBuf::from(value)),
                "--root" => root = Some(PathBuf::from(value)),
                "--log" => log = Some(PathBuf::from(value)),
                other => return Err(format!("unknown argument {other}")),
            }
        }
        let dll = dll.ok_or_else(|| "--dll is required".to_string())?;
        let root = root.ok_or_else(|| "--root is required".to_string())?;
        let log = log.ok_or_else(|| "--log is required".to_string())?;
        let dll = std::path::absolute(&dll)
            .map_err(|error| format!("cannot resolve DLL {}: {error}", dll.display()))?;
        if !dll.is_file() {
            return Err(format!("DLL not found: {}", dll.display()));
        }
        let root = std::path::absolute(&root)
            .map_err(|error| format!("cannot resolve root {}: {error}", root.display()))?;
        if !root.is_dir() {
            return Err(format!("asset root not found: {}", root.display()));
        }
        let log_parent = log
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        fs::create_dir_all(log_parent)
            .map_err(|error| format!("cannot create {}: {error}", log_parent.display()))?;
        let log_parent = std::path::absolute(log_parent).map_err(|error| {
            format!(
                "cannot resolve log folder {}: {error}",
                log_parent.display()
            )
        })?;
        let log = log_parent.join(
            log.file_name()
                .ok_or_else(|| "log path has no file name".to_string())?,
        );
        Ok((dll, root, log))
    }

    fn last_error(f: LastErrorFn) -> String {
        let mut buffer = [0u8; 1024];
        // SAFETY: buffer is writable for its full length.
        let count = f(buffer.as_mut_ptr(), buffer.len());
        let end = count.min(buffer.len().saturating_sub(1));
        String::from_utf8_lossy(&buffer[..end]).into_owned()
    }

    fn check(code: i32, stage: &str, last: LastErrorFn) -> Result<(), String> {
        if code == 0 {
            return Ok(());
        }
        let detail = last_error(last);
        if detail.is_empty() {
            Err(format!("{stage} failed (code {code})"))
        } else {
            Err(format!("{stage} failed (code {code}): {detail}"))
        }
    }

    fn shutdown_summary(bits: u32) -> String {
        let mut names = Vec::new();
        for (flag, name) in [
            (1, "shutdown panic"),
            (2, "live objects remain"),
            (4, "bad host calls"),
            (8, "bad free count"),
            (16, "error log entries"),
            (32, "dropped log lines"),
            (64, "work still busy"),
        ] {
            if bits & flag != 0 {
                names.push(name);
            }
        }
        if names.is_empty() {
            format!("shutdown returned unexpected bits 0x{bits:X}")
        } else {
            format!("shutdown checks failed: {}", names.join(", "))
        }
    }

    fn verify_logs(log_path: &Path) -> Result<(), String> {
        let log = fs::read_to_string(log_path)
            .map_err(|error| format!("cannot read {}: {error}", log_path.display()))?;
        let mut problems = Vec::new();
        if !(log.contains("Bolt-On plugin ") && log.contains("starting as a BBC-mods plugin")) {
            problems.push("missing startup line".to_string());
        }
        if !log
            .contains("summary: 58 of 58 parts spawned, 101 of 101 recipe models spawned, 0 errors")
        {
            problems.push("missing self-check 58/58 summary".to_string());
        }
        if !log.contains("test objects left: 0; loadout restored: yes") {
            problems.push("missing self-check clean result".to_string());
        }
        if !log.contains("reload: keys ") {
            problems.push("missing F3 reload line".to_string());
        }
        if !log.contains("editor: panel opened") {
            problems.push("missing editor panel opened line".to_string());
        }
        if !log.contains("editor fallback: Saved ") || !log.contains("editor fallback: Removed ") {
            problems.push("missing editor fallback stage/remove line".to_string());
        }
        if !log.contains("smoke: one shot event = one sound_play with one clip") {
            problems.push("missing one-shot-one-sound smoke line".to_string());
        }
        if !log.contains("model box dump: 121 of 121 names checked, 121 found, 0 missing") {
            problems.push("missing box dump line".to_string());
        }
        if !log.contains("live 0 at shutdown") {
            problems.push("missing clean shutdown object line".to_string());
        }
        if log.contains("[error]") {
            problems.push("unexpected [error] line in bolt-on.log".to_string());
        }

        let log_dir = log_path
            .parent()
            .ok_or_else(|| "log path has no parent".to_string())?;
        let selfcheck_path = log_dir.join("bolt-on-selfcheck.log");
        match fs::read_to_string(&selfcheck_path) {
            Ok(text) => {
                if !text.contains(
                    "summary: 58 of 58 parts spawned, 101 of 101 recipe models spawned, 0 errors",
                ) {
                    problems.push("self-check log has no 58/58 summary".to_string());
                }
                if !text.contains("failures: none") {
                    problems.push("self-check log reports failures".to_string());
                }
                if !text.contains("test objects left: 0; loadout restored: yes") {
                    problems.push("self-check log has no clean restore line".to_string());
                }
            }
            Err(error) => problems.push(format!("cannot read self-check log: {error}")),
        }

        let json_path = log_dir.join("bolt-on-model-boxes.json");
        let text_path = log_dir.join("bolt-on-model-boxes.txt");
        match fs::read_to_string(&json_path) {
            Ok(json) => {
                if !json.contains("\"planned\": 121") || !json.contains("\"found\": 121") {
                    problems.push("box dump JSON is not 121/121".to_string());
                }
            }
            Err(error) => problems.push(format!("cannot read box dump JSON: {error}")),
        }
        match fs::read_to_string(&text_path) {
            Ok(text) => {
                if !text.contains("planned: 121")
                    || !text.contains("checked: 121")
                    || !text.contains("found: 121")
                {
                    problems.push("box dump text is not 121/121".to_string());
                }
            }
            Err(error) => problems.push(format!("cannot read box dump text: {error}")),
        }

        if problems.is_empty() {
            Ok(())
        } else {
            Err(problems.join("; "))
        }
    }

    let (dll, root, log) = parse_args()?;
    let dll_wide = wide(&dll);
    let root_wide = wide(&root);
    let log_wide = wide(&log);

    // SAFETY: dll_wide is a NUL-terminated wide path.
    let module = unsafe { LoadLibraryW(dll_wide.as_ptr()) };
    if module.is_null() {
        return Err(format!(
            "LoadLibraryW failed for {}: {}",
            dll.display(),
            std::io::Error::last_os_error()
        ));
    }
    let library = Library(module);

    let exports = (|| -> Result<Exports, String> {
        // SAFETY: each symbol name matches the DLL's exported C API.
        unsafe {
            Ok(Exports {
                init: symbol(module, "bolt_on_smoke_init")?,
                tick: symbol(module, "bolt_on_smoke_tick")?,
                set_key: symbol(module, "bolt_on_smoke_set_key")?,
                editor_close: symbol(module, "bolt_on_smoke_editor_close")?,
                editor_fallback_begin: symbol(module, "bolt_on_smoke_editor_fallback_begin")?,
                editor_action: symbol(module, "bolt_on_smoke_editor_action")?,
                part_count: symbol(module, "bolt_on_smoke_part_count")?,
                select_part: symbol(module, "bolt_on_smoke_select_part")?,
                clear_parts: symbol(module, "bolt_on_smoke_clear_parts")?,
                restore_config: symbol(module, "bolt_on_smoke_restore_config")?,
                sound_check: symbol(module, "bolt_on_smoke_sound_check")?,
                live_objects: symbol(module, "bolt_on_smoke_live_objects")?,
                busy: symbol(module, "bolt_on_smoke_busy")?,
                note_selfcheck: symbol(module, "bolt_on_smoke_note_selfcheck")?,
                shutdown: symbol(module, "bolt_on_smoke_shutdown")?,
                last_error: symbol(module, "bolt_on_smoke_last_error")?,
            })
        }
    })();

    let exports = match exports {
        Ok(exports) => exports,
        Err(error) => return Err(error),
    };

    let engine_table = SmokeEngineTable {
        magic: SMOKE_ENGINE_MAGIC,
        version: SMOKE_ENGINE_VERSION,
        weapon_id: 7,
        rounds: 30,
        lookup_model_index: 1,
        flags: ENGINE_FLAGS,
        gun_model_key: 0x1234_5678_9ABC_DEF0,
        lookup_handle: 0x0050_0000,
    };

    let mut initialized = false;
    let outcome = (|| -> Result<(), String> {
        let tick = |count: u32| {
            check(
                (exports.tick)(count),
                &format!("tick({count})"),
                exports.last_error,
            )
        };
        let press_key = |vk: u32| -> Result<(), String> {
            check((exports.set_key)(vk, 1), "set_key down", exports.last_error)?;
            tick(2)?;
            check((exports.set_key)(vk, 0), "set_key up", exports.last_error)?;
            tick(2)
        };

        // SAFETY: pointers are valid for the call; engine_table stays alive.
        let code = (exports.init)(
            root_wide.as_ptr(),
            log_wide.as_ptr(),
            &engine_table as *const SmokeEngineTable,
        );
        if code != 0 {
            let detail = last_error(exports.last_error);
            return Err(if detail.is_empty() {
                format!("init failed (code {code})")
            } else {
                format!("init failed (code {code}): {detail}")
            });
        }
        initialized = true;

        tick(32)?;

        // Trigger a config/key reload with F3.
        press_key(VK_F3)?;
        check(
            (exports.sound_check)(),
            "sound check",
            exports.last_error,
        )?;

        // Open the editor with F1, then close the panel and pump frames.
        press_key(VK_F1)?;
        tick(4)?;
        check((exports.editor_close)(), "editor close", exports.last_error)?;
        tick(4)?;

        // Exercise the Mod Settings fallback controls: next slot, next part,
        // stage a part and remove it.
        check(
            (exports.editor_fallback_begin)(),
            "editor fallback begin",
            exports.last_error,
        )?;
        for action in 0..=3 {
            check(
                (exports.editor_action)(action),
                &format!("editor action {action}"),
                exports.last_error,
            )?;
            tick(2)?;
        }
        check(
            (exports.restore_config)(),
            "restore config after editor",
            exports.last_error,
        )?;
        tick(4)?;

        // Equip and unequip every non-stock part once through config.toml and
        // real runtime frames.
        let part_count = (exports.part_count)();
        if part_count != 58 {
            return Err(format!("expected 58 parts, got {part_count}"));
        }
        for index in 0..part_count {
            check(
                (exports.select_part)(index),
                &format!("select part {index}"),
                exports.last_error,
            )?;
            tick(8)?;
            let live = (exports.live_objects)();
            if live == 0 {
                return Err(format!("part {index} equipped but no objects spawned"));
            }
            check(
                (exports.clear_parts)(),
                &format!("clear part {index}"),
                exports.last_error,
            )?;
            tick(8)?;
            let live = (exports.live_objects)();
            if live != 0 {
                return Err(format!(
                    "part {index} unequipped but {live} object(s) stayed live"
                ));
            }
        }
        check(
            (exports.restore_config)(),
            "restore config after parts",
            exports.last_error,
        )?;
        tick(8)?;

        // F5 self-check: press the real key and pump frames until it ends.
        press_key(VK_F5)?;
        let mut guard = 0;
        while (exports.busy)() & 1 != 0 {
            if guard >= 300 {
                return Err("self-check did not finish within the frame budget".to_string());
            }
            tick(50)?;
            guard += 1;
        }
        if (exports.busy)() & 1 != 0 {
            return Err("self-check is still running".to_string());
        }
        check(
            (exports.note_selfcheck)(),
            "note self-check summary",
            exports.last_error,
        )?;

        // F7 model box dump: press the real key and pump frames until it ends.
        press_key(VK_F7)?;
        let mut guard = 0;
        while (exports.busy)() & 2 != 0 {
            if guard >= 120 {
                return Err("model box dump did not finish within the frame budget".to_string());
            }
            tick(50)?;
            guard += 1;
        }
        if (exports.busy)() & 2 != 0 {
            return Err("model box dump is still running".to_string());
        }
        tick(4)?;

        let bits = (exports.shutdown)();
        initialized = false;
        if bits != 0 {
            return Err(shutdown_summary(bits));
        }
        Ok(())
    })();

    if initialized {
        // Best effort cleanup on failure: still call the mod's shutdown.
        let _ = (exports.shutdown)();
    }
    drop(library);

    outcome?;
    verify_logs(&log)
}
