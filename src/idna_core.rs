use crate::punycode::{punycode_decode, punycode_encode};
use crate::simd::scan_ascii_ldh;
use crate::tables::{UTS46_REPLS, UTS46_STARTS, UTS46_STATUSES};
use crate::unicode::{
    bidi_class, combining_class, has_unicode_name, is_category_m, is_contextj, is_contexto, is_nfc,
    is_pvalid, is_script_greek, is_script_han, is_script_hebrew, is_script_hiragana,
    is_script_katakana, joining_type, normalize_nfc, BIDI_AL, BIDI_AN, BIDI_BN, BIDI_CS, BIDI_EN,
    BIDI_ES, BIDI_ET, BIDI_L, BIDI_NSM, BIDI_ON, BIDI_R, BIDI_UNKNOWN,
};

pub const MAX_INPUT_LENGTH: usize = 1024;
pub const MAX_DOMAIN_LENGTH: usize = 253;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrKind {
    IdnaError,
    BidiError,
    InvalidCodepoint,
    InvalidCodepointContext,
    ValueError,
}

#[derive(Debug, Clone)]
pub struct IdnaErr {
    pub kind: ErrKind,
    pub msg: String,
    pub code: Option<&'static str>,
    pub text: Option<String>,
    pub codepoint: Option<u32>,
    pub position: Option<usize>,
}

impl IdnaErr {
    fn idna(code: &'static str, msg: impl Into<String>) -> Self {
        Self {
            kind: ErrKind::IdnaError,
            msg: msg.into(),
            code: Some(code),
            text: None,
            codepoint: None,
            position: None,
        }
    }

    fn bidi(code: &'static str, msg: impl Into<String>, text: &str) -> Self {
        Self {
            kind: ErrKind::BidiError,
            msg: msg.into(),
            code: Some(code),
            text: Some(text.to_string()),
            codepoint: None,
            position: None,
        }
    }
}

#[inline]
fn unot(cp: u32) -> String {
    format!("U+{cp:04X}")
}

fn py_repr(s: &str) -> String {
    if !s.contains('\'') && !s.chars().any(|c| c.is_control() || c == '\\') {
        format!("'{s}'")
    } else {
        format!("{s:?}")
    }
}

#[inline]
fn is_unicode_dot(ch: char) -> bool {
    matches!(ch, '.' | '\u{3002}' | '\u{FF0E}' | '\u{FF61}')
}

#[inline]
fn split_labels(s: &str, strict: bool) -> Vec<&str> {
    if strict {
        s.split('.').collect()
    } else {
        s.split(is_unicode_dot).collect()
    }
}

#[inline]
pub fn valid_label_length_bytes(len: usize) -> bool {
    len <= 63
}

#[inline]
pub fn valid_string_length_bytes(len: usize, trailing_dot: bool) -> bool {
    len <= MAX_DOMAIN_LENGTH + usize::from(trailing_dot)
}

#[inline]
fn is_std3_allowed_ascii(b: u8) -> bool {
    b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'.'
}

pub fn check_bidi(label: &str, check_ltr: bool) -> Result<bool, IdnaErr> {
    let char_len = label.chars().count();
    if char_len > MAX_INPUT_LENGTH {
        return Err(IdnaErr::idna("input_too_long", "Label too long"));
    }

    let mut bidi_label = false;
    for (idx, ch) in label.chars().enumerate() {
        let dir = bidi_class(ch as u32);
        if dir == BIDI_UNKNOWN {
            return Err(IdnaErr {
                kind: ErrKind::BidiError,
                msg: format!(
                    "Unknown directionality in label {} at position {}",
                    py_repr(label),
                    idx + 1
                ),
                code: Some("bidi_unknown_direction"),
                text: Some(label.to_string()),
                codepoint: Some(ch as u32),
                position: Some(idx + 1),
            });
        }
        if matches!(dir, BIDI_R | BIDI_AL | BIDI_AN) {
            bidi_label = true;
        }
    }

    if !bidi_label && !check_ltr {
        return Ok(true);
    }

    let first_ch = match label.chars().next() {
        Some(c) => c,
        None => {
            return Err(IdnaErr::bidi(
                "bidi_rule_1",
                format!(
                    "First codepoint in label {} must be directionality L, R or AL",
                    py_repr(label)
                ),
                label,
            ));
        }
    };
    let first_dir = bidi_class(first_ch as u32);
    let rtl = match first_dir {
        BIDI_R | BIDI_AL => true,
        BIDI_L => false,
        _ => {
            return Err(IdnaErr {
                kind: ErrKind::BidiError,
                msg: format!(
                    "First codepoint in label {} must be directionality L, R or AL",
                    py_repr(label)
                ),
                code: Some("bidi_rule_1"),
                text: Some(label.to_string()),
                codepoint: Some(first_ch as u32),
                position: Some(1),
            });
        }
    };

    let mut valid_ending = false;
    let mut number_type: Option<u8> = None;

    for (idx, ch) in label.chars().enumerate() {
        let pos = idx + 1;
        let cp = ch as u32;
        let dir = bidi_class(cp);

        if rtl {
            if !matches!(
                dir,
                BIDI_R
                    | BIDI_AL
                    | BIDI_AN
                    | BIDI_EN
                    | BIDI_ES
                    | BIDI_CS
                    | BIDI_ET
                    | BIDI_ON
                    | BIDI_BN
                    | BIDI_NSM
            ) {
                return Err(IdnaErr {
                    kind: ErrKind::BidiError,
                    msg: format!(
                        "Invalid direction for codepoint at position {pos} in a right-to-left label"
                    ),
                    code: Some("bidi_rule_2"),
                    text: Some(label.to_string()),
                    codepoint: Some(cp),
                    position: Some(pos),
                });
            }
            if matches!(dir, BIDI_R | BIDI_AL | BIDI_EN | BIDI_AN) {
                valid_ending = true;
            } else if dir != BIDI_NSM {
                valid_ending = false;
            }
            if matches!(dir, BIDI_AN | BIDI_EN) {
                match number_type {
                    None => number_type = Some(dir),
                    Some(prev) if prev != dir => {
                        return Err(IdnaErr {
                            kind: ErrKind::BidiError,
                            msg: "Can not mix numeral types in a right-to-left label".to_string(),
                            code: Some("bidi_rule_4"),
                            text: Some(label.to_string()),
                            codepoint: Some(cp),
                            position: Some(pos),
                        });
                    }
                    _ => {}
                }
            }
        } else {
            if !matches!(
                dir,
                BIDI_L | BIDI_EN | BIDI_ES | BIDI_CS | BIDI_ET | BIDI_ON | BIDI_BN | BIDI_NSM
            ) {
                return Err(IdnaErr {
                    kind: ErrKind::BidiError,
                    msg: format!(
                        "Invalid direction for codepoint at position {pos} in a left-to-right label"
                    ),
                    code: Some("bidi_rule_5"),
                    text: Some(label.to_string()),
                    codepoint: Some(cp),
                    position: Some(pos),
                });
            }
            if matches!(dir, BIDI_L | BIDI_EN) {
                valid_ending = true;
            } else if dir != BIDI_NSM {
                valid_ending = false;
            }
        }
    }

    if !valid_ending {
        return Err(IdnaErr::bidi(
            if rtl { "bidi_rule_3" } else { "bidi_rule_6" },
            "Label ends with illegal codepoint directionality",
            label,
        ));
    }

    Ok(true)
}

pub fn check_initial_combiner(label: &str) -> Result<bool, IdnaErr> {
    if label.chars().count() > MAX_INPUT_LENGTH {
        return Err(IdnaErr::idna("input_too_long", "Label too long"));
    }
    if let Some(first) = label.chars().next() {
        let cp = first as u32;
        if is_category_m(cp) {
            return Err(IdnaErr {
                kind: ErrKind::IdnaError,
                msg: "Label begins with an illegal combining character".to_string(),
                code: Some("leading_combiner"),
                text: Some(label.to_string()),
                codepoint: Some(cp),
                position: Some(1),
            });
        }
    }
    Ok(true)
}

pub fn check_hyphen_ok(label: &str) -> Result<bool, IdnaErr> {
    let mut chars = label.chars();
    let first = chars.next();
    let _second = chars.next();
    let third = chars.next();
    let fourth = chars.next();
    if label.chars().count() > MAX_INPUT_LENGTH {
        return Err(IdnaErr::idna("input_too_long", "Label too long"));
    }
    if third == Some('-') && fourth == Some('-') {
        return Err(IdnaErr {
            kind: ErrKind::IdnaError,
            msg: "Label has disallowed hyphens in 3rd and 4th position".to_string(),
            code: Some("hyphen_3_4"),
            text: Some(label.to_string()),
            codepoint: None,
            position: None,
        });
    }
    if first == Some('-') || label.ends_with('-') {
        return Err(IdnaErr {
            kind: ErrKind::IdnaError,
            msg: "Label must not start or end with a hyphen".to_string(),
            code: Some("hyphen_start_end"),
            text: Some(label.to_string()),
            codepoint: None,
            position: None,
        });
    }
    Ok(true)
}

pub fn check_nfc(label: &str) -> Result<(), IdnaErr> {
    if label.chars().count() > MAX_INPUT_LENGTH {
        return Err(IdnaErr::idna("input_too_long", "Label too long"));
    }
    if !is_nfc(label) {
        return Err(IdnaErr {
            kind: ErrKind::IdnaError,
            msg: "Label must be in Normalization Form C".to_string(),
            code: Some("not_nfc"),
            text: Some(label.to_string()),
            codepoint: None,
            position: None,
        });
    }
    Ok(())
}

#[inline]
fn checked_combining_class(cp: u32) -> Result<u8, IdnaErr> {
    let v = combining_class(cp);
    if v == 0 && !has_unicode_name(cp) {
        return Err(IdnaErr {
            kind: ErrKind::ValueError,
            msg: "Unknown character in unicodedata".to_string(),
            code: None,
            text: None,
            codepoint: None,
            position: None,
        });
    }
    Ok(v)
}

pub fn valid_contextj(label: &str, pos: usize) -> Result<bool, IdnaErr> {
    let chars: Vec<char> = label.chars().collect();
    if chars.len() > MAX_INPUT_LENGTH {
        return Err(IdnaErr::idna("input_too_long", "Label too long"));
    }
    if pos >= chars.len() {
        return Err(IdnaErr::idna("input_too_long", "Position out of range"));
    }
    let cp_value = chars[pos] as u32;

    if cp_value == 0x200C {
        if pos > 0 && checked_combining_class(chars[pos - 1] as u32)? == 9 {
            return Ok(true);
        }

        let mut ok = false;
        for i in (0..pos).rev() {
            match joining_type(chars[i] as u32) {
                Some(b'T') => continue,
                Some(b'L' | b'D') => {
                    ok = true;
                    break;
                }
                _ => break,
            }
        }
        if !ok {
            return Ok(false);
        }

        for &ch in &chars[pos + 1..] {
            match joining_type(ch as u32) {
                Some(b'T') => continue,
                Some(b'R' | b'D') => return Ok(true),
                _ => return Ok(false),
            }
        }
        return Ok(false);
    }

    if cp_value == 0x200D {
        return Ok(pos > 0 && checked_combining_class(chars[pos - 1] as u32)? == 9);
    }

    Ok(false)
}

pub fn valid_contexto(label: &str, pos: usize) -> Result<bool, IdnaErr> {
    let chars: Vec<char> = label.chars().collect();
    if chars.len() > MAX_INPUT_LENGTH {
        return Err(IdnaErr::idna("input_too_long", "Label too long"));
    }
    if pos >= chars.len() {
        return Err(IdnaErr::idna("input_too_long", "Position out of range"));
    }
    let cp_value = chars[pos] as u32;

    if cp_value == 0x00B7 {
        return Ok(pos > 0
            && pos + 1 < chars.len()
            && chars[pos - 1] as u32 == 0x006C
            && chars[pos + 1] as u32 == 0x006C);
    }
    if cp_value == 0x0375 {
        if pos + 1 < chars.len() && chars.len() > 1 {
            return Ok(is_script_greek(chars[pos + 1] as u32));
        }
        return Ok(false);
    }
    if cp_value == 0x05F3 || cp_value == 0x05F4 {
        if pos > 0 {
            return Ok(is_script_hebrew(chars[pos - 1] as u32));
        }
        return Ok(false);
    }
    if cp_value == 0x30FB {
        for &ch in &chars {
            let c = ch as u32;
            if c == 0x30FB {
                continue;
            }
            if is_script_hiragana(c) || is_script_katakana(c) || is_script_han(c) {
                return Ok(true);
            }
        }
        return Ok(false);
    }
    if (0x660..=0x669).contains(&cp_value) {
        return Ok(!chars.iter().any(|&c| (0x6F0..=0x6F9).contains(&(c as u32))));
    }
    if (0x6F0..=0x6F9).contains(&cp_value) {
        return Ok(!chars.iter().any(|&c| (0x660..=0x669).contains(&(c as u32))));
    }

    Ok(false)
}

pub fn check_label(label: &str) -> Result<(), IdnaErr> {
    let char_len = label.chars().count();
    if char_len > MAX_INPUT_LENGTH {
        return Err(IdnaErr::idna("input_too_long", "Label too long"));
    }
    if char_len == 0 {
        return Err(IdnaErr::idna("empty_label", "Empty Label"));
    }
    if !valid_string_length_bytes(char_len, true) {
        return Err(IdnaErr::idna("label_too_long", "Label too long"));
    }

    check_nfc(label)?;
    check_hyphen_ok(label)?;
    check_initial_combiner(label)?;

    for (pos, ch) in label.chars().enumerate() {
        let cp = ch as u32;
        if is_pvalid(cp) {
            continue;
        }
        if is_contextj(cp) {
            let ok = match valid_contextj(label, pos) {
                Ok(v) => v,
                Err(_) => {
                    return Err(IdnaErr {
                        kind: ErrKind::IdnaError,
                        msg: format!(
                            "Unknown codepoint adjacent to joiner {} at position {} in {label:?}",
                            unot(cp),
                            pos + 1
                        ),
                        code: Some("unknown_codepoint"),
                        text: Some(label.to_string()),
                        codepoint: Some(cp),
                        position: Some(pos + 1),
                    });
                }
            };
            if !ok {
                return Err(IdnaErr {
                    kind: ErrKind::InvalidCodepointContext,
                    msg: format!(
                        "Joiner {} not allowed at position {} in {label:?}",
                        unot(cp),
                        pos + 1
                    ),
                    code: Some("contextj"),
                    text: Some(label.to_string()),
                    codepoint: Some(cp),
                    position: Some(pos + 1),
                });
            }
        } else if is_contexto(cp) {
            if !valid_contexto(label, pos)? {
                return Err(IdnaErr {
                    kind: ErrKind::InvalidCodepointContext,
                    msg: format!(
                        "Codepoint {} not allowed at position {} in {label:?}",
                        unot(cp),
                        pos + 1
                    ),
                    code: Some("contexto"),
                    text: Some(label.to_string()),
                    codepoint: Some(cp),
                    position: Some(pos + 1),
                });
            }
        } else {
            return Err(IdnaErr {
                kind: ErrKind::InvalidCodepoint,
                msg: format!(
                    "Codepoint {} at position {} of {label:?} not allowed",
                    unot(cp),
                    pos + 1
                ),
                code: Some("disallowed_codepoint"),
                text: Some(label.to_string()),
                codepoint: Some(cp),
                position: Some(pos + 1),
            });
        }
    }

    check_bidi(label, false)?;
    Ok(())
}

pub fn alabel(label: &str) -> Result<Vec<u8>, IdnaErr> {
    if label.chars().count() > MAX_INPUT_LENGTH {
        return Err(IdnaErr::idna("input_too_long", "Label too long"));
    }
    if label.is_ascii() {
        let bytes = label.as_bytes();
        ulabel_bytes(bytes)?;
        if !valid_label_length_bytes(bytes.len()) {
            return Err(IdnaErr::idna("label_too_long", "Label too long"));
        }
        return Ok(bytes.to_vec());
    }

    check_label(label)?;
    let puny =
        punycode_encode(label).map_err(|()| IdnaErr::idna("invalid_alabel", "Invalid A-label"))?;
    let mut out = Vec::with_capacity(4 + puny.len());
    out.extend_from_slice(b"xn--");
    out.extend_from_slice(&puny);

    if !valid_label_length_bytes(out.len()) {
        return Err(IdnaErr::idna("label_too_long", "Label too long"));
    }
    Ok(out)
}

pub fn ulabel_str(label: &str) -> Result<String, IdnaErr> {
    if label.chars().count() > MAX_INPUT_LENGTH {
        return Err(IdnaErr::idna("input_too_long", "Label too long"));
    }
    if label.is_ascii() {
        ulabel_bytes(label.as_bytes())
    } else {
        check_label(label)?;
        Ok(label.to_string())
    }
}

pub fn ulabel_bytes(label: &[u8]) -> Result<String, IdnaErr> {
    if label.len() > MAX_INPUT_LENGTH {
        return Err(IdnaErr::idna("input_too_long", "Label too long"));
    }
    if !label.is_ascii() {
        return Err(IdnaErr::idna("invalid_ascii", "Invalid ASCII in A-label"));
    }

    let lower = label.to_ascii_lowercase();
    if let Some(rest) = lower.strip_prefix(b"xn--") {
        if rest.is_empty() {
            return Err(IdnaErr::idna(
                "invalid_alabel",
                "Malformed A-label, no Punycode eligible content found",
            ));
        }
        if rest.ends_with(b"-") {
            return Err(IdnaErr::idna(
                "invalid_alabel",
                "A-label must not end with a hyphen",
            ));
        }
        let decoded = punycode_decode(rest)
            .map_err(|()| IdnaErr::idna("invalid_alabel", "Invalid A-label"))?;
        let reencoded = punycode_encode(&decoded)
            .map_err(|()| IdnaErr::idna("invalid_alabel", "Invalid A-label"))?;
        if reencoded != rest {
            return Err(IdnaErr::idna(
                "non_canonical_alabel",
                "A-label is not the canonical Punycode encoding of its U-label",
            ));
        }
        check_label(&decoded)?;
        Ok(decoded)
    } else {
        // SAFETY: lower is guaranteed ASCII above.
        let s = unsafe { String::from_utf8_unchecked(lower) };
        check_label(&s)?;
        Ok(s)
    }
}

pub fn uts46_remap(domain: &str, std3_rules: bool) -> Result<String, IdnaErr> {
    if domain.chars().count() > MAX_INPUT_LENGTH {
        return Err(IdnaErr::idna("input_too_long", "Domain too long"));
    }

    if domain.is_ascii() {
        let lower = domain.to_ascii_lowercase();
        if std3_rules {
            for (idx, &b) in lower.as_bytes().iter().enumerate() {
                if !is_std3_allowed_ascii(b) {
                    return Err(IdnaErr {
                        kind: ErrKind::InvalidCodepoint,
                        msg: format!(
                            "Codepoint {} not allowed at position {} in {domain:?}",
                            unot(b as u32),
                            idx + 1
                        ),
                        code: Some("uts46_std3"),
                        text: Some(domain.to_string()),
                        codepoint: Some(b as u32),
                        position: Some(idx + 1),
                    });
                }
            }
        }
        return Ok(lower);
    }

    let mut out = String::with_capacity(domain.len());
    for (pos, ch) in domain.chars().enumerate() {
        let cp = ch as u32;
        let idx = if cp < 256 {
            cp as usize
        } else {
            UTS46_STARTS.partition_point(|&s| s <= cp) - 1
        };
        let status = UTS46_STATUSES[idx];
        match status {
            b'V' | b'D' => {
                if std3_rules && ch.is_ascii() && !is_std3_allowed_ascii(ch as u8) {
                    return Err(IdnaErr {
                        kind: ErrKind::InvalidCodepoint,
                        msg: format!(
                            "Codepoint {} not allowed at position {} in {domain:?}",
                            unot(cp),
                            pos + 1
                        ),
                        code: Some("uts46_std3"),
                        text: Some(domain.to_string()),
                        codepoint: Some(cp),
                        position: Some(pos + 1),
                    });
                }
                out.push(ch);
            }
            b'M' => {
                let repl = UTS46_REPLS[idx];
                if std3_rules {
                    for b in repl.bytes() {
                        if b < 0x80 && !is_std3_allowed_ascii(b) {
                            return Err(IdnaErr {
                                kind: ErrKind::InvalidCodepoint,
                                msg: format!(
                                    "Codepoint {} not allowed at position {} in {domain:?}",
                                    unot(cp),
                                    pos + 1
                                ),
                                code: Some("uts46_std3"),
                                text: Some(domain.to_string()),
                                codepoint: Some(cp),
                                position: Some(pos + 1),
                            });
                        }
                    }
                }
                out.push_str(repl);
            }
            b'I' => {}
            _ => {
                return Err(IdnaErr {
                    kind: ErrKind::InvalidCodepoint,
                    msg: format!(
                        "Codepoint {} not allowed at position {} in {domain:?}",
                        unot(cp),
                        pos + 1
                    ),
                    code: Some("uts46_disallowed"),
                    text: Some(domain.to_string()),
                    codepoint: Some(cp),
                    position: Some(pos + 1),
                });
            }
        }
    }

    Ok(normalize_nfc(&out))
}

#[inline]
fn try_fast_ascii_encode(bytes: &[u8], uts46: bool) -> Option<Vec<u8>> {
    if bytes.is_empty() || bytes.len() > MAX_DOMAIN_LENGTH + 1 {
        return None;
    }
    let scan = scan_ascii_ldh(bytes);
    if scan.has_non_ascii || scan.has_non_ldh_or_dot {
        return None;
    }

    let trailing_dot = bytes.last() == Some(&b'.');
    if !valid_string_length_bytes(bytes.len(), trailing_dot) {
        return None;
    }
    let body = if trailing_dot {
        &bytes[..bytes.len() - 1]
    } else {
        bytes
    };
    if body.is_empty() {
        return None;
    }

    if !scan.has_dot && !scan.has_hyphen {
        if body.len() > 63 {
            return None;
        }
        return Some(if uts46 && scan.has_upper {
            bytes.to_ascii_lowercase()
        } else {
            bytes.to_vec()
        });
    }

    for label in body.split(|&b| b == b'.') {
        if label.is_empty() || label.len() > 63 {
            return None;
        }
        if scan.has_hyphen {
            if label.starts_with(b"-") || label.ends_with(b"-") {
                return None;
            }
            if label.len() >= 4 && label[2] == b'-' && label[3] == b'-' {
                return None;
            }
        }
    }

    Some(if uts46 && scan.has_upper {
        bytes.to_ascii_lowercase()
    } else {
        bytes.to_vec()
    })
}

pub fn encode(s: &str, strict: bool, uts46: bool, std3_rules: bool) -> Result<Vec<u8>, IdnaErr> {
    if let Some(fast) = try_fast_ascii_encode(s.as_bytes(), uts46) {
        return Ok(fast);
    }

    if s.chars().count() > MAX_INPUT_LENGTH {
        return Err(IdnaErr::idna("input_too_long", "Domain too long"));
    }

    let remapped;
    let s = if uts46 {
        remapped = uts46_remap(s, std3_rules)?;
        remapped.as_str()
    } else {
        s
    };

    if !valid_string_length_bytes(s.chars().count(), true) {
        return Err(IdnaErr::idna("domain_too_long", "Domain too long"));
    }

    let mut labels = split_labels(s, strict);
    if labels.is_empty() || (labels.len() == 1 && labels[0].is_empty()) {
        return Err(IdnaErr::idna("empty_domain", "Empty domain"));
    }

    let mut trailing_dot = false;
    if labels.last() == Some(&"") {
        labels.pop();
        trailing_dot = true;
    }

    let mut out = Vec::with_capacity(s.len() + 16);
    for (i, label) in labels.iter().enumerate() {
        let a = alabel(label)?;
        if a.is_empty() {
            return Err(IdnaErr::idna("empty_label", "Empty label"));
        }
        if i > 0 {
            out.push(b'.');
        }
        out.extend_from_slice(&a);
    }
    if trailing_dot {
        out.push(b'.');
    }

    if !valid_string_length_bytes(out.len(), trailing_dot) {
        return Err(IdnaErr::idna("domain_too_long", "Domain too long"));
    }
    Ok(out)
}

#[inline]
fn try_fast_ascii_decode(bytes: &[u8]) -> Option<String> {
    if bytes.is_empty() || bytes.len() > MAX_DOMAIN_LENGTH + 1 {
        return None;
    }
    let scan = scan_ascii_ldh(bytes);
    if scan.has_non_ascii || scan.has_non_ldh_or_dot || scan.has_hyphen {
        return None;
    }

    let trailing_dot = bytes.last() == Some(&b'.');
    let body = if trailing_dot {
        &bytes[..bytes.len() - 1]
    } else {
        bytes
    };
    if body.is_empty() {
        return None;
    }
    if scan.has_dot && body.split(|&b| b == b'.').any(|l| l.is_empty()) {
        return None;
    }

    let out = if scan.has_upper {
        bytes.to_ascii_lowercase()
    } else {
        bytes.to_vec()
    };
    // SAFETY: scan.has_non_ascii is false, so out is valid ASCII/UTF-8.
    Some(unsafe { String::from_utf8_unchecked(out) })
}

pub fn decode(
    s: &str,
    strict: bool,
    uts46: bool,
    std3_rules: bool,
    display: bool,
) -> Result<String, IdnaErr> {
    if let Some(fast) = try_fast_ascii_decode(s.as_bytes()) {
        return Ok(fast);
    }

    if s.chars().count() > MAX_INPUT_LENGTH {
        return Err(IdnaErr::idna("input_too_long", "Domain too long"));
    }

    let remapped;
    let s = if uts46 {
        remapped = uts46_remap(s, std3_rules)?;
        remapped.as_str()
    } else {
        s
    };

    if !valid_string_length_bytes(s.chars().count(), true) {
        return Err(IdnaErr::idna("domain_too_long", "Domain too long"));
    }

    let mut labels = split_labels(s, strict);
    if labels.is_empty() || (labels.len() == 1 && labels[0].is_empty()) {
        return Err(IdnaErr::idna("empty_domain", "Empty domain"));
    }

    let mut trailing_dot = false;
    if labels.last() == Some(&"") {
        labels.pop();
        trailing_dot = true;
    }

    let mut out = String::with_capacity(s.len());
    for (i, label) in labels.iter().enumerate() {
        let u = match ulabel_str(label) {
            Ok(v) => v,
            Err(err) => {
                if display
                    && label
                        .as_bytes()
                        .get(..4)
                        .is_some_and(|p| p.eq_ignore_ascii_case(b"xn--"))
                {
                    label.to_lowercase()
                } else {
                    return Err(err);
                }
            }
        };
        if u.is_empty() {
            return Err(IdnaErr::idna("empty_label", "Empty label"));
        }
        if i > 0 {
            out.push('.');
        }
        out.push_str(&u);
    }
    if trailing_dot {
        out.push('.');
    }
    Ok(out)
}
