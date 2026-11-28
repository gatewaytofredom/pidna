#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AsciiScan {
    pub has_non_ascii: bool,
    pub has_upper: bool,
    pub has_non_ldh_or_dot: bool,
    pub has_hyphen: bool,
    pub has_dot: bool,
}

impl AsciiScan {
    #[inline]
    fn merge(&mut self, other: AsciiScan) {
        self.has_non_ascii |= other.has_non_ascii;
        self.has_upper |= other.has_upper;
        self.has_non_ldh_or_dot |= other.has_non_ldh_or_dot;
        self.has_hyphen |= other.has_hyphen;
        self.has_dot |= other.has_dot;
    }
}

#[inline]
pub fn scan_ascii_ldh_scalar(bytes: &[u8]) -> AsciiScan {
    let mut scan = AsciiScan {
        has_non_ascii: false,
        has_upper: false,
        has_non_ldh_or_dot: false,
        has_hyphen: false,
        has_dot: false,
    };
    for &b in bytes {
        if b >= 0x80 {
            scan.has_non_ascii = true;
            scan.has_non_ldh_or_dot = true;
        } else if b.is_ascii_lowercase() || b.is_ascii_digit() {
            // valid lowercase or digit
        } else if b.is_ascii_uppercase() {
            scan.has_upper = true;
        } else if b == b'-' {
            scan.has_hyphen = true;
        } else if b == b'.' {
            scan.has_dot = true;
        } else {
            scan.has_non_ldh_or_dot = true;
        }
    }
    scan
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn scan_ascii_ldh_avx2(bytes: &[u8]) -> AsciiScan {
    use core::arch::x86_64::*;

    let mut acc_non_ascii = 0i32;
    let mut acc_upper = 0i32;
    let mut acc_invalid = 0i32;
    let mut acc_hyphen = 0i32;
    let mut acc_dot = 0i32;

    let c_60 = _mm256_set1_epi8(0x60);
    let c_7b = _mm256_set1_epi8(0x7B);
    let c_40 = _mm256_set1_epi8(0x40);
    let c_5b = _mm256_set1_epi8(0x5B);
    let c_2f = _mm256_set1_epi8(0x2F);
    let c_3a = _mm256_set1_epi8(0x3A);
    let c_2c = _mm256_set1_epi8(0x2C);
    let c_hyphen = _mm256_set1_epi8(b'-' as i8);
    let c_dot = _mm256_set1_epi8(b'.' as i8);

    let mut i = 0usize;
    let len = bytes.len();
    while i + 32 <= len {
        // SAFETY: i + 32 <= len ensures 32 bytes are readable from bytes.as_ptr().add(i).
        let v = unsafe { _mm256_loadu_si256(bytes.as_ptr().add(i) as *const __m256i) };

        acc_non_ascii |= _mm256_movemask_epi8(v);

        let is_lower = _mm256_and_si256(_mm256_cmpgt_epi8(v, c_60), _mm256_cmpgt_epi8(c_7b, v));
        let is_upper = _mm256_and_si256(_mm256_cmpgt_epi8(v, c_40), _mm256_cmpgt_epi8(c_5b, v));
        let is_digit = _mm256_and_si256(_mm256_cmpgt_epi8(v, c_2f), _mm256_cmpgt_epi8(c_3a, v));
        let is_dh = _mm256_and_si256(_mm256_cmpgt_epi8(v, c_2c), _mm256_cmpgt_epi8(c_2f, v));

        let is_valid = _mm256_or_si256(
            _mm256_or_si256(is_lower, is_upper),
            _mm256_or_si256(is_digit, is_dh),
        );

        acc_upper |= _mm256_movemask_epi8(is_upper);
        acc_invalid |= !_mm256_movemask_epi8(is_valid);
        acc_hyphen |= _mm256_movemask_epi8(_mm256_cmpeq_epi8(v, c_hyphen));
        acc_dot |= _mm256_movemask_epi8(_mm256_cmpeq_epi8(v, c_dot));

        i += 32;
    }

    let mut scan = AsciiScan {
        has_non_ascii: acc_non_ascii != 0,
        has_upper: acc_upper != 0,
        has_non_ldh_or_dot: acc_invalid != 0,
        has_hyphen: acc_hyphen != 0,
        has_dot: acc_dot != 0,
    };
    if i < len {
        scan.merge(scan_ascii_ldh_scalar(&bytes[i..]));
    }
    scan
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "sse2")]
unsafe fn scan_ascii_ldh_sse2(bytes: &[u8]) -> AsciiScan {
    use core::arch::x86_64::*;

    let mut acc_non_ascii = 0i32;
    let mut acc_upper = 0i32;
    let mut acc_invalid = 0i32;
    let mut acc_hyphen = 0i32;
    let mut acc_dot = 0i32;

    let c_60 = _mm_set1_epi8(0x60);
    let c_7b = _mm_set1_epi8(0x7B);
    let c_40 = _mm_set1_epi8(0x40);
    let c_5b = _mm_set1_epi8(0x5B);
    let c_2f = _mm_set1_epi8(0x2F);
    let c_3a = _mm_set1_epi8(0x3A);
    let c_2c = _mm_set1_epi8(0x2C);
    let c_hyphen = _mm_set1_epi8(b'-' as i8);
    let c_dot = _mm_set1_epi8(b'.' as i8);

    let mut i = 0usize;
    let len = bytes.len();
    while i + 16 <= len {
        // SAFETY: i + 16 <= len ensures 16 bytes are readable from bytes.as_ptr().add(i).
        let v = unsafe { _mm_loadu_si128(bytes.as_ptr().add(i) as *const __m128i) };

        acc_non_ascii |= _mm_movemask_epi8(v);

        let is_lower = _mm_and_si128(_mm_cmpgt_epi8(v, c_60), _mm_cmpgt_epi8(c_7b, v));
        let is_upper = _mm_and_si128(_mm_cmpgt_epi8(v, c_40), _mm_cmpgt_epi8(c_5b, v));
        let is_digit = _mm_and_si128(_mm_cmpgt_epi8(v, c_2f), _mm_cmpgt_epi8(c_3a, v));
        let is_dh = _mm_and_si128(_mm_cmpgt_epi8(v, c_2c), _mm_cmpgt_epi8(c_2f, v));

        let is_valid = _mm_or_si128(
            _mm_or_si128(is_lower, is_upper),
            _mm_or_si128(is_digit, is_dh),
        );

        acc_upper |= _mm_movemask_epi8(is_upper);
        acc_invalid |= (!_mm_movemask_epi8(is_valid)) & 0xFFFF;
        acc_hyphen |= _mm_movemask_epi8(_mm_cmpeq_epi8(v, c_hyphen));
        acc_dot |= _mm_movemask_epi8(_mm_cmpeq_epi8(v, c_dot));

        i += 16;
    }

    let mut scan = AsciiScan {
        has_non_ascii: acc_non_ascii != 0,
        has_upper: acc_upper != 0,
        has_non_ldh_or_dot: acc_invalid != 0,
        has_hyphen: acc_hyphen != 0,
        has_dot: acc_dot != 0,
    };
    if i < len {
        scan.merge(scan_ascii_ldh_scalar(&bytes[i..]));
    }
    scan
}

#[cfg(target_arch = "aarch64")]
unsafe fn scan_ascii_ldh_neon(bytes: &[u8]) -> AsciiScan {
    use core::arch::aarch64::*;

    let c_80 = vdupq_n_u8(0x80);
    let c_a = vdupq_n_u8(b'a');
    let c_z = vdupq_n_u8(b'z');
    let c_ua = vdupq_n_u8(b'A');
    let c_uz = vdupq_n_u8(b'Z');
    let c_0 = vdupq_n_u8(b'0');
    let c_9 = vdupq_n_u8(b'9');
    let c_hyphen = vdupq_n_u8(b'-');
    let c_dot = vdupq_n_u8(b'.');

    let mut acc_non_ascii = vdupq_n_u8(0);
    let mut acc_upper = vdupq_n_u8(0);
    let mut acc_invalid = vdupq_n_u8(0);
    let mut acc_hyphen = vdupq_n_u8(0);
    let mut acc_dot = vdupq_n_u8(0);

    let mut i = 0usize;
    let len = bytes.len();
    while i + 16 <= len {
        // SAFETY: i + 16 <= len ensures 16 bytes are readable from bytes.as_ptr().add(i).
        let v = unsafe { vld1q_u8(bytes.as_ptr().add(i)) };

        let non_ascii = vcgeq_u8(v, c_80);
        let is_lower = vandq_u8(vcgeq_u8(v, c_a), vcleq_u8(v, c_z));
        let is_upper = vandq_u8(vcgeq_u8(v, c_ua), vcleq_u8(v, c_uz));
        let is_digit = vandq_u8(vcgeq_u8(v, c_0), vcleq_u8(v, c_9));
        let is_hyphen = vceqq_u8(v, c_hyphen);
        let is_dot = vceqq_u8(v, c_dot);

        let is_valid = vorrq_u8(
            vorrq_u8(is_lower, is_upper),
            vorrq_u8(is_digit, vorrq_u8(is_hyphen, is_dot)),
        );
        let is_invalid = vmvnq_u8(is_valid);

        acc_non_ascii = vorrq_u8(acc_non_ascii, non_ascii);
        acc_upper = vorrq_u8(acc_upper, is_upper);
        acc_invalid = vorrq_u8(acc_invalid, is_invalid);
        acc_hyphen = vorrq_u8(acc_hyphen, is_hyphen);
        acc_dot = vorrq_u8(acc_dot, is_dot);

        i += 16;
    }

    let mut scan = AsciiScan {
        has_non_ascii: vmaxvq_u8(acc_non_ascii) != 0,
        has_upper: vmaxvq_u8(acc_upper) != 0,
        has_non_ldh_or_dot: vmaxvq_u8(acc_invalid) != 0,
        has_hyphen: vmaxvq_u8(acc_hyphen) != 0,
        has_dot: vmaxvq_u8(acc_dot) != 0,
    };
    if i < len {
        scan.merge(scan_ascii_ldh_scalar(&bytes[i..]));
    }
    scan
}

#[inline]
pub fn scan_ascii_ldh(bytes: &[u8]) -> AsciiScan {
    #[cfg(target_arch = "x86_64")]
    {
        if is_x86_feature_detected!("avx2") {
            // SAFETY: runtime feature check confirmed AVX2 is supported.
            return unsafe { scan_ascii_ldh_avx2(bytes) };
        }
        // SAFETY: SSE2 is baseline on all x86_64 CPUs.
        unsafe { scan_ascii_ldh_sse2(bytes) }
    }
    #[cfg(target_arch = "aarch64")]
    {
        // SAFETY: NEON is baseline on all aarch64 CPUs.
        return unsafe { scan_ascii_ldh_neon(bytes) };
    }
    #[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
    {
        scan_ascii_ldh_scalar(bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_simd_alignment_and_lengths() {
        let mut backing = vec![b'a'; 256];
        let special = [
            0x00u8, b'-', b'.', b'A', b'Z', b'0', b'9', b'_', b'!', 0x7F, 0x80, 0xFF,
        ];

        for align in 0..32 {
            for len in 0..=128 {
                for &ch in &special {
                    let slice = &mut backing[align..align + len];
                    slice.fill(b'a');
                    if len > 0 {
                        slice[0] = ch;
                        assert_eq!(
                            scan_ascii_ldh(slice),
                            scan_ascii_ldh_scalar(slice),
                            "mismatch at align={align} len={len} ch={ch:#x} pos=0"
                        );
                        slice[0] = b'a';
                        slice[len - 1] = ch;
                        assert_eq!(
                            scan_ascii_ldh(slice),
                            scan_ascii_ldh_scalar(slice),
                            "mismatch at align={align} len={len} ch={ch:#x} pos=end"
                        );
                        slice[len / 2] = ch;
                        assert_eq!(
                            scan_ascii_ldh(slice),
                            scan_ascii_ldh_scalar(slice),
                            "mismatch at align={align} len={len} ch={ch:#x} pos=mid"
                        );
                    } else {
                        assert_eq!(scan_ascii_ldh(slice), scan_ascii_ldh_scalar(slice));
                    }
                }
            }
        }
    }
}
