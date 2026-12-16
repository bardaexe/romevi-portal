// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! The game's name hashes, as model and weapon natives take them.

/// The 64-bit model key model natives take: MurmurHash3_x64_128 of the lowercase name, seed 0,
/// the first half.
pub fn model_key(name: &str) -> u64 {
    const C1: u64 = 0x87c3_7b91_1142_53d5;
    const C2: u64 = 0x4cf5_ad43_2745_937f;
    fn fmix(mut k: u64) -> u64 {
        k ^= k >> 33;
        k = k.wrapping_mul(0xff51_afd7_ed55_8ccd);
        k ^= k >> 33;
        k = k.wrapping_mul(0xc4ce_b9fe_1a85_ec53);
        k ^ (k >> 33)
    }
    let data = name.to_ascii_lowercase().into_bytes();
    let (mut h1, mut h2) = (0u64, 0u64);
    let blocks = data.len() / 16;
    let word = |bytes: &[u8]| {
        let mut buf = [0u8; 8];
        buf[..bytes.len()].copy_from_slice(bytes);
        u64::from_le_bytes(buf)
    };
    for i in 0..blocks {
        let k1 = word(&data[i * 16..i * 16 + 8]);
        let k2 = word(&data[i * 16 + 8..i * 16 + 16]);
        h1 ^= k1.wrapping_mul(C1).rotate_left(31).wrapping_mul(C2);
        h1 = h1
            .rotate_left(27)
            .wrapping_add(h2)
            .wrapping_mul(5)
            .wrapping_add(0x52dc_e729);
        h2 ^= k2.wrapping_mul(C2).rotate_left(33).wrapping_mul(C1);
        h2 = h2
            .rotate_left(31)
            .wrapping_add(h1)
            .wrapping_mul(5)
            .wrapping_add(0x3849_5ab5);
    }
    let tail = &data[blocks * 16..];
    if tail.len() > 8 {
        h2 ^= word(&tail[8..])
            .wrapping_mul(C2)
            .rotate_left(33)
            .wrapping_mul(C1);
    }
    if !tail.is_empty() {
        h1 ^= word(&tail[..tail.len().min(8)])
            .wrapping_mul(C1)
            .rotate_left(31)
            .wrapping_mul(C2);
    }
    let len = data.len() as u64;
    h1 ^= len;
    h2 ^= len;
    h1 = h1.wrapping_add(h2);
    h2 = h2.wrapping_add(h1);
    h1 = fmix(h1);
    h2 = fmix(h2);
    h1.wrapping_add(h2)
}

/// The 32-bit JOAAT name hash (`Hash.Of`) of the lowercase name.
pub fn joaat(name: &str) -> u32 {
    let mut h: u32 = 0;
    for b in name.to_ascii_lowercase().bytes() {
        h = h.wrapping_add(u32::from(b));
        h = h.wrapping_add(h << 10);
        h ^= h >> 6;
    }
    h = h.wrapping_add(h << 3);
    h ^= h >> 11;
    h.wrapping_add(h << 15)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hashes_match_the_game() {
        assert_eq!(model_key("airbus"), 0xEEBA_E6AD_3830_E800);
        assert_eq!(model_key("AIRBUS"), 0xEEBA_E6AD_3830_E800);
        assert_eq!(
            model_key("nm_33d_slod_children_am_fakeint_business_02_5m_lod_cln"),
            0x0011_3DDD_5CAD_8D6A
        );
        assert_eq!(joaat("airbus"), 0x4C80_EB0E);
    }
}
