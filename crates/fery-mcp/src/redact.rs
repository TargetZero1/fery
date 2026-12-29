//! Pure-Rust secret redactor for MCP tool outputs and error strings.

/// Scrub common credentials, tokens, PEM blocks, and URL userinfo from `input`.
pub fn redact_secrets(input: &str) -> String {
    let step1 = redact_pem_blocks(input);
    let step2 = redact_aws_keys(&step1);
    let step3 = redact_jwts(&step2);
    let step4 = redact_bearer_tokens(&step3);
    let step5 = redact_url_userinfo(&step4);
    redact_key_value_secrets(&step5)
}

fn redact_pem_blocks(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;

    while let Some(start) = rest.find("-----BEGIN ") {
        out.push_str(&rest[..start]);
        let after_begin = &rest[start..];
        let header_end = after_begin.find("-----").map(|_| "-----BEGIN ".len());
        let is_private_key = header_end
            .and_then(|_| {
                after_begin
                    .find('\n')
                    .or_else(|| after_begin[11..].find("-----").map(|i| i + 16))
            })
            .map(|end_idx| after_begin[..end_idx.min(after_begin.len())].contains("PRIVATE KEY"))
            .unwrap_or(false);

        if !is_private_key {
            out.push_str("-----BEGIN ");
            rest = &after_begin["-----BEGIN ".len()..];
            continue;
        }

        if let Some(end_marker) = after_begin.find("-----END ") {
            let tail = &after_begin[end_marker..];
            let block_end = tail
                .find('\n')
                .map(|nl| end_marker + nl)
                .or_else(|| {
                    tail.find("PRIVATE KEY-----")
                        .map(|p| end_marker + p + "PRIVATE KEY-----".len())
                })
                .unwrap_or(after_begin.len());
            out.push_str("[REDACTED_PEM_KEY]");
            rest = &after_begin[block_end..];
        } else {
            out.push_str("[REDACTED_PEM_KEY]");
            rest = "";
        }
    }

    out.push_str(rest);
    out
}

fn redact_aws_keys(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut i = 0;

    while i < bytes.len() {
        let matches_prefix =
            i + 20 <= bytes.len() && (&bytes[i..i + 4] == b"AKIA" || &bytes[i..i + 4] == b"ASIA");
        if matches_prefix {
            let prev_ok = i == 0 || !is_word_byte(bytes[i - 1]);
            let body_ok = bytes[i + 4..i + 20]
                .iter()
                .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit());
            let next_ok = i + 20 == bytes.len() || !is_word_byte(bytes[i + 20]);
            if prev_ok && body_ok && next_ok {
                out.push_str("[REDACTED_AWS_KEY]");
                i += 20;
                continue;
            }
        }
        let ch = input[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }

    out
}

fn redact_jwts(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut i = 0;

    while i < bytes.len() {
        let prev_ok = i == 0 || !is_b64url(bytes[i - 1]);
        if prev_ok && bytes[i..].starts_with(b"eyJ") {
            let mut end = i;
            while end < bytes.len() && (is_b64url(bytes[end]) || bytes[end] == b'.') {
                end += 1;
            }
            let candidate = &input[i..end];
            let mut parts = candidate.split('.');
            if let (Some(p1), Some(p2), Some(p3), None) =
                (parts.next(), parts.next(), parts.next(), parts.next())
                && p1.len() >= 10
                && p2.len() >= 10
                && p3.len() >= 10
            {
                out.push_str("[REDACTED_JWT]");
                i = end;
                continue;
            }
        }
        let ch = input[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }

    out
}

fn redact_bearer_tokens(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut i = 0;

    while i < bytes.len() {
        let prev_ok = i == 0 || !is_word_byte(bytes[i - 1]);
        if prev_ok
            && i + 7 <= bytes.len()
            && bytes[i..i + 6].eq_ignore_ascii_case(b"bearer")
            && (bytes[i + 6] == b' ' || bytes[i + 6] == b'\t')
        {
            out.push_str(&input[i..i + 6]);
            i += 6;
            while i < bytes.len() && (bytes[i] == b' ' || bytes[i] == b'\t') {
                out.push(bytes[i] as char);
                i += 1;
            }
            let start = i;
            while i < bytes.len() && !is_token_stop(bytes[i]) {
                i += 1;
            }
            if i > start {
                out.push_str("[REDACTED]");
            }
            continue;
        }
        let ch = input[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }

    out
}

fn redact_url_userinfo(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;

    while let Some(scheme_pos) = rest.find("://") {
        let after_scheme = scheme_pos + 3;
        out.push_str(&rest[..after_scheme]);
        let tail = &rest[after_scheme..];
        let auth_end = tail
            .find(['/', '?', '#', ' ', '\t', '\r', '\n', '"', '\''])
            .unwrap_or(tail.len());
        let authority = &tail[..auth_end];
        if let Some(at_pos) = authority.rfind('@') {
            out.push_str("[REDACTED]");
            out.push_str(&authority[at_pos..]);
            rest = &tail[auth_end..];
        } else {
            out.push_str(authority);
            rest = &tail[auth_end..];
        }
    }

    out.push_str(rest);
    out
}

const SECRET_KEYS: &[&str] = &[
    "aws_secret_access_key",
    "access_token",
    "secret_key",
    "api_key",
    "password",
    "passwd",
    "secret",
    "token",
];

fn redact_key_value_secrets(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut i = 0;

    while i < bytes.len() {
        let prev_ok = i == 0 || !is_word_byte(bytes[i - 1]);
        if prev_ok && let Some(key_len) = match_secret_key(&bytes[i..]) {
            let mut j = i + key_len;
            let quote_close = if i > 0 && (bytes[i - 1] == b'"' || bytes[i - 1] == b'\'') {
                Some(bytes[i - 1])
            } else {
                None
            };
            if let Some(q) = quote_close
                && j < bytes.len()
                && bytes[j] == q
            {
                j += 1;
            }
            while j < bytes.len() && (bytes[j] == b' ' || bytes[j] == b'\t') {
                j += 1;
            }
            if j < bytes.len() && (bytes[j] == b'=' || bytes[j] == b':') {
                j += 1;
                while j < bytes.len() && (bytes[j] == b' ' || bytes[j] == b'\t') {
                    j += 1;
                }
                if j < bytes.len() && !matches!(bytes[j], b'\r' | b'\n') {
                    out.push_str(&input[i..j]);
                    if bytes[j] == b'"' || bytes[j] == b'\'' {
                        let q = bytes[j];
                        out.push(q as char);
                        j += 1;
                        while j < bytes.len() && bytes[j] != q && bytes[j] != b'\n' {
                            j += 1;
                        }
                        out.push_str("[REDACTED]");
                        if j < bytes.len() && bytes[j] == q {
                            out.push(q as char);
                            j += 1;
                        }
                    } else {
                        while j < bytes.len() && !is_value_stop(bytes[j]) {
                            j += 1;
                        }
                        out.push_str("[REDACTED]");
                    }
                    i = j;
                    continue;
                }
            }
        }
        let ch = input[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }

    out
}

fn match_secret_key(slice: &[u8]) -> Option<usize> {
    for key in SECRET_KEYS {
        let kb = key.as_bytes();
        if slice.len() > kb.len() && slice[..kb.len()].eq_ignore_ascii_case(kb) {
            let next = slice[kb.len()];
            if !is_word_byte(next) {
                return Some(kb.len());
            }
        }
    }
    None
}

fn is_word_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

fn is_b64url(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'-' || b == b'_'
}

fn is_token_stop(b: u8) -> bool {
    matches!(
        b,
        b' ' | b'\t' | b'\r' | b'\n' | b'"' | b'\'' | b',' | b';' | b')' | b']' | b'}'
    )
}

fn is_value_stop(b: u8) -> bool {
    matches!(
        b,
        b' ' | b'\t' | b'\r' | b'\n' | b',' | b';' | b'&' | b'"' | b'\'' | b')' | b']' | b'}'
    )
}
