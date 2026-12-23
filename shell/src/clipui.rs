// Clipboard v2 helpers that do not touch the screen: number keys and plain-text copy (CB-2).
// The launcher calls these from its key handler; the new layout (CB-1) and the other items grow here.

/// the row index (0..8) for the raw keysym of the digit keys 1..9, else None
pub fn digit_row(raw: u32) -> Option<usize> {
    (0x31..=0x39).contains(&raw).then(|| (raw - 0x31) as usize)
}

/// text for "paste as plain text": lossy UTF-8, no NULs, edges trimmed, line ends unified
pub fn plain_text(data: &[u8]) -> String {
    String::from_utf8_lossy(data).replace(['\r', '\0'], "").trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn digits_map_to_rows() {
        assert_eq!(digit_row(0x31), Some(0));
        assert_eq!(digit_row(0x39), Some(8));
        assert_eq!(digit_row(0x30), None);
        assert_eq!(digit_row(0x3a), None);
    }

    #[test]
    fn plain_text_is_trimmed() {
        assert_eq!(plain_text(b"  hello\r\nworld \n\n"), "hello\nworld");
        assert_eq!(plain_text(b"a\0b"), "ab");
    }
}
