const BASE: u32 = 36;
const TMIN: u32 = 1;
const TMAX: u32 = 26;
const SKEW: u32 = 38;
const DAMP: u32 = 700;
const INITIAL_BIAS: u32 = 72;
const INITIAL_N: u32 = 128;

#[inline]
fn adapt(mut delta: u32, num_points: u32, first_time: bool) -> u32 {
    delta = if first_time { delta / DAMP } else { delta >> 1 };
    delta += delta / num_points;
    let mut k = 0u32;
    while delta > ((BASE - TMIN) * TMAX) / 2 {
        delta /= BASE - TMIN;
        k += BASE;
    }
    k + (((BASE - TMIN + 1) * delta) / (delta + SKEW))
}

#[inline]
fn encode_digit(d: u32) -> u8 {
    if d < 26 {
        b'a' + (d as u8)
    } else {
        b'0' + ((d - 26) as u8)
    }
}

#[inline]
fn decode_digit(b: u8) -> Option<u32> {
    match b {
        b'a'..=b'z' => Some((b - b'a') as u32),
        b'A'..=b'Z' => Some((b - b'A') as u32),
        b'0'..=b'9' => Some((b - b'0') as u32 + 26),
        _ => None,
    }
}

pub fn punycode_encode(input: &str) -> Result<Vec<u8>, ()> {
    let mut out = Vec::with_capacity(input.len() * 2);
    let mut basic_count = 0u32;
    let mut total_count = 0u32;

    for ch in input.chars() {
        total_count += 1;
        if ch.is_ascii() {
            out.push(ch as u8);
            basic_count += 1;
        }
    }

    if basic_count > 0 {
        out.push(b'-');
    }

    let mut n = INITIAL_N;
    let mut delta = 0u32;
    let mut bias = INITIAL_BIAS;
    let mut h = basic_count;

    while h < total_count {
        let mut m = u32::MAX;
        for ch in input.chars() {
            let cp = ch as u32;
            if cp >= n && cp < m {
                m = cp;
            }
        }

        delta = delta
            .checked_add((m - n).checked_mul(h + 1).ok_or(())?)
            .ok_or(())?;
        n = m;

        for ch in input.chars() {
            let cp = ch as u32;
            if cp < n {
                delta = delta.checked_add(1).ok_or(())?;
            } else if cp == n {
                let mut q = delta;
                let mut k = BASE;
                loop {
                    let t = if k <= bias {
                        TMIN
                    } else if k >= bias + TMAX {
                        TMAX
                    } else {
                        k - bias
                    };
                    if q < t {
                        break;
                    }
                    out.push(encode_digit(t + ((q - t) % (BASE - t))));
                    q = (q - t) / (BASE - t);
                    k += BASE;
                }
                out.push(encode_digit(q));
                bias = adapt(delta, h + 1, h == basic_count);
                delta = 0;
                h += 1;
            }
        }
        delta = delta.checked_add(1).ok_or(())?;
        n = n.checked_add(1).ok_or(())?;
    }

    Ok(out)
}

pub fn punycode_decode(input: &[u8]) -> Result<String, ()> {
    let mut output: Vec<u32> = Vec::with_capacity(input.len());

    let delim_pos = input.iter().rposition(|&b| b == b'-');
    let mut idx = 0usize;
    if let Some(pos) = delim_pos {
        for &b in &input[..pos] {
            if b >= 0x80 {
                return Err(());
            }
            output.push(b as u32);
        }
        idx = pos + 1;
    }

    let mut n = INITIAL_N;
    let mut i = 0u32;
    let mut bias = INITIAL_BIAS;

    while idx < input.len() {
        let oldi = i;
        let mut w = 1u32;
        let mut k = BASE;
        loop {
            if idx >= input.len() {
                return Err(());
            }
            let digit = decode_digit(input[idx]).ok_or(())?;
            idx += 1;
            i = i.checked_add(digit.checked_mul(w).ok_or(())?).ok_or(())?;
            let t = if k <= bias {
                TMIN
            } else if k >= bias + TMAX {
                TMAX
            } else {
                k - bias
            };
            if digit < t {
                break;
            }
            w = w.checked_mul(BASE - t).ok_or(())?;
            k += BASE;
        }
        let out_len = (output.len() + 1) as u32;
        bias = adapt(i - oldi, out_len, oldi == 0);
        n = n.checked_add(i / out_len).ok_or(())?;
        if n > 0x10FFFF || (0xD800..=0xDFFF).contains(&n) {
            return Err(());
        }
        i %= out_len;
        output.insert(i as usize, n);
        i += 1;
    }

    let mut s = String::with_capacity(output.len());
    for cp in output {
        let ch = char::from_u32(cp).ok_or(())?;
        s.push(ch);
    }
    Ok(s)
}
