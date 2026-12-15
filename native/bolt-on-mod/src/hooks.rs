// SPDX-License-Identifier: GPL-3.0-or-later
//! Byte-pattern checks before any game hook.
//!
//! The verified RVAs and entry bytes below come from BBC-mods' build 1.0.2.1
//! (stock LarpCity v1.2.2 - v1.3.x) table in `mods/chainsaw/src/rva.rs`:
//! `GetCurPedWpn`, `SetCurrentPedWeapon`, `FindWeaponSpec`, `LookupModelByKey`,
//! `ModelReqRequest`, `ModelReqHasLoaded` and `StrReqModel`. Each pattern is
//! checked against the mapped game image before a hook can be placed. If a
//! byte differs, Bolt-On logs the mismatch and places no patch.
//!
//! The attachment slot/stat writes, shot/reload event hooks and the GLB model
//! swap hook have no verified game function in BBC-mods yet. They are listed
//! in `docs/BBC-MODS.md`; until a verified pattern exists they stay off and
//! nothing is patched.

use crate::host::LogLevel;
use crate::pattern::{GameImage, Pattern};
use crate::sdk::PluginApi;

/// One game function that Bolt-On checks before it uses or patches it.
#[derive(Clone, Copy, Debug)]
pub struct HookSpec {
    pub name: &'static str,
    pub feature: &'static str,
    pub rva: usize,
    pub pattern: &'static str,
    /// True when the RVA and pattern are verified for stock build 1.0.2.1.
    pub verified: bool,
    pub note: &'static str,
    pub rip_rel: &'static [usize],
}

const fn ok(
    name: &'static str,
    feature: &'static str,
    rva: usize,
    pattern: &'static str,
) -> HookSpec {
    HookSpec {
        name,
        feature,
        rva,
        pattern,
        verified: true,
        note: "",
        rip_rel: &[],
    }
}

const fn needs_game(
    name: &'static str,
    feature: &'static str,
    note: &'static str,
) -> HookSpec {
    HookSpec {
        name,
        feature,
        rva: 0,
        pattern: "",
        verified: false,
        note,
        rip_rel: &[],
    }
}

pub const FEATURE_WEAPON: &str = "weapon";
pub const FEATURE_ATTACHMENTS: &str = "attachments";
pub const FEATURE_SOUND_EVENTS: &str = "sound events";
pub const FEATURE_MODEL: &str = "model swap";

/// Stock build 1.0.2.1 game functions verified from BBC-mods, plus the
/// functions the game still has to expose before the remaining features can
/// turn on. `docs/BBC-MODS.md` lists every RVA, byte pattern and contract.
pub const SPECS: &[HookSpec] = &[
    ok(
        "GetCurPedWpn",
        FEATURE_WEAPON,
        0x0213_CCD0,
        "41 57 41 56 41 54 56 57 55 53",
    ),
    ok(
        "SetCurrentPedWeapon",
        FEATURE_WEAPON,
        0x04AA_2E50,
        "41 57 41 56 56 57 55 53 48 83",
    ),
    ok(
        "FindWeaponSpec",
        FEATURE_WEAPON,
        0x011F_FE60,
        "48 83 EC 28 E8 27 19 E8 FE 48",
    ),
    ok(
        "LookupModelByKey",
        FEATURE_MODEL,
        0x000B_F810,
        "56 57 55 53 48 85 C9 74 4B 44",
    ),
    ok(
        "ModelReqRequest",
        FEATURE_MODEL,
        0x016F_74F0,
        "56 57 53 48 83 EC 60 48 89 D3",
    ),
    ok(
        "ModelReqHasLoaded",
        FEATURE_MODEL,
        0x0207_8B00,
        "0F B6 41 14 83 F8 01 75 09 48",
    ),
    ok(
        "StrReqModel",
        FEATURE_MODEL,
        0x007A_0F90,
        "41 57 41 56 41 55 41 54 56 57",
    ),
    needs_game(
        "WeaponSlotRead",
        FEATURE_ATTACHMENTS,
        "needs a verified CWeaponInfo attachment-slot layout (see docs/BBC-MODS.md)",
    ),
    needs_game(
        "WeaponSlotWrite",
        FEATURE_ATTACHMENTS,
        "needs a verified CWeaponInfo attachment-slot layout (see docs/BBC-MODS.md)",
    ),
    needs_game(
        "WeaponStatWrite",
        FEATURE_ATTACHMENTS,
        "needs verified CWeaponInfo weapon-stat offsets (see docs/BBC-MODS.md)",
    ),
    needs_game(
        "ShotEvent",
        FEATURE_SOUND_EVENTS,
        "needs a verified shot event hook (see docs/BBC-MODS.md)",
    ),
    needs_game(
        "ReloadEvent",
        FEATURE_SOUND_EVENTS,
        "needs a verified reload event hook (see docs/BBC-MODS.md)",
    ),
    needs_game(
        "GunModelSwap",
        FEATURE_MODEL,
        "needs a verified game model hook that accepts a Bolt-On GLB model (see docs/BBC-MODS.md)",
    ),
];

#[derive(Clone, Debug, Default)]
pub struct VerifyReport {
    pub verified: Vec<&'static str>,
    pub mismatched: Vec<String>,
    pub unverified: Vec<&'static str>,
    pub patched: Vec<&'static str>,
    pub failed: Vec<String>,
}

impl VerifyReport {
    pub fn feature_ready(&self, feature: &str) -> bool {
        let wanted = feature;
        let has_verified = SPECS
            .iter()
            .filter(|spec| spec.feature == wanted && spec.verified)
            .all(|spec| self.verified.contains(&spec.name));
        let has_unverified = SPECS
            .iter()
            .any(|spec| spec.feature == wanted && !spec.verified);
        has_verified && !has_unverified
    }

    pub fn any_unverified(&self) -> bool {
        !self.unverified.is_empty()
    }
}

/// Check every spec's bytes at its RVA and, when a hook address is given for a
/// verified spec, place the detour through BBC-mods' `bbc_sdk_detour`.
/// A mismatch logs one plain line and places nothing.
pub fn verify_and_install(
    api: &mut dyn PluginApi,
    image: &dyn GameImage,
    base: usize,
    specs: &[HookSpec],
    hooks: &[usize],
) -> VerifyReport {
    let mut report = VerifyReport::default();
    for (index, spec) in specs.iter().enumerate() {
        if !spec.verified {
            api.log(
                LogLevel::Warn,
                &format!(
                    "Bolt-On: {}: {}; no patch placed, feature stays off",
                    spec.name, spec.note
                ),
            );
            report.unverified.push(spec.name);
            continue;
        }
        let pattern = match Pattern::parse(spec.pattern) {
            Ok(pattern) => pattern,
            Err(why) => {
                let line = format!("Bolt-On: invalid byte pattern for {}: {why}", spec.name);
                api.log(LogLevel::Error, &line);
                report.mismatched.push(spec.name.to_string());
                continue;
            }
        };
        if !pattern.matches_at(image, spec.rva) {
            api.log(
                LogLevel::Warn,
                &format!(
                    "Bolt-On: game bytes do not match for {} at +0x{:X} (wanted {}); no patch placed, game runs unchanged",
                    spec.name,
                    spec.rva,
                    pattern.text()
                ),
            );
            report.mismatched.push(spec.name.to_string());
            continue;
        }
        report.verified.push(spec.name);

        let hook = hooks.get(index).copied().unwrap_or(0);
        if hook == 0 {
            continue;
        }
        let Some(entry) = pattern.exact_bytes() else {
            let line = format!(
                "Bolt-On: {} pattern has wildcards, so it cannot be used as detour bytes; no patch placed",
                spec.name
            );
            api.log(LogLevel::Warn, &line);
            report.failed.push(spec.name.to_string());
            continue;
        };
        let target = base.wrapping_add(spec.rva);
        let mut original = 0usize;
        match api.detour(target, &entry, spec.rip_rel, hook, &mut original) {
            Ok(()) => {
                report.patched.push(spec.name);
            }
            Err(why) => {
                api.log(
                    LogLevel::Warn,
                    &format!(
                        "Bolt-On: hook for {} failed ({why}); no patch placed, game runs unchanged",
                        spec.name
                    ),
                );
                report.failed.push(spec.name.to_string());
            }
        }
    }
    report
}

/// View of the mapped game image on Windows. Reads use `ReadProcessMemory`,
/// like BBC-mods' startup prologue checks. On other systems reads fail and
/// tests use `SliceImage`.
pub struct WinImage {
    pub base: usize,
}

#[cfg(windows)]
impl GameImage for WinImage {
    fn read(&self, rva: usize, out: &mut [u8]) -> bool {
        if self.base == 0 || out.is_empty() {
            return false;
        }
        let Some(address) = self.base.checked_add(rva) else {
            return false;
        };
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
        // SAFETY: reading the mapped title image before it runs; buffer is
        // valid for out.len() bytes.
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
}

#[cfg(not(windows))]
impl GameImage for WinImage {
    fn read(&self, _rva: usize, _out: &mut [u8]) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pattern::SliceImage;
    use crate::sdk::{CValuesFn, PluginApi};

    #[derive(Default)]
    struct FakeApi {
        logs: Vec<String>,
        detours: Vec<usize>,
        fail_detour: bool,
    }

    impl PluginApi for FakeApi {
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
        fn register_choice(
            &mut self,
            _g: &str,
            _k: &str,
            _l: &str,
            _h: &str,
            _v: CValuesFn,
            _get: extern "C" fn() -> usize,
            _set: extern "C" fn(usize),
        ) {
        }
        fn detour(
            &mut self,
            target: usize,
            _entry: &[u8],
            _rip_rel: &[usize],
            _hook: usize,
            original_out: &mut usize,
        ) -> Result<(), String> {
            if self.fail_detour {
                return Err("test failure".to_string());
            }
            *original_out = target + 0x100;
            self.detours.push(target);
            Ok(())
        }
    }

    #[test]
    fn verifies_pattern_before_patch_and_skips_on_mismatch() {
        let specs = &[
            ok("Good", FEATURE_ATTACHMENTS, 0x10, "48 8B 05 01 02 03 04 48 85 C0"),
            ok("Bad", FEATURE_ATTACHMENTS, 0x40, "48 89 5C 24 08 57"),
            needs_game("Later", FEATURE_MODEL, "needs a verified model hook"),
        ];
        let mut image = vec![0xCCu8; 0x80];
        image[0x10..0x1A]
            .copy_from_slice(&[0x48, 0x8B, 0x05, 1, 2, 3, 4, 0x48, 0x85, 0xC0]);
        // Wrong bytes at the second target.
        image[0x40..0x46].copy_from_slice(&[0x90, 0x90, 0x90, 0x90, 0x90, 0x90]);
        let fake_image = SliceImage { bytes: &image };
        let mut api = FakeApi::default();
        let report = verify_and_install(
            &mut api,
            &fake_image,
            0x1_4000_0000,
            specs,
            &[0x1_5000_0000, 0x1_5000_1000, 0],
        );
        assert_eq!(report.verified, vec!["Good"]);
        assert_eq!(report.mismatched, vec!["Bad"]);
        assert_eq!(report.unverified, vec!["Later"]);
        assert_eq!(report.patched, vec!["Good"]);
        assert_eq!(api.detours, vec![0x1_4000_0010]);
        let text = api.logs.join("\n");
        assert!(text.contains("game bytes do not match for Bad"), "{text}");
        assert!(text.contains("no patch placed"), "{text}");
        assert!(text.contains("Later"), "{text}");
    }

    #[test]
    fn wildcard_pattern_verifies_but_is_not_patched() {
        let specs = &[ok("Wild", FEATURE_WEAPON, 0x0, "48 8B 05 ?? ?? ?? ??")];
        let mut image = vec![0u8; 16];
        image[0..7].copy_from_slice(&[0x48, 0x8B, 0x05, 1, 2, 3, 4]);
        let fake_image = SliceImage { bytes: &image };
        let mut api = FakeApi::default();
        let report = verify_and_install(&mut api, &fake_image, 0x1000, specs, &[0x2000]);
        assert_eq!(report.verified, vec!["Wild"]);
        assert!(report.patched.is_empty());
        assert!(api.detours.is_empty());
        assert!(api.logs.join("\n").contains("wildcards"));
    }

    #[test]
    fn real_stock_patterns_are_listed_without_guessing_offsets() {
        let verified = SPECS.iter().filter(|spec| spec.verified).count();
        let unverified = SPECS.iter().filter(|spec| !spec.verified).count();
        assert_eq!(verified, 7);
        assert!(unverified >= 5);
        for spec in SPECS.iter().filter(|spec| spec.verified) {
            let pat = Pattern::parse(spec.pattern).unwrap();
            assert!(pat.exact_bytes().is_some(), "{} has wildcards", spec.name);
            assert!(matches!(spec.feature, FEATURE_WEAPON | FEATURE_MODEL));
            assert!(spec.rva > 0);
        }
        let attach_ready = VerifyReport {
            verified: vec!["GetCurPedWpn", "SetCurrentPedWeapon", "FindWeaponSpec"],
            ..VerifyReport::default()
        };
        assert!(!attach_ready.feature_ready(FEATURE_ATTACHMENTS));
    }
}
