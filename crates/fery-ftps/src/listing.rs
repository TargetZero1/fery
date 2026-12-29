//! Parsers converting RFC 3659 `MLSD` and legacy POSIX/DOS `LIST` lines into [`Entry`].

use fery_core::{Entry, EntryKind};
use std::str::FromStr;
use std::time::{SystemTime, UNIX_EPOCH};
use suppaftp::list::{File as FtpFile, ListParser};

/// Parse raw `MLSD` or `LIST` output lines into normalized [`Entry`] values.
///
/// Entries named `.` or `..` (and `cdir`/`pdir` lines from `MLSD`) are omitted.
pub fn parse_listing_lines(parent: &str, lines: &[String], prefer_mlsd: bool) -> Vec<Entry> {
    let prefix = parent.trim_end_matches('/');
    let mut entries = Vec::with_capacity(lines.len());

    for raw in lines {
        let line = raw.trim_end_matches(['\r', '\n']);
        if line.trim().is_empty() {
            continue;
        }
        if prefer_mlsd {
            let lower = line.to_ascii_lowercase();
            if lower.contains("type=cdir") || lower.contains("type=pdir") {
                continue;
            }
        }

        let parsed = if prefer_mlsd {
            ListParser::parse_mlsd(line).or_else(|_| FtpFile::from_str(line))
        } else {
            FtpFile::from_str(line).or_else(|_| ListParser::parse_mlsd(line))
        };

        let Ok(file) = parsed else {
            continue;
        };

        let name = file.name().trim();
        if name.is_empty() || name == "." || name == ".." {
            continue;
        }

        let kind = if file.is_directory() {
            EntryKind::Dir
        } else if file.is_file() {
            EntryKind::File
        } else {
            EntryKind::Other
        };

        let full_path = if prefix.is_empty() {
            name.to_string()
        } else {
            format!("{prefix}/{name}")
        };

        let modified_epoch_secs = system_time_to_epoch(file.modified());

        entries.push(Entry {
            path: full_path,
            name: name.to_string(),
            kind,
            size: file.size() as u64,
            modified_epoch_secs,
            etag: None,
        });
    }

    entries
}

fn system_time_to_epoch(time: SystemTime) -> Option<i64> {
    match time.duration_since(UNIX_EPOCH) {
        Ok(d) => i64::try_from(d.as_secs()).ok(),
        Err(_) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_mlsd_lines_and_skips_dot_entries() {
        let lines = vec![
            "type=cdir;modify=20261229120000; .".to_string(),
            "type=dir;modify=20261229120000; backups".to_string(),
            "type=file;size=2048;modify=20261229120000; report.pdf".to_string(),
        ];
        let entries = parse_listing_lines("/pub", &lines, true);
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].path, "/pub/backups");
        assert!(entries[0].is_dir());
        assert_eq!(entries[1].path, "/pub/report.pdf");
        assert!(entries[1].is_file());
        assert_eq!(entries[1].size, 2048);
        assert!(entries[1].modified_epoch_secs.is_some());
    }

    #[test]
    fn parses_posix_list_lines() {
        let lines = vec![
            "drwxr-xr-x 2 user group 4096 Dec 29 10:00 assets".to_string(),
            "-rw-r--r-- 1 user group 512 Dec 29 10:05 readme.txt".to_string(),
            "-rw-r--r-- 1 user group 10 Dec 29 10:05 ..".to_string(),
        ];
        let entries = parse_listing_lines("", &lines, false);
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].name, "assets");
        assert!(entries[0].is_dir());
        assert_eq!(entries[1].name, "readme.txt");
        assert_eq!(entries[1].size, 512);
    }
}
