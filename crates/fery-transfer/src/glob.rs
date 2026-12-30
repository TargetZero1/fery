//! Linear-time, recursion-free glob matching for `fery sync --exclude`.
//!
//! Semantics match `rclone`/`rsync` defaults:
//! - Patterns without `/` match any individual path segment (e.g. `*.log`, `node_modules`).
//! - Patterns with `/` match the normalized relative path (`/` separators).
//! - `**` matches across `/` boundaries; `*` and `?` match only within a single segment.

/// Returns `true` if `rel_path` matches any pattern in `patterns`.
pub fn matches_any_exclude(rel_path: &str, patterns: &[String]) -> bool {
    if patterns.is_empty() {
        return false;
    }
    let clean_path = rel_path.replace('\\', "/");
    let clean_path = clean_path.trim_start_matches("./").trim_start_matches('/');
    patterns.iter().any(|p| glob_match_path(p, clean_path))
}

/// Match a single glob pattern against a POSIX-normalized relative path.
pub fn glob_match_path(pattern: &str, rel_path: &str) -> bool {
    let raw = pattern.trim().replace('\\', "/");
    if raw.is_empty() {
        return false;
    }
    let pat = raw.trim_start_matches("./");
    if pat.contains('/') {
        let anchored = pat.trim_start_matches('/');
        wildcard_dp(anchored, rel_path)
    } else {
        rel_path.split('/').any(|segment| wildcard_dp(pat, segment))
    }
}

#[derive(Clone, Copy)]
enum Token {
    Char(char),
    AnyOne,
    Star,
    DoubleStar,
}

fn tokenize(pattern: &str) -> Vec<Token> {
    let chars: Vec<char> = pattern.chars().collect();
    let mut out = Vec::with_capacity(chars.len());
    let mut i = 0;
    while i < chars.len() {
        match chars[i] {
            '*' => {
                if i + 1 < chars.len() && chars[i + 1] == '*' {
                    while i + 1 < chars.len() && chars[i + 1] == '*' {
                        i += 1;
                    }
                    out.push(Token::DoubleStar);
                } else {
                    out.push(Token::Star);
                }
            }
            '?' => out.push(Token::AnyOne),
            c => out.push(Token::Char(c)),
        }
        i += 1;
    }
    out
}

/// O(P * T) dynamic-programming matcher with zero recursion and zero catastrophic backtracking.
fn wildcard_dp(pattern: &str, text: &str) -> bool {
    let pat = tokenize(pattern);
    let txt: Vec<char> = text.chars().collect();
    let m = pat.len();

    let mut prev = vec![false; m + 1];
    let mut curr = vec![false; m + 1];
    prev[0] = true;
    for j in 1..=m {
        if matches!(pat[j - 1], Token::Star | Token::DoubleStar) {
            prev[j] = prev[j - 1];
        }
    }

    for &ch in &txt {
        curr[0] = false;
        for j in 1..=m {
            curr[j] = match pat[j - 1] {
                Token::Char(p) => prev[j - 1] && p == ch,
                Token::AnyOne => prev[j - 1] && ch != '/',
                Token::Star => curr[j - 1] || (prev[j] && ch != '/'),
                Token::DoubleStar => curr[j - 1] || prev[j],
            };
        }
        std::mem::swap(&mut prev, &mut curr);
    }

    prev[m]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_segment_and_anchored_globs() {
        assert!(glob_match_path("*.log", "app.log"));
        assert!(glob_match_path("*.log", "logs/2026/app.log"));
        assert!(!glob_match_path("*.log", "logs/app.log.bak"));
        assert!(glob_match_path("node_modules", "node_modules/pkg/index.js"));
        assert!(glob_match_path("node_modules", "web/node_modules/a.js"));
        assert!(glob_match_path("/dist/*.map", "dist/app.js.map"));
        assert!(!glob_match_path("/dist/*.map", "sub/dist/app.js.map"));
        assert!(!glob_match_path("dist/*.js", "dist/sub/app.js"));
        assert!(glob_match_path("dist/**/*.js", "dist/sub/deep/app.js"));
        assert!(glob_match_path("file?.txt", "file1.txt"));
        assert!(!glob_match_path("file?.txt", "file/txt"));
    }

    #[test]
    fn matches_any_exclude_normalizes_separators() {
        let pats = vec!["*.bak".to_string(), "target/**".to_string()];
        assert!(matches_any_exclude("dir\\notes.bak", &pats));
        assert!(matches_any_exclude("./target/release/app", &pats));
        assert!(!matches_any_exclude("src/main.rs", &pats));
        assert!(!matches_any_exclude("src/main.rs", &[]));
    }

    #[test]
    fn adversarial_wildcard_pattern_completes_linearly() {
        let evil = "*a*b*c*d*e*f*g*h*i*j*k*l*m*n*o*p**z";
        let text = "xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx";
        assert!(!glob_match_path(evil, text));
    }
}
