// SPDX-License-Identifier: GPL-3.0-or-later
//! The only module that calls the game engine.
//!
//! Every call checks its pointers and return values, catches Rust panics, and
//! returns `AttachError` instead of unwinding. A null model, a failed lookup,
//! a bad object pointer or a failed free becomes a logged error in the runtime.
//! The rest of the mod talks to `Engine`, never to a game function pointer.

use std::collections::BTreeMap;
use std::panic::{catch_unwind, AssertUnwindSafe};

use crate::attach;
use crate::host::{AttachError, GunPose};
use crate::ref16::{self, Ref16Error, Ref16Layout};

const NO_MODEL: u32 = 0x003F_FFFF;
const DEFAULT_INTERIOR: u32 = 0xFFFC_FFFF;
const RVA_STR_REQ_TAG: usize = 0x0AAE_B6EC;
/// Canonical x64 user-mode address limit (exclusive), matching `ref16`.
pub(crate) const MAX_GAME_ADDRESS: usize = 0x0000_8000_0000_0000;
/// Verified 1.0.2.1 synchronous `WorldProbe` raycast (BBC-mods vi-body and
/// Intimacy): constructor, probe accessor, segment setter, result setter and
/// submit. Used only after every entry byte pattern checks out.
const RVA_WORLD_PROBE_CTOR: usize = 0x051A_E520;
const ENTRY_WORLD_PROBE_CTOR: &[u8] = &[0x56, 0x48, 0x83, 0xEC, 0x20, 0x48, 0x89, 0xCE];
const RVA_WORLD_PROBE_GET: usize = 0x04FE_BB80;
const ENTRY_WORLD_PROBE_GET: &[u8] = &[0x48, 0x8D, 0x81, 0xA0, 0x04, 0x00, 0x00, 0xC3];
const RVA_WORLD_PROBE_SET_SE: usize = 0x051A_E4B0;
const ENTRY_WORLD_PROBE_SET_SE: &[u8] = &[0xC4, 0xC1, 0x78, 0x28, 0x00, 0xC5, 0xF8, 0x28];
const RVA_WORLD_PROBE_SET_RES: usize = 0x04F6_5500;
const ENTRY_WORLD_PROBE_SET_RES: &[u8] = &[0x41, 0x81, 0xF8, 0xFE, 0xFF, 0x00, 0x00, 0xB8];
const RVA_WORLD_PROBE_SUBMIT: usize = 0x0141_ABE0;
const ENTRY_WORLD_PROBE_SUBMIT: &[u8] = &[0x48, 0x89, 0x91, 0x70, 0x04, 0x00, 0x00, 0x4C];
const WORLD_PROBE_FLAGS_MAP_AND_PROPS: u64 = 0x2084;
const WORLD_PROBE_TYPE_FLAGS: u64 = 0x0040_0000;

const RVA_GET_CUR_WPN_ENT: usize = 0x0213_CE40;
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
/// Kerosene's verified 1.0.2.1 weapon-definition lookup (`CWeaponInfoManager`).
const RVA_WEAPON_INFO_LOOKUP: usize = 0x0008_1790;
const ENTRY_WEAPON_INFO_LOOKUP: &[u8] = &[
    0x41, 0x57, 0x41, 0x56, 0x41, 0x54, 0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x28, 0x85, 0xC9, 0x0F,
];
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
/// Slot names are fixed by the catalogue, but the cache still never keeps
/// more than this many entries if a caller passes an unexpected slot.
const MAX_BONE_TAGS: usize = 32;

enum Ref16State {
    Pending,
    Active(Ref16Layout),
    Off,
}

/// 0x20-byte request record passed to `strModelRequest::Request`. The game
/// treats it as a 16-byte-aligned structure, so keep that alignment for the
/// SSE moves in the native function.
#[repr(C, align(16))]
struct ModelRequestData([u8; 0x20]);

impl Default for ModelRequestData {
    fn default() -> Self {
        Self([0u8; 0x20])
    }
}

/// Streaming state for one model key. It is reset when the key changes.
#[derive(Default)]
pub struct StreamState {
    pub key: u64,
    stage1: bool,
    ityp: ModelRequestData,
    drawable: u32,
    drawable_requested: bool,
}

pub struct Engine {
    base: usize,
    ref16_state: Ref16State,
    pending_handle_message: Option<String>,
    bone_tags: BTreeMap<String, u32>,
}

impl Engine {
    pub fn new(base: usize) -> Self {
        Self {
            base,
            ref16_state: Ref16State::Pending,
            pending_handle_message: None,
            bone_tags: BTreeMap::new(),
        }
    }

    pub fn base(&self) -> usize {
        self.base
    }

    fn bone_tag(&mut self, slot: &str) -> u32 {
        if let Some(tag) = self.bone_tags.get(slot) {
            return *tag;
        }
        let tag = attach::joaat32(&format!("attach:{slot}"));
        if self.bone_tags.len() < MAX_BONE_TAGS {
            self.bone_tags.insert(slot.to_string(), tag);
        }
        tag
    }

    /// Check a BBC-mods call entry before using its RVA. A mismatch is the
    /// same as a missing call and never reaches an unsafe call.
    pub fn verified_call(
        &self,
        name: &'static str,
        rva: usize,
        entry: &[u8],
    ) -> Result<usize, AttachError> {
        if self.base == 0 || entry.is_empty() || entry.len() > 16 {
            return Err(AttachError::Missing(name));
        }
        let Some(address) = self.base.checked_add(rva) else {
            return Err(AttachError::Missing(name));
        };
        let mut bytes = [0u8; 16];
        if !read_game_bytes(address, &mut bytes[..entry.len()]) || bytes[..entry.len()] != *entry {
            return Err(AttachError::Missing(name));
        }
        Ok(address)
    }

    pub fn read_u32(&self, address: usize) -> Option<u32> {
        let mut bytes = [0u8; 4];
        read_game_bytes(address, &mut bytes).then(|| u32::from_le_bytes(bytes))
    }

    pub fn read_f32(&self, address: usize) -> Option<f32> {
        let mut bytes = [0u8; 4];
        read_game_bytes(address, &mut bytes).then(|| f32::from_le_bytes(bytes))
    }

    pub fn write_f32(&self, address: usize, value: f32) -> bool {
        write_game_bytes(address, &value.to_le_bytes())
    }

    /// Call the verified weapon-definition lookup at RVA `0x0081790`.
    pub fn lookup_weapon_info(&self, hash: u32) -> Option<usize> {
        let address = self
            .verified_call(
                "WeaponInfoLookup",
                RVA_WEAPON_INFO_LOOKUP,
                ENTRY_WEAPON_INFO_LOOKUP,
            )
            .ok()?;
        let result = catch_unwind(AssertUnwindSafe(|| {
            // SAFETY: the RVA entry bytes were checked against Kerosene's
            // verified 1.0.2.1 pattern; the function takes the hash in ecx.
            let f: extern "win64" fn(u32) -> usize = unsafe { std::mem::transmute(address) };
            f(hash)
        }));
        let found = result.ok()?;
        valid_game_pointer(found).then_some(found)
    }

    pub fn read_usize(&self, address: usize) -> Option<usize> {
        let mut bytes = [0u8; std::mem::size_of::<usize>()];
        read_game_bytes(address, &mut bytes).then(|| usize::from_le_bytes(bytes))
    }

    pub fn read_u64(&self, address: usize) -> Option<u64> {
        let mut bytes = [0u8; 8];
        read_game_bytes(address, &mut bytes).then(|| u64::from_le_bytes(bytes))
    }

    /// Read the verified `CEntity` matrix at `+0x40` into a world pose.
    pub fn read_pose(&self, entity: usize) -> Option<GunPose> {
        if !valid_game_pointer(entity) {
            return None;
        }
        let mut raw = [0u8; 64];
        let matrix_at = entity.checked_add(0x40)?;
        if !read_game_bytes(matrix_at, &mut raw) {
            return None;
        }
        let mut columns = [[0.0f32; 4]; 4];
        for (column, values) in columns.iter_mut().enumerate() {
            for (row, value) in values.iter_mut().enumerate() {
                let at = (column * 4 + row) * 4;
                *value = f32::from_le_bytes(raw[at..at + 4].try_into().ok()?);
            }
        }
        attach::pose_from_columns(columns)
    }

    /// One checked `LookupModelByKey` call. A null model, a bad index or a
    /// panic becomes `None`; the caller logs the missing model.
    pub fn lookup_model(
        &self,
        key: u64,
        allow_non_resident: bool,
    ) -> Result<Option<(u32, usize)>, AttachError> {
        let address = self.verified_call(
            "LookupModelByKey",
            RVA_LOOKUP_MODEL_BY_KEY,
            ENTRY_LOOKUP_MODEL_BY_KEY,
        )?;
        let result = catch_unwind(AssertUnwindSafe(|| {
            // SAFETY: entry bytes matched BBC-mods' checked 1.0.2.1 table.
            let f: extern "win64" fn(u64, *mut u32, u8) -> usize =
                unsafe { std::mem::transmute(address) };
            let mut idx = NO_MODEL;
            let info = f(key, &mut idx, u8::from(allow_non_resident));
            (info, idx & NO_MODEL)
        }));
        let Ok((info, idx)) = result else {
            return Err(AttachError::Code(12));
        };
        Ok((valid_game_pointer(info) && idx != NO_MODEL).then_some((idx, info)))
    }

    /// Request the two streaming stages used by BBC-mods' chainsaw object
    /// spawn. The caller retries creation on the next worker tick.
    pub fn stream_request(&self, state: &mut StreamState, key: u64) -> Result<(), AttachError> {
        if state.key != key {
            *state = StreamState {
                key,
                ..StreamState::default()
            };
        }
        let req_address = self.verified_call(
            "ModelReqRequest",
            RVA_MODEL_REQ_REQUEST,
            ENTRY_MODEL_REQ_REQUEST,
        )?;
        if !state.stage1 {
            // SAFETY: entry bytes matched BBC-mods' checked 1.0.2.1 table.
            unsafe {
                std::ptr::write_unaligned(state.ityp.0.as_mut_ptr().add(0x08) as *mut u16, 1u16);
            }
            let result = catch_unwind(AssertUnwindSafe(|| {
                let f: extern "win64" fn(*mut u8, u64) -> u8 =
                    unsafe { std::mem::transmute(req_address) };
                f(state.ityp.0.as_mut_ptr(), key)
            }));
            if result.is_err() {
                return Err(AttachError::Code(13));
            }
            state.stage1 = true;
        }
        let Some((model_idx, _)) = self.lookup_model(key, true)? else {
            return Ok(());
        };
        if !state.drawable_requested {
            let str_address =
                self.verified_call("StrReqModel", RVA_STR_REQ_MODEL, ENTRY_STR_REQ_MODEL)?;
            let Some(req_tag) = self.base.checked_add(RVA_STR_REQ_TAG) else {
                return Err(AttachError::Missing("StrReqTag"));
            };
            let zero_u32 = 0u32;
            let zero_u128 = [0u8; 16];
            let result = catch_unwind(AssertUnwindSafe(|| {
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
                    &mut state.drawable,
                    &model_idx,
                    req_tag,
                    &zero_u32,
                    0x16,
                    1,
                    0,
                    &zero_u128,
                );
            }));
            if result.is_err() {
                return Err(AttachError::Code(13));
            }
            state.drawable_requested = true;
        }
        Ok(())
    }

    pub fn stream_ready(&self, state: &StreamState) -> Result<bool, AttachError> {
        let address = self.verified_call(
            "ModelReqHasLoaded",
            RVA_MODEL_REQ_HAS_LOADED,
            ENTRY_MODEL_REQ_HAS_LOADED,
        )?;
        let result = catch_unwind(AssertUnwindSafe(|| {
            // SAFETY: entry bytes matched BBC-mods' checked 1.0.2.1 table.
            let f: extern "win64" fn(*const u8) -> u8 = unsafe { std::mem::transmute(address) };
            f(state.ityp.0.as_ptr())
        }));
        match result {
            Ok(loaded) => Ok(loaded != 0 && (state.drawable & 0x8000) != 0),
            Err(_) => Err(AttachError::Code(13)),
        }
    }

    /// Resolve the current weapon entity from `GetCurWpnEnt` and the derived
    /// `EntityRef16` inverse. Both the pose path and the gun model key path
    /// use the same checked call.
    pub fn current_weapon_entity(&mut self, ped: usize) -> Result<usize, AttachError> {
        if !valid_game_pointer(ped) {
            return Err(AttachError::Code(1));
        }
        let get_wpn =
            self.verified_call("GetCurWpnEnt", RVA_GET_CUR_WPN_ENT, ENTRY_GET_CUR_WPN_ENT)?;
        let mut ref16 = [0u64; 2];
        let result = catch_unwind(AssertUnwindSafe(|| {
            // SAFETY: entry bytes matched BBC-mods' checked 1.0.2.1 table.
            let get_wpn_fn: extern "win64" fn(*mut [u64; 2], usize, u32) =
                unsafe { std::mem::transmute(get_wpn) };
            get_wpn_fn(&mut ref16, ped, 0);
        }));
        if result.is_err() || (ref16[0] == 0 && ref16[1] == 0) {
            return Err(AttachError::Code(1));
        }
        self.resolve_ref16(ref16)
    }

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

    pub fn take_handle_message(&mut self) -> Option<String> {
        self.pending_handle_message.take()
    }

    /// Read the held gun entity's own world pose without a bone lookup.
    /// The model's local +X axis is the barrel direction (`pose.right`), so
    /// the runtime uses this for the laser beam and dot.
    pub fn weapon_pose(&mut self, ped: usize) -> Result<GunPose, AttachError> {
        let gun = self.current_weapon_entity(ped)?;
        self.read_pose(gun).ok_or(AttachError::Code(3))
    }

    /// Synchronous `WorldProbe` ray against map and props (`0x2084`). Every
    /// call is entry-checked; a missing call returns `AttachError::Missing`
    /// and the runtime falls back to a fixed beam length.
    pub fn probe_ray(
        &self,
        start: [f32; 3],
        end: [f32; 3],
    ) -> Result<Option<[f32; 3]>, AttachError> {
        if !start
            .iter()
            .chain(end.iter())
            .all(|value| value.is_finite())
        {
            return Ok(None);
        }
        let ctor = self.verified_call("WorldProbeCtor", RVA_WORLD_PROBE_CTOR, ENTRY_WORLD_PROBE_CTOR)?;
        let get_probe = self.verified_call("WorldProbeGet", RVA_WORLD_PROBE_GET, ENTRY_WORLD_PROBE_GET)?;
        let set_se = self.verified_call(
            "WorldProbeSetStartAndEnd",
            RVA_WORLD_PROBE_SET_SE,
            ENTRY_WORLD_PROBE_SET_SE,
        )?;
        let set_res = self.verified_call(
            "WorldProbeSetResults",
            RVA_WORLD_PROBE_SET_RES,
            ENTRY_WORLD_PROBE_SET_RES,
        )?;
        let submit = self.verified_call(
            "WorldProbeSubmit",
            RVA_WORLD_PROBE_SUBMIT,
            ENTRY_WORLD_PROBE_SUBMIT,
        )?;
        let result = catch_unwind(AssertUnwindSafe(|| {
            #[repr(C, align(16))]
            struct ProbeDesc([u8; 0x520]);
            #[repr(C, align(16))]
            struct ProbeHit([u8; 0x40]);
            #[repr(C, align(16))]
            struct AlignedVec4([f32; 4]);
            let mut desc = ProbeDesc([0u8; 0x520]);
            let mut hit = ProbeHit([0u8; 0x40]);
            let s4 = AlignedVec4([start[0], start[1], start[2], 0.0]);
            let e4 = AlignedVec4([end[0], end[1], end[2], 0.0]);
            // SAFETY: all five entry bytes matched BBC-mods' checked 1.0.2.1
            // table; the descriptors use their verified sizes and alignment.
            unsafe {
                std::ptr::write_unaligned(
                    hit.0.as_mut_ptr().add(0x20) as *mut u64,
                    0xFFFF_FFFF_0000_0000u64,
                );
                std::ptr::write_unaligned(hit.0.as_mut_ptr().add(0x28) as *mut u16, 0xFFFFu16);
                let ctor_fn: extern "win64" fn(*mut u8) = std::mem::transmute(ctor);
                let get_fn: extern "win64" fn(*mut u8) -> *mut u8 = std::mem::transmute(get_probe);
                let se_fn: extern "win64" fn(*mut u8, *const AlignedVec4, *const AlignedVec4) =
                    std::mem::transmute(set_se);
                let res_fn: extern "win64" fn(*mut u8, *mut u8, u32, u32) =
                    std::mem::transmute(set_res);
                let submit_fn: extern "win64" fn(*mut u8, u64, u64, u64) -> i32 =
                    std::mem::transmute(submit);
                ctor_fn(desc.0.as_mut_ptr());
                let probe = get_fn(desc.0.as_mut_ptr());
                if probe.is_null() {
                    return None;
                }
                se_fn(probe, &s4, &e4);
                res_fn(probe, hit.0.as_mut_ptr(), 1, 0);
                let hits = submit_fn(
                    desc.0.as_mut_ptr(),
                    WORLD_PROBE_FLAGS_MAP_AND_PROPS,
                    WORLD_PROBE_TYPE_FLAGS,
                    0,
                );
                if hits <= 0 {
                    return None;
                }
                let hx = std::ptr::read_unaligned(hit.0.as_ptr() as *const f32);
                let hy = std::ptr::read_unaligned(hit.0.as_ptr().add(4) as *const f32);
                let hz = std::ptr::read_unaligned(hit.0.as_ptr().add(8) as *const f32);
                (hx.is_finite() && hy.is_finite() && hz.is_finite()).then_some([hx, hy, hz])
            }
        }));
        result.map_err(|_| AttachError::Code(15))
    }

    /// Read the gun pose and the `attach:<slot>` bone position. Every call is
    /// checked; a bad skeleton, bone index or non-finite position is an error.
    pub fn gun_pose(&mut self, ped: usize, slot: &str) -> Result<GunPose, AttachError> {
        let gun = self.current_weapon_entity(ped)?;
        let mut pose = self.read_pose(gun).ok_or(AttachError::Code(3))?;
        let skeleton_call = self.verified_call(
            "GetEntitySkeleton",
            RVA_GET_ENTITY_SKELETON,
            ENTRY_GET_ENTITY_SKELETON,
        )?;
        let skeleton = catch_unwind(AssertUnwindSafe(|| {
            // SAFETY: entry bytes matched BBC-mods' checked 1.0.2.1 table.
            let f: extern "win64" fn(usize) -> usize =
                unsafe { std::mem::transmute(skeleton_call) };
            f(gun)
        }));
        let Ok(skeleton) = skeleton else {
            return Err(AttachError::Code(14));
        };
        if !valid_game_pointer(skeleton) {
            return Err(AttachError::Code(4));
        }
        let tag = self.bone_tag(slot);
        let bone_idx_call = self.verified_call(
            "GetBoneIdxFromTag",
            RVA_GET_BONE_IDX_FROM_TAG,
            ENTRY_GET_BONE_IDX_FROM_TAG,
        )?;
        let bone_idx = catch_unwind(AssertUnwindSafe(|| {
            // SAFETY: entry bytes matched BBC-mods' checked 1.0.2.1 table.
            let f: extern "win64" fn(usize, u32, *mut i32) -> u8 =
                unsafe { std::mem::transmute(bone_idx_call) };
            let mut idx = -1i32;
            let ok = f(skeleton, tag, &mut idx);
            (ok, idx)
        }));
        let Ok((ok, bone_idx)) = bone_idx else {
            return Err(AttachError::Code(14));
        };
        if ok == 0 || bone_idx < 0 {
            return Err(AttachError::Code(5));
        }
        let bone_pos_call = self.verified_call(
            "GetEntityBonePos",
            RVA_GET_ENTITY_BONE_POS,
            ENTRY_GET_ENTITY_BONE_POS,
        )?;
        let bone = catch_unwind(AssertUnwindSafe(|| {
            // SAFETY: entry bytes matched BBC-mods' checked 1.0.2.1 table.
            let f: extern "win64" fn(usize, u32, *mut [f32; 4]) -> u8 =
                unsafe { std::mem::transmute(bone_pos_call) };
            #[repr(align(16))]
            struct Aligned4([f32; 4]);
            let mut bone = Aligned4([0.0; 4]);
            let ok = f(gun, tag, &mut bone.0);
            (ok, bone.0)
        }));
        let Ok((ok, bone)) = bone else {
            return Err(AttachError::Code(14));
        };
        if ok == 0 || !bone[..3].iter().all(|value| value.is_finite()) {
            return Err(AttachError::Code(6));
        }
        pose.position = [bone[0], bone[1], bone[2]];
        Ok(pose)
    }

    /// Create one CObject, add it to the world, and return its pointer. A null
    /// create, a panic or a failed add frees any object already made.
    pub fn spawn_object(
        &self,
        model_idx: u32,
        model_key: u64,
        pose: &GunPose,
        interior: u32,
    ) -> Result<usize, AttachError> {
        if model_key == 0 || !attach::pose_is_sane(pose) {
            return Err(AttachError::Code(2));
        }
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
        let cobj = catch_unwind(AssertUnwindSafe(|| {
            // SAFETY: entry bytes matched BBC-mods' checked 1.0.2.1 table and
            // the data layout is copied from BBC-mods' checked CObject spawn.
            unsafe {
                let init_fn: extern "win64" fn(*mut u8, u32, u32) -> *mut u8 =
                    std::mem::transmute(init_call);
                let create_fn: extern "win64" fn(*const u8, u8) -> usize =
                    std::mem::transmute(create_call);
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
                create_fn(dp, 1)
            }
        }));
        let Ok(cobj) = cobj else {
            return Err(AttachError::Code(7));
        };
        if !valid_game_pointer(cobj) {
            return Err(AttachError::Code(5));
        }
        let add = catch_unwind(AssertUnwindSafe(|| {
            // SAFETY: cobj was just created and dp is valid for this call.
            unsafe {
                let add_world_fn: extern "win64" fn(usize, *const u8) =
                    std::mem::transmute(add_world_call);
                add_world_fn(cobj, data.0.as_ptr());
            }
        }));
        if add.is_err() {
            let _ = self.free_object(cobj);
            return Err(AttachError::Code(8));
        }
        let gameworld = catch_unwind(AssertUnwindSafe(|| {
            // SAFETY: cobj was just created and added; interior is a plain u32.
            unsafe {
                let gameworld_add_fn: extern "win64" fn(usize, u32, u8, u8) =
                    std::mem::transmute(gameworld_add_call);
                gameworld_add_fn(cobj, interior, 0, 0);
            }
        }));
        if gameworld.is_err() {
            let _ = self.free_object(cobj);
            return Err(AttachError::Code(9));
        }
        Ok(cobj)
    }

    pub fn set_matrix(&self, object: usize, pose: &GunPose) -> Result<(), AttachError> {
        if !valid_game_pointer(object) {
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
        let result = catch_unwind(AssertUnwindSafe(|| {
            // SAFETY: entry bytes matched BBC-mods' checked 1.0.2.1 table.
            let f: extern "win64" fn(usize, *const attach::EntityMatrix, u8, u8, u8) =
                unsafe { std::mem::transmute(address) };
            f(object, &matrix, 1, 0, 0);
        }));
        result.map_err(|_| AttachError::Code(10))
    }

    pub fn free_object(&self, object: usize) -> Result<(), AttachError> {
        if !valid_game_pointer(object) {
            return Err(AttachError::Code(1));
        }
        let address = self.verified_call(
            "QueueDestroyObject",
            RVA_QUEUE_DESTROY_OBJECT,
            ENTRY_QUEUE_DESTROY_OBJECT,
        )?;
        let result = catch_unwind(AssertUnwindSafe(|| {
            // SAFETY: entry bytes matched BBC-mods' checked 1.0.2.1 table.
            let f: extern "win64" fn(usize) -> u8 = unsafe { std::mem::transmute(address) };
            f(object)
        }));
        match result {
            Ok(0) | Err(_) => Err(AttachError::Code(6)),
            Ok(_) => Ok(()),
        }
    }

    pub fn model_key_from_entity(&self, entity: usize) -> Option<u64> {
        if !valid_game_pointer(entity) {
            return None;
        }
        let info = self.read_usize(entity.checked_add(ENTITY_MODEL_INFO_OFF)?)?;
        if !valid_game_pointer(info) {
            return None;
        }
        let key = self.read_u64(info.checked_add(MODEL_INFO_KEY64_OFF)?)?;
        (key != 0).then_some(key)
    }

    pub fn default_interior(&self) -> u32 {
        DEFAULT_INTERIOR
    }
}

/// One plausible game pointer: not null/tiny and inside canonical x64
/// user-mode address space.
pub(crate) fn valid_game_pointer(address: usize) -> bool {
    address >= 0x1_0000 && address < MAX_GAME_ADDRESS
}

/// One checked game memory range: not null/tiny, not empty, inside the
/// canonical x64 user range and no wrap at the top of the address space.
#[cfg(any(windows, test))]
pub(crate) fn valid_game_range(address: usize, len: usize) -> bool {
    len > 0
        && valid_game_pointer(address)
        && address
            .checked_add(len)
            .is_some_and(|end| end <= MAX_GAME_ADDRESS)
}

#[cfg(windows)]
pub fn read_game_bytes(address: usize, out: &mut [u8]) -> bool {
    if !valid_game_range(address, out.len()) {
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
pub fn read_game_bytes(_address: usize, _out: &mut [u8]) -> bool {
    false
}

#[cfg(windows)]
pub fn write_game_bytes(address: usize, bytes: &[u8]) -> bool {
    if !valid_game_range(address, bytes.len()) {
        return false;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GetCurrentProcess() -> isize;
        fn WriteProcessMemory(
            process: isize,
            address: *mut u8,
            buffer: *const u8,
            size: usize,
            written: *mut usize,
        ) -> i32;
    }
    let mut written = 0usize;
    // SAFETY: writes only to the checked game stat-block address; input is valid.
    let ok = unsafe {
        WriteProcessMemory(
            GetCurrentProcess(),
            address as *mut u8,
            bytes.as_ptr(),
            bytes.len(),
            &mut written,
        )
    };
    ok != 0 && written == bytes.len()
}

#[cfg(not(windows))]
pub fn write_game_bytes(_address: usize, _bytes: &[u8]) -> bool {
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

#[cfg(test)]
mod tests {
    use super::*;

    fn test_pose() -> GunPose {
        GunPose {
            right: [1.0, 0.0, 0.0],
            forward: [0.0, 1.0, 0.0],
            up: [0.0, 0.0, 1.0],
            position: [0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
        }
    }

    #[test]
    fn game_memory_ranges_reject_null_empty_and_wrapping_ranges() {
        assert!(!valid_game_range(0, 4));
        assert!(!valid_game_range(0xFFF0, 4));
        assert!(!valid_game_range(0x1_0000, 0));
        assert!(valid_game_range(0x1_0000, 4));
        assert!(!valid_game_range(usize::MAX - 1, 4));
        assert!(!valid_game_range(usize::MAX - 4, 4));
        assert!(!valid_game_range(MAX_GAME_ADDRESS, 1));
        assert!(valid_game_range(MAX_GAME_ADDRESS - 4, 4));
        assert!(!valid_game_range(MAX_GAME_ADDRESS - 4, 5));
        assert!(!valid_game_pointer(0));
        assert!(!valid_game_pointer(0xFFFF));
        assert!(valid_game_pointer(0x1_0000));
        assert!(valid_game_pointer(MAX_GAME_ADDRESS - 1));
        assert!(!valid_game_pointer(MAX_GAME_ADDRESS));
        assert!(!valid_game_pointer(usize::MAX));
    }

    #[test]
    fn stream_request_buffer_is_16_byte_aligned_and_32_bytes() {
        let state = StreamState::default();
        assert_eq!(std::mem::size_of::<ModelRequestData>(), 0x20);
        assert_eq!(std::mem::align_of::<ModelRequestData>(), 16);
        assert_eq!(state.ityp.0.as_ptr() as usize % 16, 0);
    }

    #[test]
    fn verified_call_rejects_an_empty_entry_check() {
        let engine = Engine::new(0x1_4000_0000);
        assert_eq!(
            engine.verified_call("EmptyEntry", 0, &[]),
            Err(AttachError::Missing("EmptyEntry"))
        );
    }

    #[test]
    fn zero_base_returns_errors_instead_of_calling_the_game() {
        let mut engine = Engine::new(0);
        assert_eq!(
            engine.lookup_model(1, false),
            Err(AttachError::Missing("LookupModelByKey"))
        );
        let mut stream = StreamState::default();
        assert_eq!(
            engine.stream_request(&mut stream, 1),
            Err(AttachError::Missing("ModelReqRequest"))
        );
        assert_eq!(
            engine.current_weapon_entity(0x10000),
            Err(AttachError::Missing("GetCurWpnEnt"))
        );
        assert_eq!(
            engine.spawn_object(1, 1, &test_pose(), 0),
            Err(AttachError::Missing("CObjDataInit"))
        );
        assert_eq!(engine.free_object(0), Err(AttachError::Code(1)));
        assert_eq!(
            engine.set_matrix(0, &test_pose()),
            Err(AttachError::Code(1))
        );
        assert!(engine.read_pose(0).is_none());
        assert!(engine.read_u32(0).is_none());
        assert!(engine.read_usize(0).is_none());
        assert!(engine.read_u64(0).is_none());
        assert!(engine.model_key_from_entity(0).is_none());
    }

    #[test]
    fn bone_tag_lookup_cache_is_bounded() {
        let mut engine = Engine::new(0);
        for index in 0..10_000 {
            let slot = format!("fuzz-slot-{index}");
            let first = engine.bone_tag(&slot);
            let second = engine.bone_tag(&slot);
            assert_eq!(first, second);
            assert!(engine.bone_tags.len() <= MAX_BONE_TAGS);
        }
        assert_eq!(engine.bone_tags.len(), MAX_BONE_TAGS);
    }

    #[test]
    fn a_bad_entry_signature_is_missing_not_a_call() {
        let engine = Engine::new(0x1000);
        assert_eq!(
            engine.verified_call("Test", 0, &[0x90]),
            Err(AttachError::Missing("Test"))
        );
        assert_eq!(
            engine.lookup_model(1, false),
            Err(AttachError::Missing("LookupModelByKey"))
        );
    }
}
