// SPDX-License-Identifier: GPL-3.0-or-later
//! Byte patterns for game functions. Every pattern is checked before a patch
//! is placed. `??` matches any byte. Patterns use the same idea as BBC-mods'
//! prologue checks: compare the first bytes of a function, and skip the hook
//! when a byte differs.

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pattern {
    bytes: Vec<Option<u8>>,
}

impl Pattern {
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut bytes = Vec::new();
        for token in text.split_whitespace() {
            if token == "?" || token == "??" || token == "**" {
                bytes.push(None);
                continue;
            }
            let clean = token.strip_prefix("0x").or_else(|| token.strip_prefix("0X")).unwrap_or(token);
            if clean.is_empty() || clean.len() > 2 || !clean.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err(format!("bad pattern byte `{token}`"));
            }
            let value = u8::from_str_radix(clean, 16)
                .map_err(|_| format!("bad pattern byte `{token}`"))?;
            bytes.push(Some(value));
        }
        if bytes.is_empty() {
            return Err("empty byte pattern".to_string());
        }
        Ok(Self { bytes })
    }

    pub fn len(&self) -> usize {
        self.bytes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.bytes.is_empty()
    }

    pub fn matches_bytes(&self, data: &[u8]) -> bool {
        if data.len() < self.bytes.len() {
            return false;
        }
        self.bytes
            .iter()
            .zip(data)
            .all(|(want, got)| want.map(|b| b == *got).unwrap_or(true))
    }

    /// All bytes must be concrete before they can be passed to a detour.
    pub fn exact_bytes(&self) -> Option<Vec<u8>> {
        self.bytes.iter().map(|b| *b).collect()
    }

    pub fn matches_at(&self, image: &dyn GameImage, rva: usize) -> bool {
        let mut buf = vec![0u8; self.bytes.len()];
        if !image.read(rva, &mut buf) {
            return false;
        }
        self.matches_bytes(&buf)
    }

    /// Find the first match in a byte slice. Used by tests and by pattern
    /// scans over a fake image.
    pub fn find_in(&self, data: &[u8]) -> Option<usize> {
        if self.bytes.is_empty() || data.len() < self.bytes.len() {
            return None;
        }
        let last = data.len() - self.bytes.len();
        for at in 0..=last {
            if self.matches_bytes(&data[at..at + self.bytes.len()]) {
                return Some(at);
            }
        }
        None
    }

    /// Human-readable pattern for log lines.
    pub fn text(&self) -> String {
        self.bytes
            .iter()
            .map(|b| match b {
                Some(v) => format!("{v:02X}"),
                None => "??".to_string(),
            })
            .collect::<Vec<_>>()
            .join(" ")
    }
}

/// Read-only view of the mapped game image, addressed by RVA.
pub trait GameImage {
    fn read(&self, rva: usize, out: &mut [u8]) -> bool;
}

/// A byte slice used as a fake game image in tests.
pub struct SliceImage<'a> {
    pub bytes: &'a [u8],
}

impl GameImage for SliceImage<'_> {
    fn read(&self, rva: usize, out: &mut [u8]) -> bool {
        let Some(end) = rva.checked_add(out.len()) else {
            return false;
        };
        if end > self.bytes.len() {
            return false;
        }
        out.copy_from_slice(&self.bytes[rva..end]);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_wildcards_and_scans_a_fake_image() {
        let pat = Pattern::parse("48 8B 05 ?? ?? ?? ?? 48 85 C0").unwrap();
        assert_eq!(pat.len(), 10);
        assert_eq!(pat.text(), "48 8B 05 ?? ?? ?? ?? 48 85 C0");
        let mut image = vec![0xCCu8; 64];
        image[0x20..0x2A].copy_from_slice(&[0x48, 0x8B, 0x05, 1, 2, 3, 4, 0x48, 0x85, 0xC0]);
        let fake = SliceImage { bytes: &image };
        assert!(pat.matches_at(&fake, 0x20));
        assert!(!pat.matches_at(&fake, 0x21));
        assert_eq!(pat.find_in(&image), Some(0x20));
        assert!(Pattern::parse("").is_err());
        assert!(Pattern::parse("zz").is_err());
    }
}
