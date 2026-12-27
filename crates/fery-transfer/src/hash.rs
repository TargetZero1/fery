//! BLAKE3 integrity hashing helpers for verified transfers.

/// Compute the lowercase hex BLAKE3 digest of `bytes`.
pub fn blake3_hex(bytes: &[u8]) -> String {
    blake3::hash(bytes).to_hex().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blake3_is_deterministic_64_hex_chars() {
        let a = blake3_hex(b"fery transfer");
        let b = blake3_hex(b"fery transfer");
        let c = blake3_hex(b"fery other");
        assert_eq!(a, b);
        assert_ne!(a, c);
        assert_eq!(a.len(), 64);
    }
}
