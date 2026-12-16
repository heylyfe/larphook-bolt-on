// SPDX-License-Identifier: GPL-3.0-or-later
//! The real game host for stock LarpCity running through BBC-mods.
//!
//! On Windows the checked detours are placed by `hooks` and `detour`:
//! * `WeaponStatWriter` on `SetCurrentPedWeapon`
//! * `WeaponSpecLookup` on `FindWeaponSpec`
//! * `ShotEvent` on `InitWpnRef`
//! * `GunModelSwap` on `LookupModelByKey`
//!
//! The host reads the equipped weapon hash through the verified
//! `CPedWeaponManager` chain (`base+0x0AB56E38`, `ped + 0x10B8`, `+0x368`). Shot
//! events and model lookups come from the hooks. The real gun box comes from
//! the last `LookupModelByKey` result (`CBaseModelInfo +0x30` / `+0x40`).
//! Attachment parts are spawned as `CObject`s with BBC-mods' checked calls and
//! moved with `SetEntityMatrixFast` every frame. The 16-byte `EntityRef16` is
//! resolved with an inverse of `EntityToRef16` derived at runtime by
//! disassembling the verified function bytes with iced-x86. If the code does
//! not expose a safe pool base, stride and mask, the host turns the handle
//! path off once and keeps running.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::attach;
use crate::audio;
use crate::glb::GunModel;
use crate::hooks::{self, VerifyReport, FEATURE_ATTACHMENTS, FEATURE_MODEL, FEATURE_SOUND_EVENTS};
use crate::host::{
    platform_key_down, AttachError, GunPose, Host, LogLevel, ModelSwap, SoundChannel, EVENT_RELOAD,
    EVENT_SHOT, UNSUPPORTED,
};
use crate::model_key::{self, NamedModel};
use crate::ref16::{self, Ref16Error, Ref16Layout};
use crate::sdk;
use crate::shape::GunBounds;
use crate::sound::{gun_id_for_weapon_hash, gun_name_for_id, GUN_CLIP_NAMES};
use crate::weapon::{WeaponState, WEAPON_EQUIPPED};

const RVA_PLAYER_PED: usize = 0x0AB5_6E38;
#[cfg(windows)]
const PED_WEAPON_MGR_OFF: usize = 0x10B8;
#[cfg(windows)]
const WEAPON_MGR_SELECTED_HASH_OFF: usize = 0x368;

const NO_MODEL: u32 = 0x003F_FFFF;
const DEFAULT_INTERIOR: u32 = 0xFFFC_FFFF;
const RVA_STR_REQ_TAG: usize = 0x0AAE_B6EC;

const RVA_GET_CUR_WPN_ENT: usize = 0x0213_CE40;
/// GTA VI entity -> CBaseModelInfo* at +0x20, model key64 at +0x60.
const ENTITY_MODEL_INFO_OFF: usize = 0x20;
const MODEL_INFO_KEY64_OFF: usize = 0x60;
const ENTRY_GET_CUR_WPN_ENT: &[u8] = &[0x56, 0x57, 0x48, 0x83, 0xEC, 0x28, 0x48, 0x85, 0xD2, 0x48];
const RVA_ENTITY_TO_REF16: usize = 0x002A_6520;
const ENTRY_ENTITY_TO_REF16: &[u8] = &[0x41, 0x56, 0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x38];
const RVA_GET_ENTITY_SKELETON: usize = 0x04E2_58A0;
const ENTRY_GET_ENTITY_SKELETON: &[u8] = &[
    0x56, 0x48, 0x83, 0xEC, 0x20, 0x48, 0x89, 0xCE, 0xE8, 0x43, 0x00, 0x00,
];
const RVA_GET_BONE_IDX_FROM_TAG: usize = 0x0007_46E0;
const ENTRY_GET_BONE_IDX_FROM_TAG: &[u8] = &[
    0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53,
];
const RVA_GET_ENTITY_BONE_POS: usize = 0x00AA_A700;
const ENTRY_GET_ENTITY_BONE_POS: &[u8] = &[
    0x41, 0x56, 0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x58, 0x4C, 0x89, 0xC6,
];
const RVA_SET_ENTITY_MATRIX_FAST: usize = 0x0011_D0A0;
const ENTRY_SET_ENTITY_MATRIX_FAST: &[u8] =
    &[0xC5, 0xFC, 0x10, 0x02, 0xC5, 0xFC, 0x10, 0x4A, 0x20, 0xC5];
const RVA_LOOKUP_MODEL_BY_KEY: usize = 0x000B_F810;
const ENTRY_LOOKUP_MODEL_BY_KEY: &[u8] =
    &[0x56, 0x57, 0x55, 0x53, 0x48, 0x85, 0xC9, 0x74, 0x4B, 0x44];
const RVA_COBJ_DATA_INIT: usize = 0x0068_DE80;
const ENTRY_COBJ_DATA_INIT: &[u8] = &[0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x20, 0xC5, 0xFA, 0x10];
const RVA_COBJ_CREATE_SYNC: usize = 0x00BE_1DF0;
const ENTRY_COBJ_CREATE_SYNC: &[u8] = &[0x41, 0x57, 0x41, 0x56, 0x56, 0x57, 0x55, 0x53, 0x48, 0x81];
const RVA_COBJ_ADD_WORLD_SYNC: usize = 0x00BA_2920;
const ENTRY_COBJ_ADD_WORLD_SYNC: &[u8] =
    &[0x41, 0x56, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xEC, 0x50];
const RVA_GAMEWORLD_ADD: usize = 0x0509_C0B0;
const ENTRY_GAMEWORLD_ADD: &[u8] = &[0x48, 0x83, 0xEC, 0x58, 0x31, 0xC0, 0x44, 0x88];
const RVA_QUEUE_DESTROY_OBJECT: usize = 0x009E_A7E0;
const ENTRY_QUEUE_DESTROY_OBJECT: &[u8] =
    &[0x56, 0x48, 0x83, 0xEC, 0x20, 0x48, 0x89, 0xCE, 0x8B, 0x89];
const RVA_MODEL_REQ_REQUEST: usize = 0x016F_74F0;
const ENTRY_MODEL_REQ_REQUEST: &[u8] =
    &[0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x60, 0x48, 0x89, 0xD3];
const RVA_MODEL_REQ_HAS_LOADED: usize = 0x0207_8B00;
const ENTRY_MODEL_REQ_HAS_LOADED: &[u8] =
    &[0x0F, 0xB6, 0x41, 0x14, 0x83, 0xF8, 0x01, 0x75, 0x09, 0x48];
const RVA_STR_REQ_MODEL: usize = 0x007A_0F90;
const ENTRY_STR_REQ_MODEL: &[u8] = &[0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57];

enum Ref16State {
    Pending,
    Active(Ref16Layout),
    Off,
}

pub struct GameHost {
    pub base: usize,
    pub weapon_functions_verified: bool,
    pub model_functions_verified: bool,
    pub sound_events_verified: bool,
    last_lmb: bool,
    last_reload_key: bool,
    model_note_logged: bool,
    missing_natives: BTreeSet<&'static str>,
    model_stream_key: u64,
    model_stream_stage1: bool,
    model_stream_ityp: [u8; 0x20],
    model_stream_drawable: u32,
    model_stream_drawable_requested: bool,
    ref16_state: Ref16State,
    pending_handle_message: Option<String>,
    model_keys_logged: bool,
    equipped_model_key_logged: bool,
    game_build: String,
}

impl GameHost {
    pub fn new(base: usize, report: &VerifyReport) -> Self {
        Self {
            base,
            weapon_functions_verified: report.feature_ready(FEATURE_ATTACHMENTS),
            model_functions_verified: report.feature_ready(FEATURE_MODEL),
            sound_events_verified: report.feature_ready(FEATURE_SOUND_EVENTS),
            last_lmb: false,
            last_reload_key: false,
            model_note_logged: false,
            missing_natives: BTreeSet::new(),
            model_stream_key: 0,
            model_stream_stage1: false,
            model_stream_ityp: [0u8; 0x20],
            model_stream_drawable: 0,
            model_stream_drawable_requested: false,
            ref16_state: Ref16State::Pending,
            pending_handle_message: None,
            model_keys_logged: false,
            equipped_model_key_logged: false,
            game_build: detect_game_build(),
        }
    }

    /// Check a BBC-mods call entry before using its RVA. A mismatch is the
    /// same as a missing call and never reaches an unsafe call.
    fn verified_call(
        &self,
        name: &'static str,
        rva: usize,
        entry: &[u8],
    ) -> Result<usize, AttachError> {
        if self.base == 0 {
            return Err(AttachError::Missing(name));
        }
        let Some(address) = self.base.checked_add(rva) else {
            return Err(AttachError::Missing(name));
        };
        let mut bytes = vec![0u8; entry.len()];
        if !read_game_bytes(address, &mut bytes) || bytes != entry {
            return Err(AttachError::Missing(name));
        }
        Ok(address)
    }

    fn local_player_ped(&self) -> Option<usize> {
        let (ped, _) = hooks::selected_weapon();
        if ped >= 0x1_0000 {
            return Some(ped);
        }
        let ped = read_usize(self.base.checked_add(RVA_PLAYER_PED)?)?;
        (ped >= 0x1_0000).then_some(ped)
    }

    fn entity_interior(&self, entity: usize) -> u32 {
        if entity < 0x1_0000 {
            return DEFAULT_INTERIOR;
        }
        match read_u32(entity.wrapping_add(0xA0)) {
            Some(0) | None => DEFAULT_INTERIOR,
            Some(location) => location,
        }
    }

    /// Disassemble the verified `EntityToRef16` function bytes with iced-x86
    /// and derive the pool base, stride and index mask from the code itself.
    fn derive_ref16_layout(&self) -> Result<Ref16Layout, Ref16Error> {
        let address = self
            .verified_call("EntityToRef16", RVA_ENTITY_TO_REF16, ENTRY_ENTITY_TO_REF16)
            .map_err(|_| Ref16Error::Layout)?;
        let mut code = vec![0u8; 512];
        let mut got = 0usize;
        for size in [512usize, 256, 128, 64, 32] {
            if read_game_bytes(address, &mut code[..size]) {
                got = size;
                break;
            }
        }
        if got < ENTRY_ENTITY_TO_REF16.len() {
            return Err(Ref16Error::Read);
        }
        let memory = GameMemory { base: self.base };
        ref16::analyze(&code[..got], address, &memory)
    }

    /// Replace the missing `EntityRef16ToEntity` call with the inverse derived
    /// from the game's own `EntityToRef16` code. Every failure turns the path
    /// off so the runtime logs `handle: path off` once and keeps running.
    fn resolve_ref16(&mut self, ref16: [u64; 2]) -> Result<usize, AttachError> {
        let layout = match std::mem::replace(&mut self.ref16_state, Ref16State::Off) {
            Ref16State::Off => return Err(AttachError::HandleOff),
            Ref16State::Active(layout) => layout,
            Ref16State::Pending => match self.derive_ref16_layout() {
                Ok(layout) => {
                    self.pending_handle_message = Some(layout.pool_line());
                    self.ref16_state = Ref16State::Active(layout.clone());
                    layout
                }
                Err(_) => {
                    self.ref16_state = Ref16State::Off;
                    return Err(AttachError::HandleOff);
                }
            },
        };
        let memory = GameMemory { base: self.base };
        match layout.resolve(ref16, &memory) {
            Ok(entity) => {
                self.ref16_state = Ref16State::Active(layout);
                Ok(entity)
            }
            Err(_) => {
                self.ref16_state = Ref16State::Off;
                Err(AttachError::HandleOff)
            }
        }
    }

    fn note_equipped_model_key(&mut self, key: u64) {
        if !self.equipped_model_key_logged {
            self.equipped_model_key_logged = true;
            self.log(
                LogLevel::Info,
                &format!("model key: equipped gun 0x{key:016X}"),
            );
        }
    }

    /// Resolve the current weapon entity from `GetCurWpnEnt` and the derived
    /// `EntityRef16` inverse. Both the pose path and the gun model key path
    /// use the same checked call.
    fn current_weapon_entity(&mut self) -> Result<usize, AttachError> {
        let ped = self.local_player_ped().ok_or(AttachError::Code(1))?;
        let get_wpn =
            self.verified_call("GetCurWpnEnt", RVA_GET_CUR_WPN_ENT, ENTRY_GET_CUR_WPN_ENT)?;
        let mut ref16 = [0u64; 2];
        // SAFETY: entry bytes matched BBC-mods' checked 1.0.2.1 table.
        let get_wpn_fn: extern "win64" fn(*mut [u64; 2], usize, u32) =
            unsafe { std::mem::transmute(get_wpn) };
        get_wpn_fn(&mut ref16, ped, 0);
        if ref16[0] == 0 && ref16[1] == 0 {
            return Err(AttachError::Code(1));
        }
        self.resolve_ref16(ref16)
    }

    fn lookup_model_key(
        &self,
        key: u64,
        allow_non_resident: bool,
    ) -> Result<Option<(u32, usize)>, AttachError> {
        let address = self.verified_call(
            "LookupModelByKey",
            RVA_LOOKUP_MODEL_BY_KEY,
            ENTRY_LOOKUP_MODEL_BY_KEY,
        )?;
        // SAFETY: entry bytes matched BBC-mods' checked 1.0.2.1 table.
        let f: extern "win64" fn(u64, *mut u32, u8) -> usize =
            unsafe { std::mem::transmute(address) };
        let mut idx = NO_MODEL;
        let info = f(key, &mut idx, u8::from(allow_non_resident));
        let idx = idx & NO_MODEL;
        Ok((info >= 0x1_0000 && idx != NO_MODEL).then_some((idx, info)))
    }

    /// Request the two streaming stages used by BBC-mods' chainsaw object
    /// spawn. The caller retries creation on the next worker tick.
    fn request_model_stream(&mut self, key: u64) -> Result<(), AttachError> {
        if self.model_stream_key != key {
            self.model_stream_key = key;
            self.model_stream_stage1 = false;
            self.model_stream_ityp = [0u8; 0x20];
            self.model_stream_drawable = 0;
            self.model_stream_drawable_requested = false;
        }
        let req_address = self.verified_call(
            "ModelReqRequest",
            RVA_MODEL_REQ_REQUEST,
            ENTRY_MODEL_REQ_REQUEST,
        )?;
        if !self.model_stream_stage1 {
            // SAFETY: entry bytes matched BBC-mods' checked 1.0.2.1 table.
            unsafe {
                std::ptr::write_unaligned(
                    self.model_stream_ityp.as_mut_ptr().add(0x08) as *mut u16,
                    1u16,
                );
            }
            let f: extern "win64" fn(*mut u8, u64) -> u8 =
                unsafe { std::mem::transmute(req_address) };
            let _ = f(self.model_stream_ityp.as_mut_ptr(), key);
            self.model_stream_stage1 = true;
        }
        let Some((model_idx, _)) = self.lookup_model_key(key, true)? else {
            return Ok(());
        };
        if !self.model_stream_drawable_requested {
            let str_address =
                self.verified_call("StrReqModel", RVA_STR_REQ_MODEL, ENTRY_STR_REQ_MODEL)?;
            let zero_u32 = 0u32;
            let zero_u128 = [0u8; 16];
            // SAFETY: entry bytes matched BBC-mods' checked 1.0.2.1 table.
            let f: extern "win64" fn(
                *mut u32,
                *const u32,
                usize,
                *const u32,
                u8,
                u8,
                u8,
                *const [u8; 16],
            ) = unsafe { std::mem::transmute(str_address) };
            f(
                &mut self.model_stream_drawable,
                &model_idx,
                self.base.wrapping_add(RVA_STR_REQ_TAG),
                &zero_u32,
                0x16,
                1,
                0,
                &zero_u128,
            );
            self.model_stream_drawable_requested = true;
        }
        Ok(())
    }

    fn model_stream_ready(&self) -> Result<bool, AttachError> {
        let address = self.verified_call(
            "ModelReqHasLoaded",
            RVA_MODEL_REQ_HAS_LOADED,
            ENTRY_MODEL_REQ_HAS_LOADED,
        )?;
        // SAFETY: entry bytes matched BBC-mods' checked 1.0.2.1 table.
        let f: extern "win64" fn(*const u8) -> u8 = unsafe { std::mem::transmute(address) };
        Ok(f(self.model_stream_ityp.as_ptr()) != 0 && (self.model_stream_drawable & 0x8000) != 0)
    }

    /// One plain line per native that was looked for and is not in the game.
    fn note_missing_native(&mut self, name: &'static str) {
        if self.missing_natives.insert(name) {
            self.log(LogLevel::Warn, &format!("native missing: {name}"));
        }
    }
}

#[cfg(windows)]
pub(crate) fn read_game_bytes(address: usize, out: &mut [u8]) -> bool {
    if address < 0x1_0000 || out.is_empty() {
        return false;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GetCurrentProcess() -> isize;
        fn ReadProcessMemory(
            process: isize,
            address: *const u8,
            buffer: *mut u8,
            size: usize,
            read: *mut usize,
        ) -> i32;
    }
    let mut read = 0usize;
    // SAFETY: read-only check of a game pointer; buffer is valid for out.len().
    let ok = unsafe {
        ReadProcessMemory(
            GetCurrentProcess(),
            address as *const u8,
            out.as_mut_ptr(),
            out.len(),
            &mut read,
        )
    };
    ok != 0 && read == out.len()
}

#[cfg(not(windows))]
pub(crate) fn read_game_bytes(_address: usize, _out: &mut [u8]) -> bool {
    false
}

struct GameMemory {
    base: usize,
}

impl ref16::Memory for GameMemory {
    fn read(&self, address: usize, out: &mut [u8]) -> bool {
        // Read-only checks of the mapped title image and heap; never writes.
        let _ = self.base;
        read_game_bytes(address, out)
    }
}

fn read_u32(address: usize) -> Option<u32> {
    let mut bytes = [0u8; 4];
    if read_game_bytes(address, &mut bytes) {
        Some(u32::from_le_bytes(bytes))
    } else {
        None
    }
}

fn read_usize(address: usize) -> Option<usize> {
    let mut bytes = [0u8; std::mem::size_of::<usize>()];
    if read_game_bytes(address, &mut bytes) {
        Some(usize::from_le_bytes(bytes))
    } else {
        None
    }
}

fn read_u64(address: usize) -> Option<u64> {
    let mut bytes = [0u8; 8];
    if read_game_bytes(address, &mut bytes) {
        Some(u64::from_le_bytes(bytes))
    } else {
        None
    }
}

/// Read the verified `CEntity` matrix at `+0x40` into a world pose. This is
/// the same layout `gun_pose` uses for the held gun and `attach_pose` uses to
/// read back a spawned part object.
fn read_entity_pose(entity: usize) -> Option<GunPose> {
    let mut raw = [0u8; 64];
    let matrix_at = entity.checked_add(0x40)?;
    if !read_game_bytes(matrix_at, &mut raw) {
        return None;
    }
    let mut columns = [[0.0f32; 4]; 4];
    for (column, values) in columns.iter_mut().enumerate() {
        for (row, value) in values.iter_mut().enumerate() {
            let at = (column * 4 + row) * 4;
            *value = f32::from_le_bytes(raw[at..at + 4].try_into().unwrap());
        }
    }
    attach::pose_from_columns(columns)
}

#[cfg(windows)]
fn detect_game_build() -> String {
    use std::ffi::{c_char, c_void};
    use std::os::windows::ffi::OsStrExt;

    const FALLBACK: &str = "unknown (hooks verified for 1.0.2.1)";
    let Ok(exe) = std::env::current_exe() else {
        return FALLBACK.to_string();
    };
    let path: Vec<u16> = exe
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let name = exe
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "game".to_string());

    #[link(name = "kernel32")]
    extern "system" {
        fn LoadLibraryW(name: *const u16) -> usize;
        fn GetProcAddress(module: usize, name: *const c_char) -> usize;
        fn FreeLibrary(module: usize) -> i32;
    }

    let version_dll: Vec<u16> = "version.dll"
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    // SAFETY: LoadLibraryW loads a system DLL by a NUL-terminated wide string.
    let module = unsafe { LoadLibraryW(version_dll.as_ptr()) };
    if module == 0 {
        return FALLBACK.to_string();
    }
    let proc = |symbol: &[u8]| -> usize {
        // SAFETY: GetProcAddress reads a NUL-terminated symbol name.
        unsafe { GetProcAddress(module, symbol.as_ptr().cast::<c_char>()) }
    };
    let size_ptr = proc(b"GetFileVersionInfoSizeW\0");
    let info_ptr = proc(b"GetFileVersionInfoW\0");
    let query_ptr = proc(b"VerQueryValueW\0");

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct VsFixedFileInfo {
        signature: u32,
        struct_version: u32,
        file_version_ms: u32,
        file_version_ls: u32,
        product_version_ms: u32,
        product_version_ls: u32,
        flags_mask: u32,
        flags: u32,
        os: u32,
        file_type: u32,
        subtype: u32,
        date_ms: u32,
        date_ls: u32,
    }

    let mut version = None;
    if size_ptr != 0 && info_ptr != 0 && query_ptr != 0 {
        type SizeFn = unsafe extern "system" fn(*const u16, *mut u32) -> u32;
        type InfoFn = unsafe extern "system" fn(*const u16, u32, u32, *mut u8) -> i32;
        type QueryFn =
            unsafe extern "system" fn(*mut u8, u32, *const u16, *mut *mut c_void, *mut u32) -> i32;
        // SAFETY: the symbols are the version.dll functions named above.
        let size_fn: SizeFn = unsafe { std::mem::transmute(size_ptr) };
        // SAFETY: the symbols are the version.dll functions named above.
        let info_fn: InfoFn = unsafe { std::mem::transmute(info_ptr) };
        // SAFETY: the symbols are the version.dll functions named above.
        let query_fn: QueryFn = unsafe { std::mem::transmute(query_ptr) };
        let mut handle = 0u32;
        // SAFETY: path is a valid NUL-terminated wide string and handle is valid.
        let size = unsafe { size_fn(path.as_ptr(), &mut handle) };
        if size > 0 {
            let mut data = vec![0u8; size as usize];
            // SAFETY: data has the size returned for this file.
            let ok = unsafe { info_fn(path.as_ptr(), handle, size, data.as_mut_ptr()) };
            if ok != 0 {
                let root = [b'\\' as u16, 0];
                let mut value: *mut c_void = std::ptr::null_mut();
                let mut value_len = 0u32;
                // SAFETY: root is a valid wide sub-block name; query writes value/value_len.
                let ok = unsafe {
                    query_fn(
                        data.as_mut_ptr(),
                        handle,
                        root.as_ptr(),
                        &mut value,
                        &mut value_len,
                    )
                };
                if ok != 0 && !value.is_null() && value_len as usize >= 52 {
                    // SAFETY: query returned a VS_FIXEDFILEINFO block of at least 52 bytes.
                    let info = unsafe { std::ptr::read_unaligned(value.cast::<VsFixedFileInfo>()) };
                    if info.signature == 0xFEEF04BD {
                        version = Some(format!(
                            "{}.{}.{}.{}",
                            info.file_version_ms >> 16,
                            info.file_version_ms & 0xFFFF,
                            info.file_version_ls >> 16,
                            info.file_version_ls & 0xFFFF
                        ));
                    }
                }
            }
        }
    }
    // SAFETY: module was loaded above.
    unsafe { FreeLibrary(module) };
    match version {
        Some(version) => format!("{version} ({name})"),
        None => FALLBACK.to_string(),
    }
}

#[cfg(not(windows))]
fn detect_game_build() -> String {
    "not readable on this OS (hooks verified for 1.0.2.1)".to_string()
}

#[cfg(windows)]
fn equipped_hash_from_memory(base: usize) -> Option<u32> {
    if base == 0 {
        return None;
    }
    let ped = read_usize(base.checked_add(RVA_PLAYER_PED)?)?;
    if ped < 0x1_0000 {
        return None;
    }
    let manager = read_usize(ped.checked_add(PED_WEAPON_MGR_OFF)?)?;
    if manager < 0x1_0000 {
        return None;
    }
    let hash = read_u32(manager.checked_add(WEAPON_MGR_SELECTED_HASH_OFF)?)?;
    (hash != 0).then_some(hash)
}

#[cfg(not(windows))]
fn equipped_hash_from_memory(_base: usize) -> Option<u32> {
    None
}

impl Host for GameHost {
    fn log(&mut self, level: LogLevel, message: &str) {
        sdk::forward_log(level, message);
        crate::append_log(message);
    }

    fn has_weapon_hook(&self) -> bool {
        self.weapon_functions_verified
    }

    fn has_sound_hook(&self) -> bool {
        cfg!(windows)
    }

    fn has_model_hook(&self) -> bool {
        self.model_functions_verified
    }

    fn has_event_hook(&self) -> bool {
        self.sound_events_verified || cfg!(windows)
    }

    fn weapon_read(&mut self) -> Result<Option<WeaponState>, i32> {
        if !self.weapon_functions_verified {
            return Err(UNSUPPORTED);
        }
        let (ped, hooked_hash) = hooks::selected_weapon();
        let hash = if ped != 0 && hooked_hash != 0 {
            hooked_hash
        } else {
            equipped_hash_from_memory(self.base).unwrap_or(0)
        };
        if hash == 0 {
            return Ok(None);
        }
        // Only the equipped id is verified. The slot table and stat fields
        // still have no verified CWeaponInfo offsets, so leave those flags off.
        Ok(Some(WeaponState {
            weapon_id: hash,
            flags: WEAPON_EQUIPPED,
            ..WeaponState::default()
        }))
    }

    fn weapon_write(&mut self, _state: &WeaponState) -> Result<(), i32> {
        Err(UNSUPPORTED)
    }

    fn weapon_restore(&mut self, _weapon_id: u32) -> Result<(), i32> {
        Ok(())
    }

    fn sound_play(&mut self, path: &Path, _channel: SoundChannel, _volume: f32) -> Result<(), i32> {
        audio::play_wav(path)
    }

    fn gun_model(&mut self, weapon_id: u32) -> Option<GunModel> {
        if !self.model_functions_verified {
            return None;
        }
        let Some((key, info)) = hooks::last_model_lookup() else {
            self.note_missing_native("GET_ENTITY_MODEL");
            return None;
        };
        let Some((min, max)) = hooks::model_bounds_from_last_lookup() else {
            self.note_missing_native("GET_MODEL_DIMENSIONS");
            return None;
        };
        let bounds = GunBounds { min, max };
        self.note_equipped_model_key(key);
        self.log(
            LogLevel::Info,
            &format!(
                "game model: weapon {weapon_id} box {:.3} x {:.3} x {:.3} m from LookupModelByKey key=0x{key:016X} model_info=0x{info:X}",
                bounds.length(),
                bounds.height(),
                bounds.width()
            ),
        );
        // The model lookup gives the real box. It gives no attachment nodes;
        // the runtime places each part from the box edge and logs that fallback.
        self.note_missing_native("GET_ENTITY_BONE_COORDS");
        Some(GunModel {
            bounds,
            nodes: BTreeMap::new(),
        })
    }

    fn model_swap(&mut self, weapon_id: u32, model: &ModelSwap) -> Result<(), i32> {
        if !self.model_functions_verified {
            return Err(UNSUPPORTED);
        }
        if !self.model_note_logged {
            self.model_note_logged = true;
            let source = model
                .override_glb
                .as_ref()
                .map(|path| path.display().to_string())
                .unwrap_or_else(|| "game gun box".to_string());
            let modeled = model
                .placements
                .iter()
                .filter(|placement| placement.model_key.is_some())
                .count();
            let shapes = model.placements.len() - modeled;
            let line = format!(
                "fitted {modeled} game model(s) and {shapes} code shape fallback(s) for weapon {weapon_id} from {source}; spawn path creates one CObject per part (model lookups seen: {})",
                hooks::model_lookup_count()
            );
            self.log(LogLevel::Info, &line);
        }
        Ok(())
    }

    fn poll_events(&mut self) -> u32 {
        let mut events = hooks::take_events();
        // Reload still uses the safe R-key edge until a verified reload hook
        // exists. Shot uses the hook when it is placed; otherwise LMB is the
        // fallback.
        if !self.sound_events_verified && cfg!(windows) {
            let lmb = platform_key_down(0x01);
            if lmb && !self.last_lmb {
                events |= EVENT_SHOT;
            }
            self.last_lmb = lmb;
        }
        if cfg!(windows) {
            let reload = platform_key_down(0x52);
            if reload && !self.last_reload_key {
                self.note_missing_native("MAKE_PED_RELOAD");
                events |= EVENT_RELOAD;
            }
            self.last_reload_key = reload;
        }
        events
    }

    fn key_down(&mut self, vk: u32) -> bool {
        platform_key_down(vk)
    }

    fn gun_pose(&mut self, slot: &str) -> Result<GunPose, AttachError> {
        let gun = self.current_weapon_entity()?;
        let mut pose = read_entity_pose(gun).ok_or(AttachError::Code(3))?;
        let skeleton_call = self.verified_call(
            "GetEntitySkeleton",
            RVA_GET_ENTITY_SKELETON,
            ENTRY_GET_ENTITY_SKELETON,
        )?;
        // SAFETY: entry bytes matched BBC-mods' checked 1.0.2.1 table.
        let skeleton_fn: extern "win64" fn(usize) -> usize =
            unsafe { std::mem::transmute(skeleton_call) };
        let skeleton = skeleton_fn(gun);
        if skeleton < 0x1_0000 {
            return Err(AttachError::Code(4));
        }
        let tag = attach::joaat32(&format!("attach:{slot}"));
        let bone_idx_call = self.verified_call(
            "GetBoneIdxFromTag",
            RVA_GET_BONE_IDX_FROM_TAG,
            ENTRY_GET_BONE_IDX_FROM_TAG,
        )?;
        // SAFETY: entry bytes matched BBC-mods' checked 1.0.2.1 table.
        let bone_idx_fn: extern "win64" fn(usize, u32, *mut i32) -> u8 =
            unsafe { std::mem::transmute(bone_idx_call) };
        let mut bone_idx = -1i32;
        if bone_idx_fn(skeleton, tag, &mut bone_idx) == 0 || bone_idx < 0 {
            return Err(AttachError::Code(5));
        }
        let bone_pos_call = self.verified_call(
            "GetEntityBonePos",
            RVA_GET_ENTITY_BONE_POS,
            ENTRY_GET_ENTITY_BONE_POS,
        )?;
        // SAFETY: entry bytes matched BBC-mods' checked 1.0.2.1 table.
        let bone_pos_fn: extern "win64" fn(usize, u32, *mut [f32; 4]) -> u8 =
            unsafe { std::mem::transmute(bone_pos_call) };
        #[repr(align(16))]
        struct Aligned4([f32; 4]);
        let mut bone = Aligned4([0.0; 4]);
        if bone_pos_fn(gun, tag, &mut bone.0) == 0
            || !bone.0[..3].iter().all(|value| value.is_finite())
        {
            return Err(AttachError::Code(6));
        }
        pose.position = [bone.0[0], bone.0[1], bone.0[2]];
        Ok(pose)
    }

    fn gun_name(&mut self, weapon_id: u32) -> Option<String> {
        gun_id_for_weapon_hash(weapon_id)
            .and_then(gun_name_for_id)
            .map(str::to_string)
    }

    fn gun_names(&mut self) -> Option<Vec<String>> {
        Some(
            GUN_CLIP_NAMES
                .iter()
                .map(|(_, name)| (*name).to_string())
                .collect(),
        )
    }

    fn gun_model_key(&mut self, _weapon_id: u32) -> Option<u64> {
        if let Ok(entity) = self.current_weapon_entity() {
            if let Some(info) = entity
                .checked_add(ENTITY_MODEL_INFO_OFF)
                .and_then(read_usize)
            {
                if info >= 0x1_0000 {
                    if let Some(key) = info.checked_add(MODEL_INFO_KEY64_OFF).and_then(read_u64) {
                        if key != 0 {
                            self.note_equipped_model_key(key);
                            return Some(key);
                        }
                    }
                }
            }
        }
        let key = hooks::last_model_lookup().map(|(key, _)| key)?;
        self.note_equipped_model_key(key);
        Some(key)
    }

    fn named_models(&mut self) -> Vec<NamedModel> {
        model_key::game_model_catalog()
    }

    fn part_model_bounds(&mut self, model_key: u64) -> Option<GunBounds> {
        self.lookup_model_box(model_key).and_then(|found| found.bounds)
    }

    fn lookup_model_box(&mut self, model_key: u64) -> Option<crate::host::ModelBoxLookup> {
        if !self.model_functions_verified {
            return None;
        }
        let (model_index, info) = self.lookup_model_key(model_key, true).ok().flatten()?;
        let bounds = hooks::model_bounds_at(info).map(|(min, max)| GunBounds { min, max });
        Some(crate::host::ModelBoxLookup {
            model_index,
            handle: info as u64,
            bounds,
        })
    }

    fn take_handle_message(&mut self) -> Option<String> {
        self.pending_handle_message.take()
    }

    fn log_startup_model_keys(&mut self) {
        if self.model_keys_logged {
            return;
        }
        self.model_keys_logged = true;
        if let Some((key, _)) = hooks::last_model_lookup() {
            self.note_equipped_model_key(key);
        } else {
            self.log(
                LogLevel::Info,
                "model key: equipped gun pending LookupModelByKey",
            );
        }
    }

    fn attach_spawn(
        &mut self,
        _slot: &str,
        model_key: u64,
        pose: &GunPose,
    ) -> Result<usize, AttachError> {
        if model_key == 0 {
            return Err(AttachError::Code(3));
        }
        if !attach::pose_is_sane(pose) {
            return Err(AttachError::Code(2));
        }
        let model_idx = if let Some((model_idx, _)) = self.lookup_model_key(model_key, false)? {
            model_idx
        } else {
            self.request_model_stream(model_key)?;
            let Some((model_idx, _)) = self.lookup_model_key(model_key, true)? else {
                return Err(AttachError::Code(4));
            };
            if self.model_stream_key == model_key && !self.model_stream_ready()? {
                return Err(AttachError::Code(4));
            }
            model_idx
        };
        let init_call =
            self.verified_call("CObjDataInit", RVA_COBJ_DATA_INIT, ENTRY_COBJ_DATA_INIT)?;
        let create_call = self.verified_call(
            "CObjCreateSync",
            RVA_COBJ_CREATE_SYNC,
            ENTRY_COBJ_CREATE_SYNC,
        )?;
        let add_world_call = self.verified_call(
            "CObjAddWorldSync",
            RVA_COBJ_ADD_WORLD_SYNC,
            ENTRY_COBJ_ADD_WORLD_SYNC,
        )?;
        let gameworld_add_call =
            self.verified_call("GameWorldAdd", RVA_GAMEWORLD_ADD, ENTRY_GAMEWORLD_ADD)?;
        #[repr(C, align(16))]
        struct CObjCreateData([u8; 0xA0]);
        let mut data = CObjCreateData([0u8; 0xA0]);
        // SAFETY: entry bytes matched BBC-mods' checked 1.0.2.1 table and the
        // data layout is copied from BBC-mods' checked CObject spawn.
        unsafe {
            let init_fn: extern "win64" fn(*mut u8, u32, u32) -> *mut u8 =
                std::mem::transmute(init_call);
            let create_fn: extern "win64" fn(*const u8, u8) -> usize =
                std::mem::transmute(create_call);
            let add_world_fn: extern "win64" fn(usize, *const u8) =
                std::mem::transmute(add_world_call);
            let gameworld_add_fn: extern "win64" fn(usize, u32, u8, u8) =
                std::mem::transmute(gameworld_add_call);
            let dp = data.0.as_mut_ptr();
            init_fn(dp, model_idx, 4);
            std::ptr::write_unaligned(
                dp.add(0x00) as *mut [f32; 4],
                [
                    pose.right[0] * pose.scale[0],
                    pose.right[1] * pose.scale[0],
                    pose.right[2] * pose.scale[0],
                    0.0,
                ],
            );
            std::ptr::write_unaligned(
                dp.add(0x10) as *mut [f32; 4],
                [
                    pose.forward[0] * pose.scale[1],
                    pose.forward[1] * pose.scale[1],
                    pose.forward[2] * pose.scale[1],
                    0.0,
                ],
            );
            std::ptr::write_unaligned(
                dp.add(0x20) as *mut [f32; 4],
                [
                    pose.up[0] * pose.scale[2],
                    pose.up[1] * pose.scale[2],
                    pose.up[2] * pose.scale[2],
                    0.0,
                ],
            );
            std::ptr::write_unaligned(
                dp.add(0x30) as *mut [f32; 4],
                [pose.position[0], pose.position[1], pose.position[2], 0.0],
            );
            std::ptr::write_unaligned(dp.add(0x40), 2u8);
            std::ptr::write_unaligned(dp.add(0x50) as *mut u64, model_key);
            std::ptr::write_unaligned(dp.add(0x68) as *mut f32, 1.0f32);
            let cobj = create_fn(dp, 1);
            if cobj < 0x1_0000 {
                return Err(AttachError::Code(5));
            }
            add_world_fn(cobj, dp);
            let interior = self
                .local_player_ped()
                .map(|ped| self.entity_interior(ped))
                .unwrap_or(DEFAULT_INTERIOR);
            gameworld_add_fn(cobj, interior, 0, 0);
            Ok(cobj)
        }
    }

    fn attach_pose(&mut self, object: usize) -> Option<GunPose> {
        if object < 0x1_0000 {
            return None;
        }
        read_entity_pose(object)
    }

    fn game_build(&mut self) -> String {
        self.game_build.clone()
    }

    fn attach_update(&mut self, object: usize, pose: &GunPose) -> Result<(), AttachError> {
        if object < 0x1_0000 {
            return Err(AttachError::Code(1));
        }
        if !attach::pose_is_sane(pose) {
            return Err(AttachError::Code(2));
        }
        let address = self.verified_call(
            "SetEntityMatrixFast",
            RVA_SET_ENTITY_MATRIX_FAST,
            ENTRY_SET_ENTITY_MATRIX_FAST,
        )?;
        let matrix = attach::matrix_from_bone(pose);
        // SAFETY: entry bytes matched BBC-mods' checked 1.0.2.1 table.
        let f: extern "win64" fn(usize, *const attach::EntityMatrix, u8, u8, u8) =
            unsafe { std::mem::transmute(address) };
        f(object, &matrix, 1, 0, 0);
        Ok(())
    }

    fn attach_free(&mut self, object: usize) -> Result<(), AttachError> {
        if object < 0x1_0000 {
            return Err(AttachError::Code(1));
        }
        let address = self.verified_call(
            "QueueDestroyObject",
            RVA_QUEUE_DESTROY_OBJECT,
            ENTRY_QUEUE_DESTROY_OBJECT,
        )?;
        // SAFETY: entry bytes matched BBC-mods' checked 1.0.2.1 table.
        let f: extern "win64" fn(usize) -> u8 = unsafe { std::mem::transmute(address) };
        if f(object) == 0 {
            return Err(AttachError::Code(6));
        }
        Ok(())
    }
}
