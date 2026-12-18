// SPDX-License-Identifier: GPL-3.0-or-later
//! Optional stock-model stream override (`[stream_overrides]` in
//! `config.toml`).
//!
//! When enabled, a cooked model in `<Larp>\mods\BoltOn\stream\` named after a
//! stock attachment model (`<model name>.zdr`) replaces that stock model on
//! the game's own render path. The approach, the two engine functions and the
//! RVAs come from VISE's `vise-vfs` plugin (MIT, letilav0/VISE):
//!
//! * `strPackfileManager::RegisterStreamingFile` (`RVA 0x0258_E220`) is
//!   detoured. When the game registers a packfile asset, the detour asks the
//!   game for that asset's `(file type, hash32, hash64)`; on a match with one
//!   of our files it passes the `RawStreamer` handle (collection 0) instead.
//! * On the first packfile registration, our files are bound to
//!   `RawStreamer::sm_Instance` (`RVA 0x07BC_7FC0`) with the drawable
//!   vtable's `GetEntryIndex` (`+0x2A8`). The game then reads our loose file
//!   from disk with no `.rpf` edit.
//!
//! Safety: off by default. With `enabled = false`, or with no listed model
//! file in the stream folder, nothing is hooked. If the running executable
//! does not match the checked 16-byte prologue, or the detour cannot be
//! placed, one plain line is logged and only this override is disabled; the
//! rest of Bolt-On keeps running. No game file is written, renamed or
//! deleted.
//!
//! Credit: VISE by letilav0 (MIT), https://github.com/letilav0/VISE. The
//! engine RVAs and vtable offsets are from `plugins/vise-vfs/src/stream_hook.cpp`.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Mutex, OnceLock};

use crate::host::LogLevel;
use crate::model_key::NamedModel;
use crate::pattern::GameImage;
use crate::sdk::PluginApi;

/// Folder under the Bolt-On data root that holds replacement files.
pub const STREAM_DIR_NAME: &str = "stream";
/// Section name in `config.toml`.
pub const STREAM_SECTION: &str = "stream_overrides";

/// `strPackfileManager::RegisterStreamingFile` on stock build 1.0.2.1.
pub const RVA_REGISTER_STREAMING_FILE: usize = 0x0258_E220;
/// Exact 16-byte position-independent prologue at that RVA (6 pushes + `sub rsp, 0x48`).
pub const REGISTER_PROLOGUE: [u8; 16] = [
    0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xEC, 0x48,
];

/// RVAs used by the Windows detour (stock build 1.0.2.1, from VISE).
#[cfg_attr(not(windows), allow(dead_code))]
pub const RVA_RAW_STREAMER_INSTANCE: usize = 0x07BC_7FC0;
pub const RVA_RAW_STREAMER_VTABLE: usize = 0x0631_CDD0;
pub const RVA_FI_COLLECTION_REGISTRY: usize = 0x098D_4B30;
pub const RVA_GET_COLLECTION: usize = 0x04EF_C9F0;
pub const VTABLE_GET_ENTRY_INDEX: usize = 0x2A8;
pub const VTABLE_GET_HASH32: usize = 0x2B0;
pub const VTABLE_GET_HASH64: usize = 0x2B8;
pub const VTABLE_GET_FILE_TYPE_ID: usize = 0x2C0;
#[cfg_attr(not(windows), allow(dead_code))]
pub const VTABLE_IS_RESOURCE: usize = 0x308;

/// Largest accepted replacement file (64 MiB). A bigger file is refused and
/// logged; the stock model stays.
pub const MAX_STREAM_FILE_BYTES: u64 = 64 * 1024 * 1024;

/// Parsed `[stream_overrides]` section of `config.toml`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StreamSettings {
    /// Master switch. Off by default.
    pub enabled: bool,
    /// Stock model names (lowercase, no extension) to override. Nothing is
    /// hooked unless at least one listed model has a valid `.zdr` file.
    pub models: Vec<String>,
    pub warnings: Vec<String>,
}

/// One active replacement file and the stock model key it maps to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StreamEntry {
    /// Lowercase stock model name (file stem, no extension).
    pub model_name: String,
    /// 64-bit model key of that stock model.
    pub model_key: u64,
    /// Full path to the cooked `<model name>.zdr` file.
    pub path: PathBuf,
    pub bytes: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlanState {
    /// `[stream_overrides] enabled` is false or absent.
    Disabled,
    /// Enabled with at least one valid replacement file.
    Ready,
    /// Enabled, but no listed model has a usable file.
    NothingToInstall,
}

/// Result of reading the config and the stream folder. Built once at plugin
/// start; a running game keeps the same plan.
#[derive(Clone, Debug, Default)]
pub struct StreamPlan {
    pub enabled: bool,
    pub stream_dir: PathBuf,
    /// Every model name listed in the config, lowercased.
    pub requested: Vec<String>,
    /// Listed models that have a valid replacement file on disk.
    pub entries: Vec<StreamEntry>,
    pub warnings: Vec<String>,
}

impl StreamPlan {
    pub fn state(&self) -> PlanState {
        if !self.enabled {
            PlanState::Disabled
        } else if self.entries.is_empty() {
            PlanState::NothingToInstall
        } else {
            PlanState::Ready
        }
    }
}

/// Outcome of the one-time hook install attempt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HookOutcome {
    /// The override is off in the config.
    Off,
    /// Enabled, but no listed model has a valid replacement file.
    NothingToInstall,
    /// The running executable does not match the checked hook prologue.
    PatternMismatch,
    /// The prologue matched but the iced-x86 plan could not be made.
    PlanFailed,
    /// Patch placement was refused or failed.
    InstallFailed,
    /// The detour is placed and the replacements are active.
    Installed,
}

impl HookOutcome {
    pub fn installed(self) -> bool {
        self == HookOutcome::Installed
    }

    pub fn tag(self) -> &'static str {
        match self {
            HookOutcome::Off => "off",
            HookOutcome::NothingToInstall => "no replacement files",
            HookOutcome::PatternMismatch => "game bytes do not match",
            HookOutcome::PlanFailed => "hook plan failed",
            HookOutcome::InstallFailed => "hook install failed",
            HookOutcome::Installed => "installed",
        }
    }
}

struct RuntimeState {
    outcome: HookOutcome,
    enabled: bool,
    requested: Vec<String>,
    entries: Vec<StreamEntry>,
}

fn runtime_state() -> &'static Mutex<RuntimeState> {
    static STATE: OnceLock<Mutex<RuntimeState>> = OnceLock::new();
    STATE.get_or_init(|| {
        Mutex::new(RuntimeState {
            outcome: HookOutcome::Off,
            enabled: false,
            requested: Vec::new(),
            entries: Vec::new(),
        })
    })
}

fn strip_comment(line: &str) -> &str {
    let bytes = line.as_bytes();
    let mut in_quote = false;
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'"' {
            in_quote = !in_quote;
        } else if !in_quote && (b == b'#' || b == b';') {
            return &line[..i];
        }
        i += 1;
    }
    line
}

fn parse_string_list(value: &str) -> Result<Vec<String>, String> {
    let trimmed = value.trim();
    if trimmed.len() < 2 || !trimmed.starts_with('[') || !trimmed.ends_with(']') {
        return Err(format!(
            "expected a list of quoted strings, got `{trimmed}`"
        ));
    }
    let mut out = Vec::new();
    let mut rest = trimmed[1..trimmed.len() - 1].trim();
    while !rest.is_empty() {
        if !rest.starts_with('"') {
            return Err(format!("expected a quoted string in list, got `{rest}`"));
        }
        let Some(end) = rest[1..].find('"').map(|at| at + 1) else {
            return Err(format!("unterminated string in list `{trimmed}`"));
        };
        out.push(rest[1..end].to_string());
        rest = rest[end + 1..].trim_start();
        if rest.is_empty() {
            break;
        }
        let Some(after) = rest.strip_prefix(',') else {
            return Err(format!("expected a comma in list `{trimmed}`"));
        };
        rest = after.trim_start();
    }
    Ok(out)
}

#[cfg_attr(not(any(windows, test)), allow(dead_code))]
fn acquire_bind_turn<'a>(
    state: &AtomicU8,
    lock: &'a Mutex<()>,
) -> Option<std::sync::MutexGuard<'a, ()>> {
    if state.load(Ordering::Acquire) != 0 {
        return None;
    }
    let guard = lock
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if state.load(Ordering::Acquire) != 0 {
        return None;
    }
    Some(guard)
}

/// Parse only the `[stream_overrides]` table from `config.toml`. Other
/// sections are ignored, so the loadout parser is not touched.
///
/// ```toml
/// [stream_overrides]
/// enabled = false
/// models = ["w_at_pi_suppressor_01"]
/// ```
pub fn parse_stream_settings(text: &str) -> Result<StreamSettings, String> {
    let mut settings = StreamSettings::default();
    let mut in_section = false;
    let mut saw_section = false;
    for (line_no, raw) in text.lines().enumerate() {
        let raw = if line_no == 0 {
            raw.strip_prefix('\u{feff}').unwrap_or(raw)
        } else {
            raw
        };
        let line = strip_comment(raw).trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            let name = line[1..line.len() - 1].trim();
            in_section = name == STREAM_SECTION;
            saw_section |= in_section;
            continue;
        }
        if !in_section {
            continue;
        }
        let Some((left, right)) = line.split_once('=') else {
            return Err(format!(
                "config line {}: expected key = value in [{STREAM_SECTION}]",
                line_no + 1
            ));
        };
        match left.trim() {
            "enabled" => {
                let value = right.trim();
                if value.eq_ignore_ascii_case("true") {
                    settings.enabled = true;
                } else if value.eq_ignore_ascii_case("false") {
                    settings.enabled = false;
                } else {
                    return Err(format!(
                        "config line {}: [stream_overrides] enabled must be true or false, got `{value}`",
                        line_no + 1
                    ));
                }
            }
            "models" => {
                let list = parse_string_list(right)?;
                for name in list {
                    let clean = name.trim().to_ascii_lowercase();
                    if clean.is_empty() {
                        settings.warnings.push(
                            "stream override: empty model name in models list ignored".into(),
                        );
                        continue;
                    }
                    if !settings.models.contains(&clean) {
                        settings.models.push(clean);
                    }
                }
            }
            other => settings.warnings.push(format!(
                "stream override: unknown key `{other}` in [{STREAM_SECTION}] ignored"
            )),
        }
    }
    if !saw_section {
        settings.warnings.clear();
    }
    Ok(settings)
}

/// Case-insensitive lookup of a file in one folder.
fn find_file(dir: &Path, name: &str) -> Option<PathBuf> {
    let entries = std::fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let file_name = entry.file_name();
        let text = file_name.to_string_lossy();
        if text.eq_ignore_ascii_case(name) && entry.path().is_file() {
            return Some(entry.path());
        }
    }
    None
}

/// Build the override plan from the config and `<root>\stream\`.
///
/// * Only `.zdr` files whose stem is a stock model name and whose name is
///   listed in `[stream_overrides] models` become active entries.
/// * `.txt`, `.md` and `.ini` files are ignored like VISE does.
/// * Unknown names, zero-byte files, oversized files and unlisted files are
///   reported as warnings and never hooked.
pub fn build_plan(
    root: Option<&Path>,
    settings: &StreamSettings,
    catalog: &[NamedModel],
) -> StreamPlan {
    let mut plan = StreamPlan {
        enabled: settings.enabled,
        stream_dir: root
            .map(|dir| dir.join(STREAM_DIR_NAME))
            .unwrap_or_else(|| PathBuf::from(STREAM_DIR_NAME)),
        requested: settings.models.clone(),
        entries: Vec::new(),
        warnings: settings.warnings.clone(),
    };
    if !settings.enabled {
        return plan;
    }
    let Some(root) = root else {
        plan.warnings
            .push("stream override: Bolt-On data folder not found; nothing will be hooked".into());
        return plan;
    };
    let dir = root.join(STREAM_DIR_NAME);
    if !dir.is_dir() {
        plan.warnings.push(format!(
            "stream override: enabled but {} does not exist; nothing hooked, stock models stay",
            dir.display()
        ));
        return plan;
    }

    let known = |name: &str| -> Option<u64> {
        catalog
            .iter()
            .find(|model| model.name.eq_ignore_ascii_case(name))
            .map(|model| model.key)
    };

    // Warn about files that will not be used.
    if let Ok(listing) = std::fs::read_dir(&dir) {
        for entry in listing.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let file_name = entry.file_name();
            let text = file_name.to_string_lossy().to_string();
            let lower = text.to_ascii_lowercase();
            let ext = lower.rsplit_once('.').map(|(_, ext)| ext).unwrap_or("");
            if matches!(ext, "txt" | "md" | "ini") {
                continue;
            }
            if ext != "zdr" {
                plan.warnings.push(format!(
                    "stream override: `{text}` is not a .zdr model file; ignored"
                ));
                continue;
            }
            let stem = lower.strip_suffix(".zdr").unwrap_or(&lower).to_string();
            if known(&stem).is_none() {
                plan.warnings.push(format!(
                    "stream override: `{text}` does not match a known stock model name; ignored"
                ));
            } else if !settings.models.iter().any(|name| name == &stem) {
                plan.warnings.push(format!(
                    "stream override: `{text}` is not listed in [{STREAM_SECTION}] models; ignored"
                ));
            }
        }
    }

    for name in &settings.models {
        let Some(key) = known(name) else {
            plan.warnings.push(format!(
                "stream override: `{name}` is not a known stock model name; ignored"
            ));
            continue;
        };
        let file_name = format!("{name}.zdr");
        let Some(path) = find_file(&dir, &file_name) else {
            plan.warnings.push(format!(
                "stream override: no replacement file {} in {}; stock model 0x{key:016X} stays",
                file_name,
                dir.display()
            ));
            continue;
        };
        let bytes = std::fs::metadata(&path).map(|meta| meta.len()).unwrap_or(0);
        if bytes == 0 {
            plan.warnings.push(format!(
                "stream override: {} is empty; stock model 0x{key:016X} stays",
                path.display()
            ));
            continue;
        }
        if bytes > MAX_STREAM_FILE_BYTES {
            plan.warnings.push(format!(
                "stream override: {} is {bytes} bytes, above the {} byte cap; stock model 0x{key:016X} stays",
                path.display(),
                MAX_STREAM_FILE_BYTES
            ));
            continue;
        }
        let key_from_name = crate::model_key::model_key64(name);
        if key_from_name != key {
            plan.warnings.push(format!(
                "stream override: key mismatch for `{name}` (catalog 0x{key:016X}, name hash 0x{key_from_name:016X}); ignored"
            ));
            continue;
        }
        plan.entries.push(StreamEntry {
            model_name: name.clone(),
            model_key: key,
            path,
            bytes,
        });
    }
    plan
}

fn record_state(plan: &StreamPlan, outcome: HookOutcome) {
    if let Ok(mut state) = runtime_state().lock() {
        state.outcome = outcome;
        state.enabled = plan.enabled;
        state.requested = plan.requested.clone();
        state.entries = plan.entries.clone();
    }
}

/// Try to place the stream hook for a built plan, using the plugin API's
/// detour helper. `hook` is the callback address (0 on non-Windows, where
/// the detour helper refuses the patch). Returns the outcome and logs one
/// clear line for every failure or skip.
pub fn install_with(
    api: &mut dyn PluginApi,
    image: &dyn GameImage,
    base: usize,
    plan: &StreamPlan,
    hook: usize,
) -> HookOutcome {
    for warning in &plan.warnings {
        api.log(LogLevel::Warn, warning);
    }
    let outcome = match plan.state() {
        PlanState::Disabled => HookOutcome::Off,
        PlanState::NothingToInstall => {
            api.log(
                LogLevel::Warn,
                "Bolt-On: stream override: enabled but no replacement file is ready; nothing hooked, stock models stay",
            );
            HookOutcome::NothingToInstall
        }
        PlanState::Ready => place_stream_hook(api, image, base, plan, hook),
    };
    record_state(plan, outcome);
    outcome
}

fn place_stream_hook(
    api: &mut dyn PluginApi,
    image: &dyn GameImage,
    base: usize,
    plan: &StreamPlan,
    hook: usize,
) -> HookOutcome {
    if base == 0 {
        api.log(
            LogLevel::Warn,
            "Bolt-On: stream override hook scan failed: game base address is 0; override disabled only, mod keeps running",
        );
        return HookOutcome::PlanFailed;
    }
    let Some(target) = base.checked_add(RVA_REGISTER_STREAMING_FILE) else {
        api.log(
            LogLevel::Warn,
            &format!(
                "Bolt-On: stream override hook scan failed: hook target +0x{:X} overflows the address space; override disabled only, mod keeps running",
                RVA_REGISTER_STREAMING_FILE
            ),
        );
        return HookOutcome::PlanFailed;
    };
    let mut window = [0u8; 16];
    let readable = image.read(RVA_REGISTER_STREAMING_FILE, &mut window);
    if !readable || window != REGISTER_PROLOGUE {
        api.log(
            LogLevel::Warn,
            "Bolt-On: stream override hook scan failed: game bytes do not match strPackfileManager::RegisterStreamingFile at +0x258E220; override disabled only, mod keeps running",
        );
        return HookOutcome::PatternMismatch;
    }
    if hook == 0 {
        api.log(
            LogLevel::Warn,
            "Bolt-On: stream override hook not placed: no detour callback on this platform; override disabled only, mod keeps running",
        );
        return HookOutcome::InstallFailed;
    }
    let detour_plan = match crate::detour::plan_window(
        &window,
        target,
        REGISTER_PROLOGUE.len(),
        REGISTER_PROLOGUE.len(),
    ) {
        Ok(detour_plan) => detour_plan,
        Err(why) => {
            api.log(
                LogLevel::Warn,
                &format!(
                    "Bolt-On: stream override hook scan failed: {why}; override disabled only, mod keeps running"
                ),
            );
            return HookOutcome::PlanFailed;
        }
    };
    let mut original = 0usize;
    #[cfg(windows)]
    let mut armed = false;
    let mut publish = |published: usize| {
        #[cfg(windows)]
        {
            win::publish_original(published);
            armed = win::arm(base, plan, published);
        }
        #[cfg(not(windows))]
        {
            let _ = (base, plan, published);
        }
    };
    if let Err(why) = api.detour_with_publish(
        target,
        &detour_plan,
        hook,
        &mut original,
        &mut publish,
    ) {
        api.log(
            LogLevel::Warn,
            &format!(
                "Bolt-On: stream override hook not placed: {why}; override disabled only, mod keeps running"
            ),
        );
        return HookOutcome::InstallFailed;
    }
    #[cfg(windows)]
    {
        if !armed {
            api.log(
                LogLevel::Warn,
                "Bolt-On: stream override hook placed but the detour state could not be armed; override disabled only, mod keeps running",
            );
            return HookOutcome::InstallFailed;
        }
        api.log(
            LogLevel::Info,
            &format!(
                "Bolt-On: stream override hook placed at +0x{:X}; {} replacement(s) enabled: {}",
                RVA_REGISTER_STREAMING_FILE,
                plan.entries.len(),
                plan.entries
                    .iter()
                    .map(|entry| format!(
                        "{} 0x{:016X} ({} bytes)",
                        entry.model_name, entry.model_key, entry.bytes
                    ))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        );
    }
    #[cfg(not(windows))]
    {
        let _ = (base, original, plan);
        api.log(
            LogLevel::Info,
            "Bolt-On: stream override hook placement is Windows-only; no patch on this platform",
        );
    }
    HookOutcome::Installed
}

/// Record the stream override as off because the master switch is off at
/// startup. No config read, hook scan or game memory access runs.
pub fn disabled_for_mod_off() -> HookOutcome {
    let plan = StreamPlan::default();
    record_state(&plan, HookOutcome::Off);
    HookOutcome::Off
}

/// Read `config.toml` from the Bolt-On data root, build the plan and try to
/// install the hook. Called once at plugin start, before the title runs.
pub fn install_for_root(
    api: &mut dyn PluginApi,
    image: &dyn GameImage,
    base: usize,
    root: Option<&Path>,
) -> HookOutcome {
    let settings = match root
        .map(|dir| dir.join("config.toml"))
        .and_then(|path| std::fs::read_to_string(&path).ok().map(|text| (path, text)))
    {
        Some((_, text)) => match parse_stream_settings(&text) {
            Ok(settings) => settings,
            Err(why) => {
                api.log(
                    LogLevel::Warn,
                    &format!("Bolt-On: stream override: {why}; override off, mod keeps running"),
                );
                return HookOutcome::Off;
            }
        },
        None => StreamSettings::default(),
    };
    if !settings.enabled {
        let plan = StreamPlan {
            enabled: false,
            requested: settings.models.clone(),
            ..StreamPlan::default()
        };
        record_state(&plan, HookOutcome::Off);
        return HookOutcome::Off;
    }
    let catalog = crate::model_key::game_model_catalog();
    let plan = build_plan(root, &settings, &catalog);
    install_with(api, image, base, &plan, detour_entry())
}

#[cfg(windows)]
fn detour_entry() -> usize {
    win::register_streaming_file_detour as *const () as usize
}

#[cfg(not(windows))]
fn detour_entry() -> usize {
    0
}

/// One self-check line for a fitted part model: whether the override hook is
/// installed, whether a replacement file is present, and whether the game
/// will draw our mesh or the stock model.
pub fn selfcheck_line(model_name: &str, model_key: u64) -> String {
    let state = runtime_state().lock().ok();
    let (outcome, enabled, listed, present) = match state.as_deref() {
        Some(state) => (
            state.outcome,
            state.enabled,
            state
                .requested
                .iter()
                .any(|name| name.eq_ignore_ascii_case(model_name)),
            state
                .entries
                .iter()
                .any(|entry| entry.model_key == model_key),
        ),
        None => (HookOutcome::Off, false, false, false),
    };
    let installed = outcome.installed();
    let mod_on = crate::user_settings::mod_enabled();
    let uses = installed && present && mod_on;
    let reason = if uses {
        ""
    } else if !mod_on {
        " (mod disabled by settings.ini)"
    } else if !enabled {
        " (override off in config.toml)"
    } else if !listed {
        " (model not enabled in [stream_overrides] models)"
    } else if !present {
        " (no replacement file in stream\\)"
    } else {
        " (stream hook not installed)"
    };
    format!(
        "stream override: installed={} file={} will_use={}{reason}",
        yes_no(installed),
        if present { "present" } else { "absent" },
        if uses { "our mesh" } else { "stock model" }
    )
}

fn yes_no(value: bool) -> &'static str {
    if value {
        "yes"
    } else {
        "no"
    }
}

// ---------------------------------------------------------------------------
// Windows detour: bind our files to RawStreamer and swap matching packfile
// handles. Follows VISE's `stream_hook.cpp` for stock build 1.0.2.1.
// ---------------------------------------------------------------------------

#[cfg(windows)]
mod win {
    use super::*;
    use std::ffi::CString;
    use std::sync::atomic::AtomicUsize;

    type RegisterStreamingFileFn = unsafe extern "system" fn(*mut u32, u32) -> *mut u32;
    type GetCollectionFn =
        unsafe extern "system" fn(*mut std::ffi::c_void, u32) -> *mut std::ffi::c_void;
    type GetEntryIndexFn = unsafe extern "system" fn(*mut std::ffi::c_void, *const i8) -> u16;
    type GetHash32Fn = unsafe extern "system" fn(*mut std::ffi::c_void, u32) -> u32;
    type GetHash64Fn = unsafe extern "system" fn(*mut std::ffi::c_void, u32) -> u64;
    type GetFileTypeIdFn = unsafe extern "system" fn(*mut std::ffi::c_void, u32) -> u32;

    const INVALID_RAW_ENTRY: u16 = 0xFFFF;
    const INVALID_FILE_TYPE: u32 = 0xFF;
    const MAX_BIND_ATTEMPTS: u32 = 200;

    #[derive(Clone, Debug)]
    struct PlannedFile {
        model_name: String,
        model_key: u64,
        path: String,
    }

    #[derive(Clone, Debug)]
    struct BoundEntry {
        raw_idx: u16,
        type_id: u32,
        hash32: u32,
        hash64: u64,
    }

    static ACTIVE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    static GAME_BASE: AtomicUsize = AtomicUsize::new(0);
    static ORIGINAL: AtomicUsize = AtomicUsize::new(0);
    /// 0 = not bound, 1 = bound, 2 = gave up.
    static BIND_STATE: AtomicU8 = AtomicU8::new(0);
    static BIND_ATTEMPTS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    static PLANNED: Mutex<Vec<PlannedFile>> = Mutex::new(Vec::new());
    static BOUND: Mutex<Vec<BoundEntry>> = Mutex::new(Vec::new());
    static BIND_LOCK: Mutex<()> = Mutex::new(());

    /// Publish the original trampoline before the hook can be entered.
    pub fn publish_original(original: usize) {
        if original != 0 {
            ORIGINAL.store(original, Ordering::Release);
        }
    }

    /// Store the plan and the original trampoline after the patch is placed.
    pub fn arm(base: usize, plan: &StreamPlan, original: usize) -> bool {
        if original == 0 || base == 0 {
            return false;
        }
        let planned: Vec<PlannedFile> = plan
            .entries
            .iter()
            .map(|entry| PlannedFile {
                model_name: entry.model_name.clone(),
                model_key: entry.model_key,
                path: entry.path.to_string_lossy().into_owned(),
            })
            .collect();
        if planned.is_empty() {
            return false;
        }
        match PLANNED.lock() {
            Ok(mut slot) => *slot = planned,
            Err(_) => return false,
        }
        if let Ok(mut slot) = BOUND.lock() {
            slot.clear();
        }
        GAME_BASE.store(base, Ordering::Release);
        publish_original(original);
        BIND_STATE.store(0, Ordering::Release);
        BIND_ATTEMPTS.store(0, Ordering::Release);
        ACTIVE.store(true, Ordering::Release);
        true
    }

    /// Read a checked pointer-sized value from game memory.
    unsafe fn read_ptr(address: usize) -> Option<usize> {
        let mut buf = [0u8; 8];
        if !crate::engine::read_game_bytes(address, &mut buf) {
            return None;
        }
        let value = usize::from_le_bytes(buf);
        crate::engine::valid_game_pointer(value).then_some(value)
    }

    /// Read a function pointer from a vtable slot.
    unsafe fn vtable_fn<T: Copy>(vtable: usize, offset: usize) -> Option<T> {
        let slot = vtable.checked_add(offset)?;
        let mut buf = [0u8; 8];
        if !crate::engine::read_game_bytes(slot, &mut buf) {
            return None;
        }
        let addr = usize::from_le_bytes(buf);
        if !crate::engine::valid_game_pointer(addr) {
            return None;
        }
        Some(std::mem::transmute_copy::<usize, T>(&addr))
    }

    /// Our detour on `strPackfileManager::RegisterStreamingFile`.
    pub extern "system" fn register_streaming_file_detour(
        out_str_index: *mut u32,
        handle: u32,
    ) -> *mut u32 {
        // SAFETY: ORIGINAL is the trampoline returned by the detour helper and
        // has the original function's signature.
        let original = ORIGINAL.load(Ordering::Acquire);
        if original == 0 {
            return out_str_index;
        }
        let original: RegisterStreamingFileFn = unsafe { std::mem::transmute(original) };
        let mut effective = handle;
        // Only packfile handles (collection id above 16) are looked up in the
        // stock collections; RawStreamer handles (collection 0) pass through.
        if (handle >> 16) != 0
            && ACTIVE.load(Ordering::Acquire)
            && crate::user_settings::mod_enabled()
        {
            // A panic must not unwind through this callback into game code.
            let intercepted = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| unsafe {
                intercept_handle(handle)
            }))
            .ok()
            .flatten();
            if let Some(raw) = intercepted {
                effective = raw;
            }
        }
        // SAFETY: the original function receives the same two arguments.
        unsafe { original(out_str_index, effective) }
    }

    /// Ask the game for the asset's `(type, hash32, hash64)` and return our
    /// RawStreamer handle when a replacement matches.
    unsafe fn intercept_handle(handle: u32) -> Option<u32> {
        if BIND_STATE.load(Ordering::Acquire) != 1 {
            try_bind();
        }
        if BIND_STATE.load(Ordering::Acquire) != 1 {
            return None;
        }
        let base = GAME_BASE.load(Ordering::Acquire);
        if base == 0 {
            return None;
        }
        let get_collection: GetCollectionFn =
            std::mem::transmute(base.checked_add(RVA_GET_COLLECTION)?);
        let registry = base.checked_add(RVA_FI_COLLECTION_REGISTRY)? as *mut std::ffi::c_void;
        let collection = get_collection(registry, handle);
        if collection.is_null() {
            return None;
        }
        let collection_addr = collection as usize;
        let vtable = read_ptr(collection_addr)?;
        let get_type_id: GetFileTypeIdFn = vtable_fn(vtable, VTABLE_GET_FILE_TYPE_ID)?;
        let get_hash32: GetHash32Fn = vtable_fn(vtable, VTABLE_GET_HASH32)?;
        let get_hash64: GetHash64Fn = vtable_fn(vtable, VTABLE_GET_HASH64)?;
        let type_id = get_type_id(collection, handle);
        if type_id >= INVALID_FILE_TYPE {
            return None;
        }
        let hash32 = get_hash32(collection, handle);
        let hash64 = get_hash64(collection, handle);
        if hash32 == 0 && hash64 == 0 {
            return None;
        }
        let bound = BOUND.lock().ok()?;
        bound
            .iter()
            .find(|entry| {
                entry.raw_idx != INVALID_RAW_ENTRY
                    && entry.type_id == type_id
                    && entry.hash32 == hash32
                    && entry.hash64 == hash64
            })
            .map(|entry| entry.raw_idx as u32)
    }

    /// Bind every planned file to RawStreamer once the singleton is ready.
    unsafe fn try_bind() {
        let Some(_bind_turn) = acquire_bind_turn(&BIND_STATE, &BIND_LOCK) else {
            return;
        };
        let base = GAME_BASE.load(Ordering::Acquire);
        if base == 0 {
            return;
        }
        let attempts = BIND_ATTEMPTS.fetch_add(1, Ordering::AcqRel);
        if attempts >= MAX_BIND_ATTEMPTS {
            BIND_STATE.store(2, Ordering::Release);
            crate::append_log(
                "stream override: RawStreamer was not ready or rejected every file; stock models stay",
            );
            return;
        }
        let Some(instance_slot) = base.checked_add(RVA_RAW_STREAMER_INSTANCE) else {
            return;
        };
        let Some(instance) = read_ptr(instance_slot) else {
            return;
        };
        let Some(vtable) = read_ptr(instance) else {
            return;
        };
        let Some(expected_vtable) = base.checked_add(RVA_RAW_STREAMER_VTABLE) else {
            return;
        };
        if vtable != expected_vtable {
            return;
        }
        let Some(get_entry): Option<GetEntryIndexFn> = vtable_fn(vtable, VTABLE_GET_ENTRY_INDEX)
        else {
            return;
        };
        let Some(get_hash32): Option<GetHash32Fn> = vtable_fn(vtable, VTABLE_GET_HASH32) else {
            return;
        };
        let Some(get_hash64): Option<GetHash64Fn> = vtable_fn(vtable, VTABLE_GET_HASH64) else {
            return;
        };
        let Some(get_type_id): Option<GetFileTypeIdFn> = vtable_fn(vtable, VTABLE_GET_FILE_TYPE_ID)
        else {
            return;
        };

        let planned = match PLANNED.lock() {
            Ok(list) => list.clone(),
            Err(_) => return,
        };
        let verbose = attempts == 0;
        let raw = instance as *mut std::ffi::c_void;
        let mut bound = Vec::new();
        for item in &planned {
            let Ok(c_path) = CString::new(item.path.as_bytes()) else {
                if verbose {
                    crate::append_log(&format!(
                        "stream override: path for {} has a NUL byte; ignored",
                        item.model_name
                    ));
                }
                continue;
            };
            let raw_idx = get_entry(raw, c_path.as_ptr());
            if raw_idx == INVALID_RAW_ENTRY {
                if verbose {
                    crate::append_log(&format!(
                        "stream override: RawStreamer refused {} for {} 0x{:016X}",
                        item.path, item.model_name, item.model_key
                    ));
                }
                continue;
            }
            let handle = raw_idx as u32;
            let type_id = get_type_id(raw, handle);
            if type_id >= INVALID_FILE_TYPE {
                if verbose {
                    crate::append_log(&format!(
                        "stream override: unknown file type for {}; ignored",
                        item.model_name
                    ));
                }
                continue;
            }
            let hash32 = get_hash32(raw, handle);
            let hash64 = get_hash64(raw, handle);
            if hash32 == 0 && hash64 == 0 {
                if verbose {
                    crate::append_log(&format!(
                        "stream override: zero hash for {}; ignored",
                        item.model_name
                    ));
                }
                continue;
            }
            bound.push(BoundEntry {
                raw_idx,
                type_id,
                hash32,
                hash64,
            });
        }
        if bound.is_empty() {
            return;
        }
        let count = bound.len();
        if let Ok(mut slot) = BOUND.lock() {
            *slot = bound;
        }
        BIND_STATE.store(1, Ordering::Release);
        crate::append_log(&format!(
            "stream override: bound {count} replacement file(s) to RawStreamer"
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::detour::DetourPlan;
    use crate::pattern::SliceImage;

    fn catalog() -> Vec<NamedModel> {
        vec![
            NamedModel {
                name: "w_at_pi_suppressor_01".to_string(),
                key: 0x70E9_9EEA_ABEE_0EC2,
            },
            NamedModel {
                name: "w_at_pi_muzzle_01".to_string(),
                key: 0x199B_965D_4F4A_FC9F,
            },
        ]
    }

    fn temp_root(tag: &str) -> PathBuf {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "bolt-on-stream-{tag}-{}-{stamp}",
            std::process::id()
        ));
        std::fs::create_dir_all(dir.join(STREAM_DIR_NAME)).unwrap();
        dir
    }

    fn write_stream(root: &Path, name: &str, bytes: &[u8]) {
        std::fs::write(root.join(STREAM_DIR_NAME).join(name), bytes).unwrap();
    }

    fn enabled(models: &[&str]) -> StreamSettings {
        StreamSettings {
            enabled: true,
            models: models.iter().map(|name| name.to_string()).collect(),
            warnings: Vec::new(),
        }
    }

    #[derive(Default)]
    struct FakeStreamApi {
        logs: Vec<String>,
        detours: Vec<(usize, usize)>,
        fail: bool,
        publish_calls: usize,
    }

    impl PluginApi for FakeStreamApi {
        fn log(&mut self, _level: LogLevel, message: &str) {
            self.logs.push(message.to_string());
        }

        fn register_switch(
            &mut self,
            _g: &str,
            _k: &str,
            _l: &str,
            _h: &str,
            _get: extern "C" fn() -> bool,
            _set: extern "C" fn(bool),
        ) {
        }

        fn detour(
            &mut self,
            target: usize,
            _plan: &DetourPlan,
            hook: usize,
            original_out: &mut usize,
        ) -> Result<(), String> {
            if self.fail {
                return Err("test failure".to_string());
            }
            self.detours.push((target, hook));
            *original_out = target + 0x100;
            Ok(())
        }

        fn detour_with_publish(
            &mut self,
            target: usize,
            plan: &DetourPlan,
            hook: usize,
            original_out: &mut usize,
            publish: &mut dyn FnMut(usize),
        ) -> Result<(), String> {
            self.detour(target, plan, hook, original_out)?;
            self.publish_calls += 1;
            publish(*original_out);
            Ok(())
        }
    }

    fn image_with(pattern: &[u8]) -> Vec<u8> {
        let mut image = vec![0xCCu8; RVA_REGISTER_STREAMING_FILE + 64];
        image[RVA_REGISTER_STREAMING_FILE..RVA_REGISTER_STREAMING_FILE + pattern.len()]
            .copy_from_slice(pattern);
        image
    }

    #[test]
    fn config_defaults_to_off_and_parses_models() {
        let text = "family = \"rifle\"\n[items]\nmuzzle = \"muzzle.suppressor\"\n";
        let settings = parse_stream_settings(text).unwrap();
        assert!(!settings.enabled);
        assert!(settings.models.is_empty());
        assert!(settings.warnings.is_empty());

        let text = r#"
family = "rifle"
[stream_overrides]
# master switch
enabled = true
models = ["w_at_pi_suppressor_01", "W_AT_PI_MUZZLE_01", ""]
unknown_key = 1
[items]
muzzle = "muzzle.suppressor"
"#;
        let settings = parse_stream_settings(text).unwrap();
        assert!(settings.enabled);
        assert_eq!(
            settings.models,
            vec!["w_at_pi_suppressor_01", "w_at_pi_muzzle_01"]
        );
        assert!(settings.warnings.iter().any(|w| w.contains("unknown_key")));
        assert!(parse_stream_settings("[stream_overrides]\nenabled = maybe\n").is_err());

        // A UTF-8 BOM on the first line must not hide the section header.
        let with_bom = "\u{feff}[stream_overrides]\nenabled = true\nmodels = [\"w_at_pi_suppressor_01\"]\n";
        let settings = parse_stream_settings(with_bom).unwrap();
        assert!(settings.enabled);
        assert_eq!(settings.models, vec!["w_at_pi_suppressor_01"]);
    }

    #[test]
    fn maps_a_stream_file_to_its_stock_model_key() {
        let root = temp_root("map");
        write_stream(&root, "w_at_pi_suppressor_01.zdr", b"RSC8data");
        let plan = build_plan(
            Some(&root),
            &enabled(&["w_at_pi_suppressor_01"]),
            &catalog(),
        );
        assert_eq!(plan.state(), PlanState::Ready);
        assert_eq!(plan.entries.len(), 1);
        assert_eq!(plan.entries[0].model_name, "w_at_pi_suppressor_01");
        assert_eq!(plan.entries[0].model_key, 0x70E9_9EEA_ABEE_0EC2);
        assert_eq!(
            plan.entries[0].model_key,
            crate::model_key::model_key64("w_at_pi_suppressor_01")
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn off_and_empty_folder_do_nothing() {
        let root = temp_root("empty");
        let off = build_plan(Some(&root), &StreamSettings::default(), &catalog());
        assert_eq!(off.state(), PlanState::Disabled);

        let plan = build_plan(
            Some(&root),
            &enabled(&["w_at_pi_suppressor_01"]),
            &catalog(),
        );
        assert_eq!(plan.state(), PlanState::NothingToInstall);
        assert!(plan.entries.is_empty());
        assert!(plan
            .warnings
            .iter()
            .any(|w| w.contains("no replacement file")));

        let missing_dir = temp_root("nodir");
        std::fs::remove_dir_all(missing_dir.join(STREAM_DIR_NAME)).unwrap();
        let plan = build_plan(
            Some(&missing_dir),
            &enabled(&["w_at_pi_suppressor_01"]),
            &catalog(),
        );
        assert_eq!(plan.state(), PlanState::NothingToInstall);
        assert!(plan.warnings.iter().any(|w| w.contains("does not exist")));
        let _ = std::fs::remove_dir_all(root);
        let _ = std::fs::remove_dir_all(missing_dir);
    }

    #[test]
    fn unlisted_unknown_empty_and_bad_files_are_left_out() {
        let root = temp_root("bad");
        write_stream(&root, "w_at_pi_suppressor_01.zdr", b"RSC8");
        write_stream(&root, "w_at_pi_muzzle_01.zdr", b"");
        write_stream(&root, "unknown_model.zdr", b"RSC8");
        write_stream(&root, "notes.txt", b"ignored");
        write_stream(&root, "foo.glb", b"glTF");

        let plan = build_plan(
            Some(&root),
            &enabled(&["w_at_pi_suppressor_01", "w_at_pi_muzzle_01", "w_at_unknown"]),
            &catalog(),
        );
        assert_eq!(plan.state(), PlanState::Ready);
        // Only the suppressor (listed, present, non-empty) is active.
        assert_eq!(plan.entries.len(), 1);
        assert_eq!(plan.entries[0].model_name, "w_at_pi_suppressor_01");
        let joined = plan.warnings.join("\n");
        assert!(
            joined.contains("w_at_pi_muzzle_01.zdr is empty"),
            "{joined}"
        );
        assert!(
            joined.contains("does not match a known stock model"),
            "{joined}"
        );
        assert!(joined.contains("foo.glb"), "{joined}");
        assert!(!joined.contains("notes.txt"), "{joined}");

        // A file that exists but is not listed in the config is never active.
        let plan = build_plan(Some(&root), &enabled(&[]), &catalog());
        assert_eq!(plan.state(), PlanState::NothingToInstall);
        assert!(plan.entries.is_empty());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn feature_off_installs_nothing_even_with_files_present() {
        let root = temp_root("offinstall");
        write_stream(&root, "w_at_pi_suppressor_01.zdr", b"RSC8");
        let plan = build_plan(Some(&root), &StreamSettings::default(), &catalog());
        let image = image_with(&REGISTER_PROLOGUE);
        let slice = SliceImage { bytes: &image };
        let mut api = FakeStreamApi::default();
        let outcome = install_with(&mut api, &slice, 0x1_4000_0000, &plan, 0x5000);
        assert_eq!(outcome, HookOutcome::Off);
        assert!(api.detours.is_empty(), "nothing may be installed when off");
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn right_pattern_places_one_detour_and_wrong_pattern_disables_only_override() {
        let root = temp_root("pattern");
        write_stream(&root, "w_at_pi_suppressor_01.zdr", b"RSC8");
        let plan = build_plan(
            Some(&root),
            &enabled(&["w_at_pi_suppressor_01"]),
            &catalog(),
        );
        let base = 0x1_4000_0000usize;

        let good = image_with(&REGISTER_PROLOGUE);
        let slice = SliceImage { bytes: &good };
        let mut api = FakeStreamApi::default();
        let outcome = install_with(&mut api, &slice, base, &plan, 0x5000);
        assert_eq!(
            api.publish_calls, 1,
            "stream detour must publish its original before returning: {:?}",
            api.logs
        );
        #[cfg(windows)]
        {
            // The callback is real on Windows, so arming uses the fake original.
            assert_eq!(outcome, HookOutcome::Installed, "{:?}", api.logs);
        }
        #[cfg(not(windows))]
        {
            assert_eq!(outcome, HookOutcome::Installed);
            assert_eq!(
                api.detours,
                vec![(base + RVA_REGISTER_STREAMING_FILE, 0x5000)]
            );
            assert!(api
                .logs
                .iter()
                .any(|line| line.contains("stream override hook placement")));
        }
        let _ = outcome;

        // Wrong prologue byte at the hook RVA: no detour, one clear line.
        let mut bad = image_with(&REGISTER_PROLOGUE);
        bad[RVA_REGISTER_STREAMING_FILE] = 0x55;
        let slice = SliceImage { bytes: &bad };
        let mut api = FakeStreamApi::default();
        let outcome = install_with(&mut api, &slice, base, &plan, 0x5000);
        assert_eq!(outcome, HookOutcome::PatternMismatch);
        assert!(api.detours.is_empty());
        let scan_lines = api
            .logs
            .iter()
            .filter(|line| line.contains("stream override hook scan failed"))
            .count();
        assert_eq!(scan_lines, 1, "{:?}", api.logs);
        assert!(api.logs[0].contains("+0x258E220"), "{:?}", api.logs);

        // Missing bytes (short fake image): same guarded refusal.
        let short = vec![0u8; 4];
        let slice = SliceImage { bytes: &short };
        let mut api = FakeStreamApi::default();
        let outcome = install_with(&mut api, &slice, base, &plan, 0x5000);
        assert_eq!(outcome, HookOutcome::PatternMismatch);
        assert!(api.detours.is_empty());

        // Detour placement failure: override off, mod keeps running.
        let slice = SliceImage { bytes: &good };
        let mut api = FakeStreamApi {
            fail: true,
            ..FakeStreamApi::default()
        };
        let outcome = install_with(&mut api, &slice, base, &plan, 0x5000);
        assert_eq!(outcome, HookOutcome::InstallFailed);
        assert!(api
            .logs
            .iter()
            .any(|line| line.contains("mod keeps running")));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn invalid_or_wrapping_base_never_places_a_stream_hook() {
        let root = temp_root("badbase");
        write_stream(&root, "w_at_pi_suppressor_01.zdr", b"RSC8");
        let plan = build_plan(
            Some(&root),
            &enabled(&["w_at_pi_suppressor_01"]),
            &catalog(),
        );
        let image = image_with(&REGISTER_PROLOGUE);
        let slice = SliceImage { bytes: &image };
        for base in [0usize, usize::MAX - RVA_REGISTER_STREAMING_FILE + 1] {
            let mut api = FakeStreamApi::default();
            let outcome = install_with(&mut api, &slice, base, &plan, 0x5000);
            assert_eq!(outcome, HookOutcome::PlanFailed, "base {base:#x}");
            assert!(api.detours.is_empty(), "base {base:#x}: {:?}", api.detours);
            let logs = api.logs.join("\n");
            assert!(logs.contains("stream override hook scan failed"), "{logs}");
            assert!(logs.contains("mod keeps running"), "{logs}");
        }
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn enabled_with_no_files_never_places_a_hook() {
        let root = temp_root("nofiles");
        let plan = build_plan(
            Some(&root),
            &enabled(&["w_at_pi_suppressor_01"]),
            &catalog(),
        );
        let image = image_with(&REGISTER_PROLOGUE);
        let slice = SliceImage { bytes: &image };
        let mut api = FakeStreamApi::default();
        let outcome = install_with(&mut api, &slice, 0x1_4000_0000, &plan, 0x5000);
        assert_eq!(outcome, HookOutcome::NothingToInstall);
        assert!(api.detours.is_empty());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn concurrent_stream_bind_attempts_serialize_once() {
        let state = AtomicU8::new(0);
        let lock = Mutex::new(());
        let barrier = std::sync::Barrier::new(8);
        std::thread::scope(|scope| {
            let mut handles = Vec::new();
            for _ in 0..8 {
                handles.push(scope.spawn(|| {
                    barrier.wait();
                    if let Some(_turn) = acquire_bind_turn(&state, &lock) {
                        std::thread::sleep(std::time::Duration::from_millis(5));
                        state.store(1, Ordering::Release);
                        return true;
                    }
                    false
                }));
            }
            let mut winners = 0usize;
            for handle in handles {
                if handle.join().unwrap() {
                    winners += 1;
                }
            }
            assert_eq!(winners, 1, "more than one thread entered bind");
        });
        assert_eq!(state.load(Ordering::Acquire), 1);
        assert!(acquire_bind_turn(&state, &lock).is_none());
    }

    #[test]
    fn selfcheck_line_reports_installed_file_and_fallback() {
        // Pure state descriptions, independent of any live hook.
        let root = temp_root("describe");
        write_stream(&root, "w_at_pi_suppressor_01.zdr", b"RSC8");
        let plan = build_plan(
            Some(&root),
            &enabled(&["w_at_pi_suppressor_01"]),
            &catalog(),
        );
        let image = image_with(&REGISTER_PROLOGUE);
        let slice = SliceImage { bytes: &image };
        let mut api = FakeStreamApi::default();
        #[cfg(not(windows))]
        {
            let outcome = install_with(&mut api, &slice, 0x1_4000_0000, &plan, 0x5000);
            assert_eq!(outcome, HookOutcome::Installed);
            let hit = selfcheck_line("w_at_pi_suppressor_01", 0x70E9_9EEA_ABEE_0EC2);
            assert!(hit.contains("installed=yes"), "{hit}");
            assert!(hit.contains("file=present"), "{hit}");
            assert!(hit.contains("will_use=our mesh"), "{hit}");
            let miss = selfcheck_line("w_at_pi_muzzle_01", 0x199B_965D_4F4A_FC9F);
            assert!(miss.contains("file=absent"), "{miss}");
            assert!(miss.contains("will_use=stock model"), "{miss}");
            assert!(miss.contains("not enabled"), "{miss}");
        }
        #[cfg(windows)]
        {
            let _ = (&mut api, &slice, &plan);
            let line = selfcheck_line("w_at_pi_suppressor_01", 0x70E9_9EEA_ABEE_0EC2);
            assert!(line.contains("will_use="), "{line}");
        }
        // Off state always says stock model.
        let off_plan = build_plan(Some(&root), &StreamSettings::default(), &catalog());
        record_state(&off_plan, HookOutcome::Off);
        let off = selfcheck_line("w_at_pi_suppressor_01", 0x70E9_9EEA_ABEE_0EC2);
        assert!(off.contains("installed=no"), "{off}");
        assert!(off.contains("file=absent"), "{off}");
        assert!(off.contains("will_use=stock model"), "{off}");
        assert!(off.contains("override off"), "{off}");
        assert_eq!(disabled_for_mod_off(), HookOutcome::Off);
        let _ = std::fs::remove_dir_all(root);
    }
}
