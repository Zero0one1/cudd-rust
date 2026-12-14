//! Port of `util/strsav.c`, `util/texpand.c`, `util/prtime.c` and
//! `util/pathsearch.c`.
//!
//! The C reference is built on Linux without `BSD` or `UNIX` defined (see the
//! generated `config.h`), so `util_tilde_expand` does not expand anything and
//! `util_file_search` checks files by opening them. Both behaviours are kept.

use std::fs::OpenOptions;

/// Returns a copy of a string.
///
/// C origin: `util_strsav` (same name).
pub fn util_strsav(s: &str) -> String {
    s.to_string()
}

/// Expands tilde in a file name. As in the C build (no `BSD`), this is a
/// plain copy.
///
/// C origin: `util_tilde_expand` (same name).
pub fn util_tilde_expand(fname: &str) -> String {
    util_strsav(fname)
}

/// Massages a time interval in milliseconds into a string suitable for
/// output (`"%lu.%02lu sec"`). C returns a static buffer; this returns a new
/// `String`.
///
/// C origin: `util_print_time` (same name).
pub fn util_print_time(t: u64) -> String {
    format!("{}.{:02} sec", t / 1000, (t % 1000) / 10)
}

/// Looks for a program in the directories specified by PATH. As in the C
/// build (no `UNIX`), the path is not consulted and only the current
/// directory is searched.
///
/// C origin: `util_path_search` (same name).
pub fn util_path_search(prog: &str) -> Option<String> {
    util_file_search(prog, None, "x")
}

/// Searches for a file given a colon-separated set of paths. `mode` is
/// `"r"`, `"w"` or `"x"`.
///
/// C origin: `util_file_search` (same name).
pub fn util_file_search(file: &str, path: Option<&str>, mode: &str) -> Option<String> {
    let path = match path {
        None | Some("") => ".",
        Some(p) => p,
    };
    for dir in path.split(':') {
        let buffer = if dir == "." {
            util_strsav(file)
        } else {
            format!("{}/{}", dir, file)
        };
        let filename = util_tilde_expand(&buffer);
        if check_file(&filename, mode) {
            return Some(filename);
        }
    }
    None
}

/// Checks user permissions for a file (non-`UNIX` branch: try to `fopen` it
/// with `mode`, with `"x"` treated as `"r"`).
///
/// C origin: static `check_file` (same name). `mode` is interpreted like
/// glibc's `fopen`: `r`, `w` or `a` first (anything else fails with
/// `EINVAL`), then modifiers among which `+` (read and write) and `x`
/// (exclusive creation, with `w`/`a`) matter; `b` and the others are
/// ignored.
fn check_file(filename: &str, mode: &str) -> bool {
    let mode = if mode == "x" { "r" } else { mode };
    let mut chars = mode.chars();
    let mut o = OpenOptions::new();
    let first = chars.next();
    let rest: String = chars.take(6).collect();
    let plus = rest.contains('+');
    let excl = rest.contains('x');
    match first {
        Some('r') => {
            o.read(true).write(plus);
        }
        Some('w') => {
            o.write(true).read(plus).truncate(true);
            if excl {
                o.create_new(true);
            } else {
                o.create(true);
            }
        }
        Some('a') => {
            o.append(true).read(plus);
            if excl {
                o.create_new(true);
            } else {
                o.create(true);
            }
        }
        _ => return false,
    }
    o.open(filename).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn print_time() {
        assert_eq!(util_print_time(0), "0.00 sec");
        assert_eq!(util_print_time(12345), "12.34 sec");
        assert_eq!(util_print_time(999), "0.99 sec");
        assert_eq!(util_tilde_expand("~/x"), "~/x");
    }

    #[test]
    fn file_search() {
        let here = env!("CARGO_MANIFEST_DIR");
        let found = util_file_search("Cargo.toml", Some(&format!("/nonexistent:{}", here)), "r");
        assert_eq!(found, Some(format!("{}/Cargo.toml", here)));
        assert_eq!(util_file_search("no-such-file-xyz", Some(here), "r"), None);
        // fopen modes: an invalid mode fails, "rb" reads.
        assert_eq!(util_file_search("Cargo.toml", Some(here), "q"), None);
        assert_eq!(util_file_search("Cargo.toml", Some(here), "rb"), Some(format!("{}/Cargo.toml", here)));
    }
}
