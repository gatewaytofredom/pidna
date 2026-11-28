use crate::tables::{
    BIDI_RANGES, CATEGORY_M_RANGES, COMBINING_CLASS, CONTEXTJ_RANGES, CONTEXTO_RANGES,
    HAS_NAME_RANGES, JOINING_TYPES, NFC_COMP, NFD_DECOMP, PVALID_RANGES, SCRIPT_GREEK, SCRIPT_HAN,
    SCRIPT_HEBREW, SCRIPT_HIRAGANA, SCRIPT_KATAKANA,
};
use std::cmp::Ordering;

pub const BIDI_UNKNOWN: u8 = 0;
pub const BIDI_L: u8 = 1;
pub const BIDI_R: u8 = 2;
pub const BIDI_AL: u8 = 3;
pub const BIDI_AN: u8 = 4;
pub const BIDI_EN: u8 = 5;
pub const BIDI_ES: u8 = 6;
pub const BIDI_CS: u8 = 7;
pub const BIDI_ET: u8 = 8;
pub const BIDI_ON: u8 = 9;
pub const BIDI_BN: u8 = 10;
pub const BIDI_NSM: u8 = 11;

#[inline]
pub fn range_contains(cp: u32, ranges: &[(u32, u32)]) -> bool {
    ranges
        .binary_search_by(|&(start, end)| {
            if cp < start {
                Ordering::Greater
            } else if cp >= end {
                Ordering::Less
            } else {
                Ordering::Equal
            }
        })
        .is_ok()
}

#[inline]
pub fn is_pvalid(cp: u32) -> bool {
    range_contains(cp, PVALID_RANGES)
}

#[inline]
pub fn is_contextj(cp: u32) -> bool {
    range_contains(cp, CONTEXTJ_RANGES)
}

#[inline]
pub fn is_contexto(cp: u32) -> bool {
    range_contains(cp, CONTEXTO_RANGES)
}

#[inline]
pub fn is_script_greek(cp: u32) -> bool {
    range_contains(cp, SCRIPT_GREEK)
}

#[inline]
pub fn is_script_hebrew(cp: u32) -> bool {
    range_contains(cp, SCRIPT_HEBREW)
}

#[inline]
pub fn is_script_hiragana(cp: u32) -> bool {
    range_contains(cp, SCRIPT_HIRAGANA)
}

#[inline]
pub fn is_script_katakana(cp: u32) -> bool {
    range_contains(cp, SCRIPT_KATAKANA)
}

#[inline]
pub fn is_script_han(cp: u32) -> bool {
    range_contains(cp, SCRIPT_HAN)
}

#[inline]
pub fn is_category_m(cp: u32) -> bool {
    range_contains(cp, CATEGORY_M_RANGES)
}

#[inline]
pub fn has_unicode_name(cp: u32) -> bool {
    range_contains(cp, HAS_NAME_RANGES)
}

#[inline]
pub fn joining_type(cp: u32) -> Option<u8> {
    JOINING_TYPES
        .binary_search_by(|&(start, end, _)| {
            if cp < start {
                Ordering::Greater
            } else if cp >= end {
                Ordering::Less
            } else {
                Ordering::Equal
            }
        })
        .ok()
        .map(|idx| JOINING_TYPES[idx].2)
}

#[inline]
pub fn combining_class(cp: u32) -> u8 {
    match COMBINING_CLASS.binary_search_by_key(&cp, |&(c, _)| c) {
        Ok(idx) => COMBINING_CLASS[idx].1,
        Err(_) => 0,
    }
}

#[inline]
pub fn bidi_class(cp: u32) -> u8 {
    match BIDI_RANGES.binary_search_by(|&(start, end, _)| {
        if cp < start {
            Ordering::Greater
        } else if cp >= end {
            Ordering::Less
        } else {
            Ordering::Equal
        }
    }) {
        Ok(idx) => BIDI_RANGES[idx].2,
        Err(_) => BIDI_UNKNOWN,
    }
}

const S_BASE: u32 = 0xAC00;
const L_BASE: u32 = 0x1100;
const V_BASE: u32 = 0x1161;
const T_BASE: u32 = 0x11A7;
const L_COUNT: u32 = 19;
const V_COUNT: u32 = 21;
const T_COUNT: u32 = 28;
const N_COUNT: u32 = V_COUNT * T_COUNT;
const S_COUNT: u32 = L_COUNT * N_COUNT;

#[inline]
fn decompose_cp(cp: u32, out: &mut Vec<u32>) {
    if (S_BASE..S_BASE + S_COUNT).contains(&cp) {
        let s_idx = cp - S_BASE;
        let l = L_BASE + s_idx / N_COUNT;
        let v = V_BASE + (s_idx % N_COUNT) / T_COUNT;
        let t = s_idx % T_COUNT;
        out.push(l);
        out.push(v);
        if t != 0 {
            out.push(T_BASE + t);
        }
        return;
    }
    if let Ok(idx) = NFD_DECOMP.binary_search_by_key(&cp, |&(c, _)| c) {
        out.extend_from_slice(NFD_DECOMP[idx].1);
        return;
    }
    out.push(cp);
}

#[inline]
fn compose_pair(a: u32, b: u32) -> Option<u32> {
    // Hangul L + V -> LV
    if (L_BASE..L_BASE + L_COUNT).contains(&a) && (V_BASE..V_BASE + V_COUNT).contains(&b) {
        let l_idx = a - L_BASE;
        let v_idx = b - V_BASE;
        return Some(S_BASE + (l_idx * V_COUNT + v_idx) * T_COUNT);
    }
    // Hangul LV + T -> LVT
    if (S_BASE..S_BASE + S_COUNT).contains(&a)
        && (a - S_BASE).is_multiple_of(T_COUNT)
        && (T_BASE + 1..T_BASE + T_COUNT).contains(&b)
    {
        return Some(a + (b - T_BASE));
    }
    let key = ((a as u64) << 21) | (b as u64);
    NFC_COMP
        .binary_search_by_key(&key, |&(k, _)| k)
        .ok()
        .map(|idx| NFC_COMP[idx].1)
}

pub fn normalize_nfc(input: &str) -> String {
    if input.is_ascii() {
        return input.to_string();
    }

    let mut decomp: Vec<u32> = Vec::with_capacity(input.len() + 8);
    for ch in input.chars() {
        decompose_cp(ch as u32, &mut decomp);
    }

    // Canonical ordering (stable insertion sort on non-zero CCC runs)
    let mut i = 0;
    while i < decomp.len() {
        let ccc_i = combining_class(decomp[i]);
        if ccc_i == 0 {
            i += 1;
            continue;
        }
        let mut j = i;
        while j > 0 {
            let ccc_prev = combining_class(decomp[j - 1]);
            if ccc_prev > ccc_i {
                decomp.swap(j - 1, j);
                j -= 1;
            } else {
                break;
            }
        }
        i += 1;
    }

    // Canonical composition
    if decomp.is_empty() {
        return String::new();
    }
    let mut out_len = 1usize;
    let mut starter_pos = 0usize;
    let mut starter_cp = decomp[0];
    let mut last_ccc = if combining_class(starter_cp) == 0 {
        0u8
    } else {
        255u8
    };

    for idx in 1..decomp.len() {
        let ch = decomp[idx];
        let ccc = combining_class(ch);
        if (last_ccc < ccc || last_ccc == 0) && combining_class(starter_cp) == 0 {
            if let Some(composed) = compose_pair(starter_cp, ch) {
                decomp[starter_pos] = composed;
                starter_cp = composed;
                continue;
            }
        }
        if ccc == 0 {
            starter_pos = out_len;
            starter_cp = ch;
            last_ccc = 0;
        } else {
            last_ccc = ccc;
        }
        decomp[out_len] = ch;
        out_len += 1;
    }

    let mut result = String::with_capacity(input.len());
    for &cp in &decomp[..out_len] {
        if let Some(ch) = char::from_u32(cp) {
            result.push(ch);
        }
    }
    result
}

#[inline]
pub fn is_nfc(input: &str) -> bool {
    if input.is_ascii() {
        return true;
    }
    normalize_nfc(input) == input
}
