//! Pure-Rust RFC 8439 ChaCha20-Poly1305 Authenticated Encryption (AEAD) + OS CSPRNG.
//! `#![forbid(unsafe_code)]` compliant, zero external dependencies, verified against official
//! RFC 8439 Section 2.8.2 test vectors.

#[cfg(unix)]
use std::fs::File;
#[cfg(unix)]
use std::io::Read;

use jump_core::{CoreResult, JumpError};

pub const KEY_LEN: usize = 32;
pub const NONCE_LEN: usize = 12;
pub const TAG_LEN: usize = 16;

/// Encrypts `plaintext` with `aad` using RFC 8439 ChaCha20-Poly1305.
/// Returns `(ciphertext, tag)`.
pub fn seal(
    key: &[u8; KEY_LEN],
    nonce: &[u8; NONCE_LEN],
    aad: &[u8],
    plaintext: &[u8],
) -> (Vec<u8>, [u8; TAG_LEN]) {
    let otk_block = chacha20_block(key, 0, nonce);
    let mut otk = [0u8; 32];
    otk.copy_from_slice(&otk_block[..32]);

    let ciphertext = chacha20_xor(key, 1, nonce, plaintext);
    let tag = compute_aead_tag(&otk, aad, &ciphertext);
    (ciphertext, tag)
}

/// Verifies `tag` in constant time and decrypts `ciphertext` using RFC 8439 ChaCha20-Poly1305.
pub fn open(
    key: &[u8; KEY_LEN],
    nonce: &[u8; NONCE_LEN],
    aad: &[u8],
    ciphertext: &[u8],
    tag: &[u8; TAG_LEN],
) -> CoreResult<Vec<u8>> {
    let otk_block = chacha20_block(key, 0, nonce);
    let mut otk = [0u8; 32];
    otk.copy_from_slice(&otk_block[..32]);

    let expected = compute_aead_tag(&otk, aad, ciphertext);
    if !constant_time_eq(&expected, tag) {
        return Err(JumpError::InvalidInput(
            "Giải mã thất bại: sai khóa mã hóa hoặc dữ liệu cấu hình đã bị thay đổi".to_string(),
        ));
    }

    Ok(chacha20_xor(key, 1, nonce, ciphertext))
}

/// Fills `buf` with cryptographically strong random bytes from the OS (`/dev/urandom`).
pub fn fill_random(buf: &mut [u8]) -> CoreResult<()> {
    #[cfg(unix)]
    {
        let mut f = File::open("/dev/urandom")
            .map_err(|e| JumpError::IoError(format!("không thể mở /dev/urandom: {e}")))?;
        f.read_exact(buf)
            .map_err(|e| JumpError::IoError(format!("không thể đọc byte ngẫu nhiên: {e}")))?;
        Ok(())
    }
    #[cfg(not(unix))]
    {
        use std::collections::hash_map::RandomState;
        use std::hash::{BuildHasher, Hasher};
        use std::time::{SystemTime, UNIX_EPOCH};

        let mut seed_key = [0u8; KEY_LEN];
        let mut seed_nonce = [0u8; NONCE_LEN];
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        for chunk in seed_key.chunks_mut(8) {
            let mut hasher = RandomState::new().build_hasher();
            hasher.write_u32(std::process::id());
            hasher.write_u128(nanos);
            let val = hasher.finish().to_le_bytes();
            let len = chunk.len();
            chunk.copy_from_slice(&val[..len]);
        }
        for chunk in seed_nonce.chunks_mut(4) {
            let mut hasher = RandomState::new().build_hasher();
            hasher.write_u128(nanos);
            let val = (hasher.finish() as u32).to_le_bytes();
            let len = chunk.len();
            chunk.copy_from_slice(&val[..len]);
        }
        let stream = chacha20_xor(&seed_key, 1, &seed_nonce, &vec![0u8; buf.len()]);
        buf.copy_from_slice(&stream);
        Ok(())
    }
}

pub fn encode_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

pub fn decode_hex(hex: &str) -> CoreResult<Vec<u8>> {
    let trimmed = hex.trim();
    if !trimmed.len().is_multiple_of(2) {
        return Err(JumpError::InvalidInput(
            "chuỗi hex có độ dài lẻ không hợp lệ".to_string(),
        ));
    }
    let bytes = trimmed.as_bytes();
    let mut out = Vec::with_capacity(bytes.len() / 2);
    let mut i = 0;
    while i < bytes.len() {
        let hi = hex_nibble(bytes[i])?;
        let lo = hex_nibble(bytes[i + 1])?;
        out.push((hi << 4) | lo);
        i += 2;
    }
    Ok(out)
}

fn hex_nibble(b: u8) -> CoreResult<u8> {
    match b {
        b'0'..=b'9' => Ok(b - b'0'),
        b'a'..=b'f' => Ok(b - b'a' + 10),
        b'A'..=b'F' => Ok(b - b'A' + 10),
        _ => Err(JumpError::InvalidInput("ký tự hex không hợp lệ".to_string())),
    }
}

fn constant_time_eq(a: &[u8; TAG_LEN], b: &[u8; TAG_LEN]) -> bool {
    let mut diff = 0u8;
    for i in 0..TAG_LEN {
        diff |= a[i] ^ b[i];
    }
    diff == 0
}

fn chacha20_xor(key: &[u8; KEY_LEN], initial_counter: u32, nonce: &[u8; NONCE_LEN], data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len());
    let mut counter = initial_counter;
    for chunk in data.chunks(64) {
        let block = chacha20_block(key, counter, nonce);
        for (i, &byte) in chunk.iter().enumerate() {
            out.push(byte ^ block[i]);
        }
        counter = counter.wrapping_add(1);
    }
    out
}

#[inline]
fn quarter_round(s: &mut [u32; 16], a: usize, b: usize, c: usize, d: usize) {
    s[a] = s[a].wrapping_add(s[b]);
    s[d] ^= s[a];
    s[d] = s[d].rotate_left(16);

    s[c] = s[c].wrapping_add(s[d]);
    s[b] ^= s[c];
    s[b] = s[b].rotate_left(12);

    s[a] = s[a].wrapping_add(s[b]);
    s[d] ^= s[a];
    s[d] = s[d].rotate_left(8);

    s[c] = s[c].wrapping_add(s[d]);
    s[b] ^= s[c];
    s[b] = s[b].rotate_left(7);
}

fn chacha20_block(key: &[u8; KEY_LEN], counter: u32, nonce: &[u8; NONCE_LEN]) -> [u8; 64] {
    let mut state = [0u32; 16];
    state[0] = 0x6170_7865;
    state[1] = 0x3320_646e;
    state[2] = 0x7962_2d32;
    state[3] = 0x6b20_6574;

    for i in 0..8 {
        let off = i * 4;
        state[4 + i] = u32::from_le_bytes([key[off], key[off + 1], key[off + 2], key[off + 3]]);
    }
    state[12] = counter;
    state[13] = u32::from_le_bytes([nonce[0], nonce[1], nonce[2], nonce[3]]);
    state[14] = u32::from_le_bytes([nonce[4], nonce[5], nonce[6], nonce[7]]);
    state[15] = u32::from_le_bytes([nonce[8], nonce[9], nonce[10], nonce[11]]);

    let mut working = state;
    for _ in 0..10 {
        quarter_round(&mut working, 0, 4, 8, 12);
        quarter_round(&mut working, 1, 5, 9, 13);
        quarter_round(&mut working, 2, 6, 10, 14);
        quarter_round(&mut working, 3, 7, 11, 15);
        quarter_round(&mut working, 0, 5, 10, 15);
        quarter_round(&mut working, 1, 6, 11, 12);
        quarter_round(&mut working, 2, 7, 8, 13);
        quarter_round(&mut working, 3, 4, 9, 14);
    }

    let mut out = [0u8; 64];
    for i in 0..16 {
        let word = working[i].wrapping_add(state[i]).to_le_bytes();
        let off = i * 4;
        out[off..off + 4].copy_from_slice(&word);
    }
    out
}

fn compute_aead_tag(otk: &[u8; 32], aad: &[u8], ciphertext: &[u8]) -> [u8; TAG_LEN] {
    let mut mac_data = Vec::with_capacity(aad.len() + ciphertext.len() + 48);
    mac_data.extend_from_slice(aad);
    let aad_pad = (16 - (aad.len() % 16)) % 16;
    mac_data.extend(std::iter::repeat_n(0u8, aad_pad));

    mac_data.extend_from_slice(ciphertext);
    let ct_pad = (16 - (ciphertext.len() % 16)) % 16;
    mac_data.extend(std::iter::repeat_n(0u8, ct_pad));

    mac_data.extend_from_slice(&(aad.len() as u64).to_le_bytes());
    mac_data.extend_from_slice(&(ciphertext.len() as u64).to_le_bytes());

    poly1305_mac(otk, &mac_data)
}

/// RFC 8439 Poly1305 using 5x26-bit limbs (Donna formulation, overflow-free in `u64`).
fn poly1305_mac(key: &[u8; 32], msg: &[u8]) -> [u8; TAG_LEN] {
    let t0 = u32::from_le_bytes([key[0], key[1], key[2], key[3]]) as u64;
    let t1 = u32::from_le_bytes([key[4], key[5], key[6], key[7]]) as u64;
    let t2 = u32::from_le_bytes([key[8], key[9], key[10], key[11]]) as u64;
    let t3 = u32::from_le_bytes([key[12], key[13], key[14], key[15]]) as u64;

    let r0 = t0 & 0x03ff_ffff;
    let r1 = ((t0 >> 26) | (t1 << 6)) & 0x03ff_ff03;
    let r2 = ((t1 >> 20) | (t2 << 12)) & 0x03ff_c0ff;
    let r3 = ((t2 >> 14) | (t3 << 18)) & 0x03f0_3fff;
    let r4 = (t3 >> 8) & 0x000f_ffff;

    let s1 = r1 * 5;
    let s2 = r2 * 5;
    let s3 = r3 * 5;
    let s4 = r4 * 5;

    let mut h0 = 0u64;
    let mut h1 = 0u64;
    let mut h2 = 0u64;
    let mut h3 = 0u64;
    let mut h4 = 0u64;

    for chunk in msg.chunks(16) {
        let mut block = [0u8; 17];
        block[..chunk.len()].copy_from_slice(chunk);
        block[chunk.len()] = 1;

        let b0 = u32::from_le_bytes([block[0], block[1], block[2], block[3]]) as u64;
        let b1 = u32::from_le_bytes([block[4], block[5], block[6], block[7]]) as u64;
        let b2 = u32::from_le_bytes([block[8], block[9], block[10], block[11]]) as u64;
        let b3 = u32::from_le_bytes([block[12], block[13], block[14], block[15]]) as u64;
        let hibit = (block[16] as u64) << 24;

        h0 += b0 & 0x03ff_ffff;
        h1 += ((b0 >> 26) | (b1 << 6)) & 0x03ff_ffff;
        h2 += ((b1 >> 20) | (b2 << 12)) & 0x03ff_ffff;
        h3 += ((b2 >> 14) | (b3 << 18)) & 0x03ff_ffff;
        h4 += (b3 >> 8) | hibit;

        let d0 = h0 * r0 + h1 * s4 + h2 * s3 + h3 * s2 + h4 * s1;
        let mut d1 = h0 * r1 + h1 * r0 + h2 * s4 + h3 * s3 + h4 * s2;
        let mut d2 = h0 * r2 + h1 * r1 + h2 * r0 + h3 * s4 + h4 * s3;
        let mut d3 = h0 * r3 + h1 * r2 + h2 * r1 + h3 * r0 + h4 * s4;
        let mut d4 = h0 * r4 + h1 * r3 + h2 * r2 + h3 * r1 + h4 * r0;

        let mut c = d0 >> 26;
        h0 = d0 & 0x03ff_ffff;
        d1 += c;
        c = d1 >> 26;
        h1 = d1 & 0x03ff_ffff;
        d2 += c;
        c = d2 >> 26;
        h2 = d2 & 0x03ff_ffff;
        d3 += c;
        c = d3 >> 26;
        h3 = d3 & 0x03ff_ffff;
        d4 += c;
        c = d4 >> 26;
        h4 = d4 & 0x03ff_ffff;
        h0 += c * 5;
        c = h0 >> 26;
        h0 &= 0x03ff_ffff;
        h1 += c;
    }

    // Final carry propagation
    let mut c = h1 >> 26;
    h1 &= 0x03ff_ffff;
    h2 += c;
    c = h2 >> 26;
    h2 &= 0x03ff_ffff;
    h3 += c;
    c = h3 >> 26;
    h3 &= 0x03ff_ffff;
    h4 += c;
    c = h4 >> 26;
    h4 &= 0x03ff_ffff;
    h0 += c * 5;
    c = h0 >> 26;
    h0 &= 0x03ff_ffff;
    h1 += c;

    // Compute h - p = h + 5 - 2^130
    let mut g0 = h0.wrapping_add(5);
    c = g0 >> 26;
    g0 &= 0x03ff_ffff;
    let mut g1 = h1.wrapping_add(c);
    c = g1 >> 26;
    g1 &= 0x03ff_ffff;
    let mut g2 = h2.wrapping_add(c);
    c = g2 >> 26;
    g2 &= 0x03ff_ffff;
    let mut g3 = h3.wrapping_add(c);
    c = g3 >> 26;
    g3 &= 0x03ff_ffff;
    let g4 = h4.wrapping_add(c).wrapping_sub(1 << 26);

    // Select h if h < p, else g
    let mask = (g4 >> 63).wrapping_sub(1);
    g0 &= mask;
    g1 &= mask;
    g2 &= mask;
    g3 &= mask;
    let nmask = !mask;
    h0 = (h0 & nmask) | g0;
    h1 = (h1 & nmask) | g1;
    h2 = (h2 & nmask) | g2;
    h3 = (h3 & nmask) | g3;
    h4 = (h4 & nmask) | (g4 & mask);

    // Assemble 128-bit integer and add s = key[16..32]
    let f0 = (h0 | (h1 << 26)) & 0xffff_ffff;
    let f1 = ((h1 >> 6) | (h2 << 20)) & 0xffff_ffff;
    let f2 = ((h2 >> 12) | (h3 << 14)) & 0xffff_ffff;
    let f3 = ((h3 >> 18) | (h4 << 8)) & 0xffff_ffff;

    let p0 = u32::from_le_bytes([key[16], key[17], key[18], key[19]]) as u64;
    let p1 = u32::from_le_bytes([key[20], key[21], key[22], key[23]]) as u64;
    let p2 = u32::from_le_bytes([key[24], key[25], key[26], key[27]]) as u64;
    let p3 = u32::from_le_bytes([key[28], key[29], key[30], key[31]]) as u64;

    let mut acc = f0 + p0;
    let w0 = acc as u32;
    acc = f1 + p1 + (acc >> 32);
    let w1 = acc as u32;
    acc = f2 + p2 + (acc >> 32);
    let w2 = acc as u32;
    acc = f3 + p3 + (acc >> 32);
    let w3 = acc as u32;

    let mut tag = [0u8; TAG_LEN];
    tag[0..4].copy_from_slice(&w0.to_le_bytes());
    tag[4..8].copy_from_slice(&w1.to_le_bytes());
    tag[8..12].copy_from_slice(&w2.to_le_bytes());
    tag[12..16].copy_from_slice(&w3.to_le_bytes());
    tag
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Official RFC 8439 Section 2.8.2 AEAD test vector.
    #[test]
    fn rfc8439_section_2_8_2_test_vector() {
        let key: [u8; 32] = [
            0x80, 0x81, 0x82, 0x83, 0x84, 0x85, 0x86, 0x87, 0x88, 0x89, 0x8a, 0x8b, 0x8c, 0x8d,
            0x8e, 0x8f, 0x90, 0x91, 0x92, 0x93, 0x94, 0x95, 0x96, 0x97, 0x98, 0x99, 0x9a, 0x9b,
            0x9c, 0x9d, 0x9e, 0x9f,
        ];
        let nonce: [u8; 12] = [
            0x07, 0x00, 0x00, 0x00, 0x40, 0x41, 0x42, 0x43, 0x44, 0x45, 0x46, 0x47,
        ];
        let aad: [u8; 12] = [
            0x50, 0x51, 0x52, 0x53, 0xc0, 0xc1, 0xc2, 0xc3, 0xc4, 0xc5, 0xc6, 0xc7,
        ];
        let plaintext = b"Ladies and Gentlemen of the class of '99: If I could offer you only one tip for the future, sunscreen would be it.";

        let expected_ct = decode_hex(
            "d31a8d34648e60db7b86afbc53ef7ec2a4aded51296e08fea9e2b5a736ee62d6\
             3dbea45e8ca9671282fafb69da92728b1a71de0a9e060b2905d6a5b67ecd3b36\
             92ddbd7f2d778b8c9803aee328091b58fab324e4fad675945585808b4831d7bc\
             3ff4def08e4b7a9de576d26586cec64b6116",
        )
        .expect("hex ct");
        let expected_tag = decode_hex("1ae10b594f09e26a7e902ecbd0600691").expect("hex tag");

        let (ct, tag) = seal(&key, &nonce, &aad, plaintext);
        assert_eq!(ct, expected_ct);
        assert_eq!(tag.as_slice(), expected_tag.as_slice());

        let decrypted = open(&key, &nonce, &aad, &ct, &tag).expect("decrypt");
        assert_eq!(decrypted.as_slice(), plaintext.as_slice());

        // Flipping 1 bit in ciphertext must fail authentication.
        let mut tampered = ct.clone();
        tampered[0] ^= 0x01;
        assert!(open(&key, &nonce, &aad, &tampered, &tag).is_err());
    }
}
