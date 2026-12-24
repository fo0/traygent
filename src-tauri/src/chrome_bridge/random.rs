//! Random values nobody can guess, from the operating system's own generator. The app's
//! `service::nonce` only keeps names apart and must never become a credential.
use crate::recents::hex_prefix;

const BYTES: usize = 16;

/// 128 random bits as 32 hex digits; `None` when the system has none to give.
pub(super) fn token() -> Option<String> {
    let mut bytes = [0; BYTES];
    fill(&mut bytes).then(|| hex_prefix(&bytes, BYTES * 2))
}

/// Whether `text` has the form of a [`token`].
pub(super) fn is_token(text: &str) -> bool {
    let digit = |byte: u8| matches!(byte, b'0'..=b'9' | b'a'..=b'f');
    text.len() == BYTES * 2 && text.bytes().all(digit)
}

#[cfg(windows)]
fn fill(bytes: &mut [u8; BYTES]) -> bool {
    use windows_sys::Win32::Security::Cryptography::{
        BCryptGenRandom, BCRYPT_USE_SYSTEM_PREFERRED_RNG,
    };
    // SAFETY: the pointer and the length describe `bytes`, which outlives the call; without
    // an algorithm handle the flag names the system's generator.
    let status = unsafe {
        BCryptGenRandom(
            std::ptr::null_mut(),
            bytes.as_mut_ptr(),
            BYTES as u32,
            BCRYPT_USE_SYSTEM_PREFERRED_RNG,
        )
    };
    status == 0
}

#[cfg(not(windows))]
fn fill(bytes: &mut [u8; BYTES]) -> bool {
    use std::io::Read;
    let source = std::fs::File::open("/dev/urandom");
    source.is_ok_and(|mut source| source.read_exact(bytes).is_ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_token_is_new_and_has_128_bits() {
        let tokens: std::collections::HashSet<_> = (0..100).map(|_| token().unwrap()).collect();
        assert_eq!(tokens.len(), 100);
        for token in tokens {
            assert_eq!(token.len(), 32);
            assert!(is_token(&token), "{token}");
            assert!(!is_token(&token[1..]) && !is_token(&format!("{token}0")));
        }
        assert!(!is_token(&"A".repeat(32)) && !is_token(&"g".repeat(32)));
    }
}
