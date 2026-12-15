// SPDX-License-Identifier: GPL-3.0-or-later
//! 64-bit model keys (MurmurHash3_x64_128 low 64 bits) and real GTA VI
//! weapon-attachment model names.
//!
//! The game hashes model names case-insensitively with backslashes folded to
//! slashes and seed 0, returning the low 64 bits of MurmurHash3_x64_128.
//! These names come from the data.rpf weapon catalog (for example the shared
//! `w_at_pi`, `w_at_ar` and `w_at_optic` attachment families).

const C1: u64 = 0x87c3_7b91_1142_53d5;
const C2: u64 = 0x4cf5_ad43_2745_937f;

fn fmix64(mut value: u64) -> u64 {
    value ^= value >> 33;
    value = value.wrapping_mul(0xff51_afd7_ed55_8ccd);
    value ^= value >> 33;
    value = value.wrapping_mul(0xc4ce_b9fe_1a85_ec53);
    value ^= value >> 33;
    value
}

fn rotl64(value: u64, amount: u32) -> u64 {
    value.rotate_left(amount)
}

fn fold_name(name: &str) -> Vec<u8> {
    name.bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' => byte.to_ascii_lowercase(),
            b'\\' => b'/',
            other => other,
        })
        .collect()
}

/// MurmurHash3_x64_128 low 64 bits, the game's `ModelHash64` for model names.
pub fn model_key64(name: &str) -> u64 {
    let data = fold_name(name);
    let mut h1 = 0u64;
    let mut h2 = 0u64;
    let (chunks, tail) = data.as_chunks::<16>();
    for chunk in chunks {
        let mut k1 = u64::from_le_bytes(chunk[0..8].try_into().unwrap());
        let mut k2 = u64::from_le_bytes(chunk[8..16].try_into().unwrap());
        k1 = k1.wrapping_mul(C1);
        k1 = rotl64(k1, 31);
        k1 = k1.wrapping_mul(C2);
        h1 ^= k1;
        h1 = rotl64(h1, 27);
        h1 = h1.wrapping_add(h2);
        h1 = h1.wrapping_mul(5).wrapping_add(0x52dc_e729);
        k2 = k2.wrapping_mul(C2);
        k2 = rotl64(k2, 33);
        k2 = k2.wrapping_mul(C1);
        h2 ^= k2;
        h2 = rotl64(h2, 31);
        h2 = h2.wrapping_add(h1);
        h2 = h2.wrapping_mul(5).wrapping_add(0x3849_5ab5);
    }
    let mut k1 = 0u64;
    let mut k2 = 0u64;
    for (index, byte) in tail.iter().enumerate() {
        if index < 8 {
            k1 |= (*byte as u64) << (8 * index);
        } else {
            k2 |= (*byte as u64) << (8 * (index - 8));
        }
    }
    if !tail.is_empty() {
        if tail.len() > 8 {
            k2 = k2.wrapping_mul(C2);
            k2 = rotl64(k2, 33);
            k2 = k2.wrapping_mul(C1);
            h2 ^= k2;
        }
        k1 = k1.wrapping_mul(C1);
        k1 = rotl64(k1, 31);
        k1 = k1.wrapping_mul(C2);
        h1 ^= k1;
    }
    h1 ^= data.len() as u64;
    h2 ^= data.len() as u64;
    h1 = h1.wrapping_add(h2);
    h2 = h2.wrapping_add(h1);
    h1 = fmix64(h1);
    h2 = fmix64(h2);
    h1.wrapping_add(h2)
}

/// Real GTA VI attachment model names whose names contain suppressor, muzzle
/// or scope. Logged once at startup so Nate can put a key in `stand_in_model`.
pub const ATTACHMENT_MODEL_NAMES: &[&str] = &[
    "w_at_pi_suppressor_01",
    "w_at_pi_suppressor_02",
    "w_at_pi_muzzle_01",
    "w_at_pi_muzzle_02",
    "w_at_pi_muzzle_03",
    "w_at_ar_muzzle_01",
    "w_at_ar_muzzle_02",
    "w_at_ar_muzzle_03",
    "w_at_ar_muzzle_04",
    "w_at_optic_scope_01",
    "w_at_optic_scope_02",
    "w_at_optic_scope_03",
    "w_at_optic_scope_04",
    "w_at_optic_scopeinner_01",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn model_keys_match_published_gta_vi_hashes() {
        // Published Prefix Hash64 values from the GTA VI weapon catalog.
        assert_eq!(model_key64("w_at_pi"), 0x6992_3327_80B2_2FCE);
        assert_eq!(model_key64("w_at_ar"), 0x2930_30CC_2B06_65CC);
        assert_eq!(model_key64("w_at_rail"), 0x2584_DF5B_C608_0ACB);
        // Case and backslash folding.
        assert_eq!(model_key64("W_AT_PI"), model_key64("w_at_pi"));
        assert_eq!(model_key64("w_at\\pi"), model_key64("w_at/pi"));
        // Known attachment keys from the catalog names.
        assert_eq!(model_key64("w_at_pi_suppressor_01"), 0x70E9_9EEA_ABEE_0EC2);
        assert_eq!(model_key64("w_at_pi_suppressor_02"), 0x8C6D_4D18_F1E2_1EEA);
        assert_eq!(model_key64("w_at_ar_muzzle_01"), 0x5B73_7776_4C2D_77FB);
        assert_eq!(model_key64("w_at_optic_scope_01"), 0xD7B0_5D61_62DE_60B4);
    }

    #[test]
    fn every_logged_attachment_name_has_a_required_word() {
        for name in ATTACHMENT_MODEL_NAMES {
            assert!(
                name.contains("suppressor") || name.contains("muzzle") || name.contains("scope"),
                "{name}"
            );
            assert_ne!(model_key64(name), 0);
        }
    }
}
