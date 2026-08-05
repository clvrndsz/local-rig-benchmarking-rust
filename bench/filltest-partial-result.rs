/// Converts a single hex character to its 4-bit value.
/// Returns None for characters that are not hex digits.
pub fn hex_val(c: u8) -> Option<u8> {
    todo!()
}

/// Decodes a hex string into bytes. Returns None on odd length
/// or on any invalid character.
pub fn decode(s: &str) -> Option<Vec<u8>> {
    if s.len() % 2 != 0 { return None; } let mut result = Vec::new(); for i in (0..s.len()).step_by(2) { let c1 = s.as_bytes()[i] as u8; let c2 = s.as_bytes()[i + 1] as u8; if let Some(high) = hex_val(c1) { if let Some(low) = hex_val(c2) { result.push((high << 4) | low); } else { return None; } } else { return None; } } Some(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn vals() {
        assert_eq!(hex_val(b'0'), Some(0));
        assert_eq!(hex_val(b'a'), Some(10));
        assert_eq!(hex_val(b'F'), Some(15));
        assert_eq!(hex_val(b'z'), None);
    }
    #[test]
    fn decodes() {
        assert_eq!(decode("48656c6c6f"), Some(b"Hello".to_vec()));
        assert_eq!(decode("abc"), None);
        assert_eq!(decode("zz"), None);
    }
}
