//! Hand-written cryptographic primitives built on the Rust standard library only.
//!
//! Contains SHA-256, SHA-1, HMAC, PBKDF2-HMAC-SHA256, hex / base64url / base32
//! codecs, a constant-time comparison and an entropy source.
//!
//! These implementations are validated against published test vectors in the unit
//! tests below. They have not been independently audited; see `SECURITY.md`.

use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::io::Read;
use std::time::{SystemTime, UNIX_EPOCH};

/// SHA-256 round constants (first 32 bits of the fractional parts of the cube roots of the first 64 primes).
const K256: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

/// Pads a message per the MD-style scheme shared by SHA-1 and SHA-256 (big-endian bit length).
fn md_pad(data: &[u8]) -> Vec<u8> {
    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut msg = data.to_vec();
    // Append the mandatory single 1 bit.
    msg.push(0x80);
    // Pad with zeros until 8 bytes remain in the final 64-byte block.
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());
    msg
}

/// Computes the SHA-256 digest of `data`.
pub fn sha256(data: &[u8]) -> [u8; 32] {
    // Initial hash values (fractional parts of square roots of the first 8 primes).
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
    ];
    let msg = md_pad(data);
    for chunk in msg.chunks(64) {
        // Message schedule.
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([chunk[4 * i], chunk[4 * i + 1], chunk[4 * i + 2], chunk[4 * i + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let mut a = h[0];
        let mut b = h[1];
        let mut c = h[2];
        let mut d = h[3];
        let mut e = h[4];
        let mut f = h[5];
        let mut g = h[6];
        let mut hh = h[7];
        // 64 compression rounds.
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K256[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }
    let mut out = [0u8; 32];
    for (i, word) in h.iter().enumerate() {
        out[4 * i..4 * i + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

/// Computes the SHA-1 digest of `data`. Needed only for RFC 6238 TOTP compatibility.
/// Do not use SHA-1 for new signature or integrity designs.
pub fn sha1(data: &[u8]) -> [u8; 20] {
    let mut h: [u32; 5] = [0x67452301, 0xEFCDAB89, 0x98BADCFE, 0x10325476, 0xC3D2E1F0];
    let msg = md_pad(data);
    for chunk in msg.chunks(64) {
        let mut w = [0u32; 80];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([chunk[4 * i], chunk[4 * i + 1], chunk[4 * i + 2], chunk[4 * i + 3]]);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let mut a = h[0];
        let mut b = h[1];
        let mut c = h[2];
        let mut d = h[3];
        let mut e = h[4];
        for i in 0..80 {
            // Round function and constant depend on the round range.
            let (f, k) = if i < 20 {
                ((b & c) | ((!b) & d), 0x5A827999u32)
            } else if i < 40 {
                (b ^ c ^ d, 0x6ED9EBA1u32)
            } else if i < 60 {
                ((b & c) | (b & d) | (c & d), 0x8F1BBCDCu32)
            } else {
                (b ^ c ^ d, 0xCA62C1D6u32)
            };
            let temp = a
                .rotate_left(5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(k)
                .wrapping_add(w[i]);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = temp;
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
    }
    let mut out = [0u8; 20];
    for (i, word) in h.iter().enumerate() {
        out[4 * i..4 * i + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

/// Adapter so the generic HMAC can call SHA-256 through a plain function pointer.
fn sha256_vec(data: &[u8]) -> Vec<u8> {
    sha256(data).to_vec()
}

/// Adapter so the generic HMAC can call SHA-1 through a plain function pointer.
fn sha1_vec(data: &[u8]) -> Vec<u8> {
    sha1(data).to_vec()
}

/// Generic HMAC (RFC 2104) for hash functions with a 64-byte block size.
fn hmac_generic(key: &[u8], msg: &[u8], hash: fn(&[u8]) -> Vec<u8>) -> Vec<u8> {
    // Keys longer than the block size are hashed first.
    let mut k = if key.len() > 64 { hash(key) } else { key.to_vec() };
    k.resize(64, 0);
    let mut inner: Vec<u8> = k.iter().map(|b| b ^ 0x36).collect();
    inner.extend_from_slice(msg);
    let inner_hash = hash(&inner);
    let mut outer: Vec<u8> = k.iter().map(|b| b ^ 0x5c).collect();
    outer.extend_from_slice(&inner_hash);
    hash(&outer)
}

/// HMAC-SHA256 of `msg` under `key`.
pub fn hmac_sha256(key: &[u8], msg: &[u8]) -> [u8; 32] {
    let v = hmac_generic(key, msg, sha256_vec);
    let mut out = [0u8; 32];
    out.copy_from_slice(&v);
    out
}

/// HMAC-SHA1 of `msg` under `key` (used by TOTP).
pub fn hmac_sha1(key: &[u8], msg: &[u8]) -> [u8; 20] {
    let v = hmac_generic(key, msg, sha1_vec);
    let mut out = [0u8; 20];
    out.copy_from_slice(&v);
    out
}

/// PBKDF2 (RFC 8018) with HMAC-SHA256, producing a single 32-byte block.
/// This is the iterated-HMAC-with-salt construction used for password hashing.
pub fn pbkdf2_hmac_sha256(password: &[u8], salt: &[u8], iterations: u32) -> [u8; 32] {
    let iterations = iterations.max(1);
    // U1 = HMAC(password, salt || INT_32_BE(1))
    let mut first = salt.to_vec();
    first.extend_from_slice(&1u32.to_be_bytes());
    let mut u = hmac_sha256(password, &first);
    let mut t = u;
    for _ in 1..iterations {
        u = hmac_sha256(password, &u);
        for i in 0..32 {
            t[i] ^= u[i];
        }
    }
    t
}

/// Constant-time equality for byte slices (length differences are not hidden).
pub fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for i in 0..a.len() {
        diff |= a[i] ^ b[i];
    }
    diff == 0
}

/// Lower-case hexadecimal encoding.
pub fn hex_encode(data: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(data.len() * 2);
    for b in data {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

/// Decodes hexadecimal text; returns `None` on odd length or invalid digits.
pub fn hex_decode(s: &str) -> Option<Vec<u8>> {
    let bytes = s.as_bytes();
    if bytes.len() % 2 != 0 {
        return None;
    }
    let mut out = Vec::with_capacity(bytes.len() / 2);
    for pair in bytes.chunks(2) {
        let hi = (pair[0] as char).to_digit(16)?;
        let lo = (pair[1] as char).to_digit(16)?;
        out.push((hi * 16 + lo) as u8);
    }
    Some(out)
}

/// URL-safe base64 alphabet (RFC 4648 section 5).
const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// URL-safe base64 encoding without padding.
pub fn base64url_encode(data: &[u8]) -> String {
    let mut out = String::with_capacity(data.len() * 4 / 3 + 2);
    for chunk in data.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(B64[((n >> 18) & 63) as usize] as char);
        out.push(B64[((n >> 12) & 63) as usize] as char);
        if chunk.len() > 1 {
            out.push(B64[((n >> 6) & 63) as usize] as char);
        }
        if chunk.len() > 2 {
            out.push(B64[(n & 63) as usize] as char);
        }
    }
    out
}

/// Decodes URL-safe base64 (padding optional). Returns `None` on invalid characters.
pub fn base64url_decode(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    let mut acc: u32 = 0;
    let mut bits: u32 = 0;
    for c in s.trim_end_matches('=').bytes() {
        let v: u32 = match c {
            b'A'..=b'Z' => (c - b'A') as u32,
            b'a'..=b'z' => (c - b'a') as u32 + 26,
            b'0'..=b'9' => (c - b'0') as u32 + 52,
            b'-' => 62,
            b'_' => 63,
            _ => return None,
        };
        acc = (acc << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((acc >> bits) & 0xff) as u8);
        }
    }
    Some(out)
}

/// RFC 4648 base32 alphabet.
const B32: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

/// Base32 encoding without padding (used for TOTP shared secrets).
pub fn base32_encode(data: &[u8]) -> String {
    let mut out = String::new();
    let mut acc: u32 = 0;
    let mut bits: u32 = 0;
    for &b in data {
        acc = (acc << 8) | b as u32;
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            out.push(B32[((acc >> bits) & 31) as usize] as char);
        }
        // Keep the accumulator small; only the low `bits` bits matter.
        acc &= (1u32 << bits) - 1;
    }
    if bits > 0 {
        out.push(B32[((acc << (5 - bits)) & 31) as usize] as char);
    }
    out
}

/// Decodes base32 text, ignoring padding, spaces and letter case.
pub fn base32_decode(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut acc: u32 = 0;
    let mut bits: u32 = 0;
    for ch in s.chars() {
        if ch == '=' || ch == ' ' || ch == '-' {
            continue;
        }
        let up = ch.to_ascii_uppercase();
        let v = B32.iter().position(|&x| x as char == up)? as u32;
        acc = (acc << 5) | v;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            out.push(((acc >> bits) & 0xff) as u8);
            acc &= (1u32 << bits) - 1;
        }
    }
    Some(out)
}

/// Seconds since the Unix epoch.
pub fn unix_now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Returns `n` unpredictable bytes.
///
/// Reads the operating system CSPRNG (`/dev/urandom`) when available. Otherwise it
/// falls back to hashing process-random `RandomState` seeds (which the standard
/// library seeds from the OS) together with the clock and a counter.
pub fn random_bytes(n: usize) -> Vec<u8> {
    if let Ok(mut f) = std::fs::File::open("/dev/urandom") {
        let mut buf = vec![0u8; n];
        if f.read_exact(&mut buf).is_ok() {
            return buf;
        }
    }
    let mut out: Vec<u8> = Vec::with_capacity(n + 32);
    let mut counter: u64 = 0;
    while out.len() < n {
        counter += 1;
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
        let mut hasher = RandomState::new().build_hasher();
        hasher.write_u64(counter);
        hasher.write_u128(nanos);
        let seed = hasher.finish();
        let mut material = Vec::new();
        material.extend_from_slice(&seed.to_be_bytes());
        material.extend_from_slice(&counter.to_be_bytes());
        material.extend_from_slice(&nanos.to_be_bytes());
        out.extend_from_slice(&sha256(&material));
    }
    out.truncate(n);
    out
}

/// Returns `n` random bytes rendered as `2 * n` lower-case hex characters.
pub fn random_hex(n: usize) -> String {
    hex_encode(&random_bytes(n))
}

/// Generates an RFC 6238 TOTP code using HMAC-SHA1 from a Base32-encoded secret.
///
/// Returns `None` if `secret_base32` is invalid Base32, `step_secs == 0`, or `digits` is outside `1..=9`.
pub fn totp_generate(
    secret_base32: &str,
    timestamp_secs: u64,
    step_secs: u64,
    digits: u32,
) -> Option<String> {
    if step_secs == 0 || digits == 0 || digits > 9 {
        return None;
    }
    let key = base32_decode(secret_base32)?;
    let counter = timestamp_secs / step_secs;
    let mac = hmac_sha1(&key, &counter.to_be_bytes());
    let offset = (mac[19] & 0x0f) as usize;
    let binary = (((mac[offset] & 0x7f) as u32) << 24)
        | ((mac[offset + 1] as u32) << 16)
        | ((mac[offset + 2] as u32) << 8)
        | (mac[offset + 3] as u32);
    let modulo = 10u32.pow(digits);
    let otp = binary % modulo;
    Some(format!("{:0width$}", otp, width = digits as usize))
}

/// Verifies an RFC 6238 TOTP code within `+/- window` time steps using constant-time comparison.
pub fn totp_verify(
    secret_base32: &str,
    code: &str,
    timestamp_secs: u64,
    step_secs: u64,
    digits: u32,
    window: u64,
) -> bool {
    if step_secs == 0 || digits == 0 || digits > 9 {
        return false;
    }
    let min_t = timestamp_secs.saturating_sub(window.saturating_mul(step_secs));
    let max_t = timestamp_secs.saturating_add(window.saturating_mul(step_secs));
    let mut t = min_t;
    while t <= max_t {
        if let Some(expected) = totp_generate(secret_base32, t, step_secs, digits) {
            if constant_time_eq(expected.as_bytes(), code.as_bytes()) {
                return true;
            }
        }
        match t.checked_add(step_secs) {
            Some(next) => t = next,
            None => break,
        }
    }
    false
}

/// Builds an `otpauth://totp/...` provisioning URI compatible with authenticator apps.
pub fn totp_uri(secret_base32: &str, account: &str, issuer: &str) -> String {
    format!(
        "otpauth://totp/{}:{}?secret={}&issuer={}&algorithm=SHA1&digits=6&period=30",
        issuer, account, secret_base32, issuer
    )
}

/// Hashes a password with a random 16-byte salt using PBKDF2-HMAC-SHA256.
///
/// Output format: `pbkdf2_sha256$<iterations>$<salt_hex>$<hash_hex>`.
pub fn hash_password(password: &str, iterations: u32) -> String {
    let iters = iterations.max(1);
    let salt = random_bytes(16);
    let dk = pbkdf2_hmac_sha256(password.as_bytes(), &salt, iters);
    format!(
        "pbkdf2_sha256${}${}${}",
        iters,
        hex_encode(&salt),
        hex_encode(&dk)
    )
}

/// Verifies a password against a hash produced by [`hash_password`] in constant time.
pub fn verify_password(password: &str, encoded: &str) -> bool {
    let mut parts = encoded.split('$');
    let scheme = match parts.next() {
        Some(s) if s == "pbkdf2_sha256" => s,
        _ => return false,
    };
    let _ = scheme;
    let iters: u32 = match parts.next().and_then(|s| s.parse().ok()) {
        Some(v) if v >= 1 => v,
        _ => return false,
    };
    let salt = match parts.next().and_then(hex_decode) {
        Some(s) => s,
        None => return false,
    };
    let expected = match parts.next().and_then(hex_decode) {
        Some(h) if h.len() == 32 => h,
        _ => return false,
    };
    if parts.next().is_some() {
        return false;
    }
    let actual = pbkdf2_hmac_sha256(password.as_bytes(), &salt, iters);
    constant_time_eq(&actual, &expected)
}

/// Signs a string payload with HMAC-SHA256 and an explicit expiration timestamp (`now_secs + ttl_secs`).
///
/// Token format: `<base64url(exp|payload)>.<base64url(hmac_sha256)>`.
pub fn sign_token_at(payload: &str, secret: &[u8], now_secs: u64, ttl_secs: u64) -> String {
    let exp = now_secs.saturating_add(ttl_secs);
    let body = format!("{}|{}", exp, payload);
    let encoded_body = base64url_encode(body.as_bytes());
    let sig = hmac_sha256(secret, encoded_body.as_bytes());
    format!("{}.{}", encoded_body, base64url_encode(&sig))
}

/// Signs a string payload with HMAC-SHA256 using the current Unix clock and `ttl_secs`.
pub fn sign_token(payload: &str, secret: &[u8], ttl_secs: u64) -> String {
    sign_token_at(payload, secret, unix_now(), ttl_secs)
}

/// Verifies an HMAC-SHA256 signed token at a specific Unix timestamp `now_secs`.
///
/// Returns `Some(payload)` if the signature is valid and the token has not expired.
pub fn verify_token_at(token: &str, secret: &[u8], now_secs: u64) -> Option<String> {
    let (encoded_body, encoded_sig) = token.split_once('.')?;
    if encoded_sig.contains('.') {
        return None;
    }
    let provided_sig = base64url_decode(encoded_sig)?;
    let expected_sig = hmac_sha256(secret, encoded_body.as_bytes());
    if !constant_time_eq(&provided_sig, &expected_sig) {
        return None;
    }
    let raw_body = base64url_decode(encoded_body)?;
    let body_str = String::from_utf8(raw_body).ok()?;
    let (exp_str, payload) = body_str.split_once('|')?;
    let exp: u64 = exp_str.parse().ok()?;
    if now_secs > exp {
        return None;
    }
    Some(payload.to_string())
}

/// Verifies an HMAC-SHA256 signed token against the current Unix clock.
pub fn verify_token(token: &str, secret: &[u8]) -> Option<String> {
    verify_token_at(token, secret, unix_now())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_known_vectors() {
        assert_eq!(
            hex_encode(&sha256(b"abc")),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            hex_encode(&sha256(b"")),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
    }

    #[test]
    fn sha1_known_vector() {
        assert_eq!(hex_encode(&sha1(b"abc")), "a9993e364706816aba3e25717850c26c9cd0d89d");
    }

    #[test]
    fn hmac_known_vector() {
        let mac = hmac_sha256(b"key", b"The quick brown fox jumps over the lazy dog");
        assert_eq!(hex_encode(&mac), "f7bc83f430538424b13298e6aa6fb143ef4d59a14946175997479dbc2d1a3cd8");
    }

    #[test]
    fn codecs_round_trip() {
        let data = b"hello world \x00\xff";
        assert_eq!(hex_decode(&hex_encode(data)).unwrap(), data.to_vec());
        assert_eq!(base64url_decode(&base64url_encode(data)).unwrap(), data.to_vec());
        assert_eq!(base32_decode(&base32_encode(data)).unwrap(), data.to_vec());
        assert_eq!(base32_encode(b"foobar"), "MZXW6YTBOI");
        assert_eq!(base64url_encode(b"foobar"), "Zm9vYmFy");
        assert!(hex_decode("zz").is_none());
    }

    #[test]
    fn constant_time_eq_works() {
        assert!(constant_time_eq(b"abc", b"abc"));
        assert!(!constant_time_eq(b"abc", b"abd"));
        assert!(!constant_time_eq(b"abc", b"ab"));
    }

    #[test]
    fn pbkdf2_is_deterministic_and_salted() {
        let a = pbkdf2_hmac_sha256(b"pw", b"salt1", 10);
        let b = pbkdf2_hmac_sha256(b"pw", b"salt1", 10);
        let c = pbkdf2_hmac_sha256(b"pw", b"salt2", 10);
        assert_eq!(a, b);
        assert_ne!(a, c);
    }

    #[test]
    fn random_bytes_have_requested_length_and_differ() {
        let a = random_bytes(32);
        let b = random_bytes(32);
        assert_eq!(a.len(), 32);
        assert_ne!(a, b);
        assert_eq!(random_hex(8).len(), 16);
    }

    #[test]
    fn totp_rfc6238_vector_and_verify() {
        // RFC 6238 SHA-1 test secret "12345678901234567890" encoded in Base32.
        let secret = base32_encode(b"12345678901234567890");
        assert_eq!(totp_generate(&secret, 59, 30, 8).as_deref(), Some("94287082"));
        assert_eq!(totp_generate(&secret, 59, 30, 6).as_deref(), Some("287082"));
        assert!(totp_verify(&secret, "287082", 59, 30, 6, 0));
        assert!(totp_verify(&secret, "287082", 89, 30, 6, 1));
        assert!(!totp_verify(&secret, "000000", 59, 30, 6, 1));
        let uri = totp_uri(&secret, "alice@example.com", "DjongRS");
        assert!(uri.starts_with("otpauth://totp/DjongRS:alice@example.com?secret="));
    }

    #[test]
    fn password_hash_and_verify_round_trip() {
        let hashed = hash_password("correct-horse-battery-staple", 25);
        assert!(hashed.starts_with("pbkdf2_sha256$25$"));
        assert!(verify_password("correct-horse-battery-staple", &hashed));
        assert!(!verify_password("wrong-password", &hashed));
        assert!(!verify_password("correct-horse-battery-staple", "invalid$format"));
    }

    #[test]
    fn token_sign_and_verify_with_expiry_and_tamper_check() {
        let secret = b"super-secret-signing-key";
        let token = sign_token_at("user:42:admin", secret, 1_000, 60);
        assert_eq!(
            verify_token_at(&token, secret, 1_030).as_deref(),
            Some("user:42:admin")
        );
        // Expired token must be rejected.
        assert!(verify_token_at(&token, secret, 1_061).is_none());
        // Wrong secret must be rejected.
        assert!(verify_token_at(&token, b"other-key", 1_030).is_none());
        // Tampered token must be rejected.
        let mut tampered = token.clone();
        tampered.push('x');
        assert!(verify_token_at(&tampered, secret, 1_030).is_none());
    }
}
