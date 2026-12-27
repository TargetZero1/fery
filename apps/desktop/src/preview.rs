use bytes::Bytes;

pub const MAX_PREVIEW_BYTES: usize = 256 * 1024;
const MAX_PREVIEW_LINES: usize = 240;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PreviewKind {
    Text,
    Binary,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreviewData {
    pub name: String,
    pub path: String,
    pub total_bytes: usize,
    pub truncated: bool,
    pub kind: PreviewKind,
    pub body: String,
}

pub fn build_preview(name: String, path: String, data: &Bytes) -> PreviewData {
    let total_bytes = data.len();
    let truncated = total_bytes > MAX_PREVIEW_BYTES;
    let slice = if truncated {
        &data[..MAX_PREVIEW_BYTES]
    } else {
        &data[..]
    };

    if is_probably_text(slice) {
        let text = String::from_utf8_lossy(slice);
        let mut lines: Vec<&str> = text.lines().take(MAX_PREVIEW_LINES).collect();
        let line_clipped = text.lines().count() > MAX_PREVIEW_LINES;
        if line_clipped {
            lines.push("... (remaining lines omitted)");
        }
        PreviewData {
            name,
            path,
            total_bytes,
            truncated: truncated || line_clipped,
            kind: PreviewKind::Text,
            body: lines.join("\n"),
        }
    } else {
        PreviewData {
            name,
            path,
            total_bytes,
            truncated,
            kind: PreviewKind::Binary,
            body: format_hex_dump(&slice[..slice.len().min(256)]),
        }
    }
}

fn is_probably_text(slice: &[u8]) -> bool {
    if slice.is_empty() {
        return true;
    }
    if slice.contains(&0) {
        return false;
    }
    std::str::from_utf8(slice).is_ok()
}

fn format_hex_dump(bytes: &[u8]) -> String {
    let mut out = String::new();
    for (row, chunk) in bytes.chunks(16).enumerate() {
        out.push_str(&format!("{:04x}: ", row * 16));
        for b in chunk {
            out.push_str(&format!("{b:02x} "));
        }
        for _ in chunk.len()..16 {
            out.push_str("   ");
        }
        out.push(' ');
        for &b in chunk {
            let ch = if (0x20..=0x7e).contains(&b) {
                b as char
            } else {
                '.'
            };
            out.push(ch);
        }
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn previews_utf8_text_and_detects_binary() {
        let text = Bytes::from_static(b"hello\nfery\n");
        let p = build_preview("notes.txt".into(), "notes.txt".into(), &text);
        assert_eq!(p.kind, PreviewKind::Text);
        assert!(!p.truncated);
        assert_eq!(p.body, "hello\nfery");

        let bin = Bytes::from_static(&[0x89, 0x50, 0x4e, 0x47, 0x00, 0x0d, 0x0a, 0x1a]);
        let bp = build_preview("icon.png".into(), "icon.png".into(), &bin);
        assert_eq!(bp.kind, PreviewKind::Binary);
        assert!(bp.body.starts_with("0000: 89 50 4e 47"));
    }

    #[test]
    fn truncates_large_payload_safely() {
        let big = Bytes::from(vec![b'a'; MAX_PREVIEW_BYTES + 128]);
        let p = build_preview("big.log".into(), "big.log".into(), &big);
        assert_eq!(p.kind, PreviewKind::Text);
        assert!(p.truncated);
        assert_eq!(p.total_bytes, MAX_PREVIEW_BYTES + 128);
    }
}
