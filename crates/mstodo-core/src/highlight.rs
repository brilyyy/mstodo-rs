//! Display-only syntax highlighting of task titles: a leading `word:` badge and inline tokens.
//! The title itself is never changed; the UI only colors what this finds.

use std::ops::Range;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// `#tag` or `@name`.
    Accent,
    /// 5+ digits standing alone.
    Ticket,
    /// IPv4 address or file path.
    Mono,
    /// `http(s)://...`, clickable.
    Url,
    /// `` `code` `` (the backticks stay inside the range).
    Code,
    /// `urgent`, `!!`, `blocked`.
    Danger,
    /// `wip`.
    Warning,
}

/// A theme color slot for a badge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hue {
    Blue,
    Magenta,
    Red,
    Green,
    Yellow,
    Cyan,
    Muted,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Parsed<'a> {
    /// The word before the leading colon, as typed.
    pub prefix: Option<&'a str>,
    /// The title without the prefix; `spans` index into it.
    pub rest: &'a str,
    /// Sorted, non-overlapping byte ranges of `rest`.
    pub spans: Vec<(Range<usize>, Kind)>,
}

const BASE: [Hue; 6] = [
    Hue::Blue,
    Hue::Magenta,
    Hue::Red,
    Hue::Green,
    Hue::Yellow,
    Hue::Cyan,
];

/// Fixed colors for the usual prefixes; any other name is hashed over the six base colors.
pub fn hue(prefix: &str) -> Hue {
    let name = prefix.to_ascii_lowercase();
    match name.as_str() {
        "ui" => Hue::Blue,
        "ux" => Hue::Magenta,
        "fix" | "bug" => Hue::Red,
        "feat" | "test" => Hue::Green,
        "chore" => Hue::Muted,
        "cek" | "check" => Hue::Yellow,
        "docs" | "refactor" => Hue::Cyan,
        _ => {
            // FNV-1a: stable across runs, unlike std's randomized hasher.
            let h = name.bytes().fold(0xcbf29ce484222325u64, |h, b| {
                (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
            });
            BASE[(h % BASE.len() as u64) as usize]
        }
    }
}

/// `word:` at the very start: 1-12 letters/digits/`-`, a letter first, then whitespace, so
/// `12:30`, `http://x` and `key:value` are not prefixes. Nothing after it means no prefix.
fn split_prefix(title: &str) -> (Option<&str>, &str) {
    let Some((word, rest)) = title.split_once(':') else {
        return (None, title);
    };
    let valid = (1..=12).contains(&word.len())
        && word.starts_with(|c: char| c.is_ascii_alphabetic())
        && word.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
        && rest.starts_with(char::is_whitespace)
        && !rest.trim().is_empty();
    if valid {
        (Some(word), rest.trim_start())
    } else {
        (None, title)
    }
}

/// Just the badge word of a title, for filtering rows by it.
pub fn prefix(title: &str) -> Option<&str> {
    split_prefix(title).0
}

fn is_ip(word: &str) -> bool {
    let parts: Vec<_> = word.split('.').collect();
    parts.len() == 4
        && parts.iter().all(|p| {
            (1..=3).contains(&p.len())
                && p.bytes().all(|b| b.is_ascii_digit())
                && p.parse::<u8>().is_ok()
        })
}

fn is_path(word: &str) -> bool {
    if word.len() < 2 || !word.contains('/') {
        return false;
    }
    let marked = ["/", "~/", "./"].iter().any(|p| word.starts_with(p));
    let name = word.rsplit('/').next().unwrap_or("");
    let ext = name.rsplit_once('.').is_some_and(|(stem, ext)| {
        !stem.is_empty()
            && (1..=5).contains(&ext.len())
            && ext.bytes().all(|b| b.is_ascii_alphanumeric())
    });
    marked || ext
}

fn is_name(word: &str) -> bool {
    word.len() > 1
        && matches!(word.as_bytes()[0], b'#' | b'@')
        && word[1..]
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '.'))
}

fn classify(word: &str) -> Option<Kind> {
    let lower = word.to_ascii_lowercase();
    if word.starts_with("http://") && word.len() > 7
        || word.starts_with("https://") && word.len() > 8
    {
        Some(Kind::Url)
    } else if is_name(word) {
        Some(Kind::Accent)
    } else if word.len() >= 5 && word.bytes().all(|b| b.is_ascii_digit()) {
        Some(Kind::Ticket)
    } else if is_ip(word) || is_path(word) {
        Some(Kind::Mono)
    } else if matches!(lower.as_str(), "urgent" | "blocked") {
        Some(Kind::Danger)
    } else if lower == "wip" {
        Some(Kind::Warning)
    } else {
        None
    }
}

pub fn parse(title: &str) -> Parsed<'_> {
    let (prefix, rest) = split_prefix(title);
    let mut spans = Vec::new();
    let mut i = 0;
    while i < rest.len() {
        let tail = &rest[i..];
        let c = tail.chars().next().unwrap_or(' ');
        if c.is_whitespace() {
            i += c.len_utf8();
        } else if c == '`' {
            // An unterminated backtick is plain text.
            match tail[1..].find('`') {
                Some(end) => {
                    spans.push((i..i + end + 2, Kind::Code));
                    i += end + 2;
                }
                None => i += 1,
            }
        } else {
            let len = tail
                .find(|c: char| c.is_whitespace() || c == '`')
                .unwrap_or(tail.len());
            let word = &tail[..len];
            let kind = if word == "!!" {
                Some(Kind::Danger)
            } else {
                None
            };
            // Brackets and sentence punctuation around a word are not part of it.
            let lead = word.len() - word.trim_start_matches(['(', '[', '{', '"', '\'']).len();
            let core = word[lead..]
                .trim_end_matches(['.', ',', ';', ':', '!', '?', ')', ']', '}', '"', '\'']);
            let kind = kind.or_else(|| classify(core));
            if let Some(kind) = kind {
                let (start, end) = if word == "!!" {
                    (0, len)
                } else {
                    (lead, lead + core.len())
                };
                spans.push((i + start..i + end, kind));
            }
            i += len;
        }
    }
    Parsed {
        prefix,
        rest,
        spans,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(title: &str) -> Vec<(&str, Kind)> {
        let p = parse(title);
        p.spans
            .iter()
            .map(|(r, k)| (&p.rest[r.clone()], *k))
            .collect()
    }

    #[test]
    fn prefix_is_split_off() {
        let p = parse("ux: keyboard shortcuts");
        assert_eq!((p.prefix, p.rest), (Some("ux"), "keyboard shortcuts"));
        let p = parse("chore: rename mstodo-tauri -> mstodo-broker dan remove unused things");
        assert_eq!(p.prefix, Some("chore"));
        assert!(p.spans.is_empty(), "{:?}", p.spans);
        assert_eq!(parse("UI: fix kalo di klik centang").prefix, Some("UI"));
    }

    #[test]
    fn prefix_alone() {
        assert_eq!(prefix("Fix: a"), Some("Fix"));
        assert_eq!(prefix("fix a"), None);
    }

    #[test]
    fn no_prefix_without_a_real_prefix() {
        for t in [
            "cek server ip 192.0.2.10 ABC ini masih aktif ga",
            "fix:",
            "fix:   ",
            ":",
            "12:30 meeting",
            "http://x.id/a",
            "key:value",
            "a very long prefix word: x",
            "two words: x",
        ] {
            assert_eq!(parse(t).prefix, None, "{t}");
            assert_eq!(parse(t).rest, t);
        }
    }

    #[test]
    fn ip_and_ticket_in_real_titles() {
        assert_eq!(
            found("cek server ip 192.0.2.10 ABC ini masih aktif ga"),
            [("192.0.2.10", Kind::Mono)]
        );
        assert_eq!(
            found("123456 tiket incident billing special char"),
            [("123456", Kind::Ticket)]
        );
        assert!(found("fix fn recap n8n biar exclude weekends").is_empty());
        assert!(found("1234 only four digits").is_empty());
        assert!(found("999.1.1.1 and 1.2.3 and 1.2.3.4.5").is_empty());
    }

    #[test]
    fn tags_mentions_urls_and_paths() {
        assert_eq!(
            found("ping @budi about #q4, see https://x.id/a?b=1. and ~/Dev/app and ./run.sh"),
            [
                ("@budi", Kind::Accent),
                ("#q4", Kind::Accent),
                ("https://x.id/a?b=1", Kind::Url),
                ("~/Dev/app", Kind::Mono),
                ("./run.sh", Kind::Mono),
            ]
        );
        assert_eq!(found("edit /etc/hosts"), [("/etc/hosts", Kind::Mono)]);
        assert_eq!(found("docs/readme.md"), [("docs/readme.md", Kind::Mono)]);
        // a/b words and bare file names are plain text.
        assert!(found("dan/atau pilih a/b").is_empty());
        assert!(found("buka main.rs, # dan @ sendiri, http:// kosong").is_empty());
    }

    #[test]
    fn keywords_are_whole_words() {
        assert_eq!(
            found("deploy URGENT is blocked !! wip, unblocked urgently"),
            [
                ("URGENT", Kind::Danger),
                ("blocked", Kind::Danger),
                ("!!", Kind::Danger),
                ("wip", Kind::Warning),
            ]
        );
    }

    #[test]
    fn code_spans_and_unterminated_backticks() {
        assert_eq!(
            found("run `cargo test` now"),
            [("`cargo test`", Kind::Code)]
        );
        // Tokens inside code are not highlighted again.
        assert_eq!(found("`urgent #x`"), [("`urgent #x`", Kind::Code)]);
        assert_eq!(found("oops `urgent"), [("urgent", Kind::Danger)]);
        assert_eq!(found("``"), [("``", Kind::Code)]);
    }

    #[test]
    fn unicode_stays_on_char_boundaries() {
        let p = parse("ux: café ünïcode #tägs — (@zoë) 日本語 `é`");
        assert_eq!(p.prefix, Some("ux"));
        for (r, _) in &p.spans {
            assert!(p.rest.is_char_boundary(r.start) && p.rest.is_char_boundary(r.end));
        }
        assert_eq!(
            found("café #tägs (@zoë) `é`"),
            [
                ("#tägs", Kind::Accent),
                ("@zoë", Kind::Accent),
                ("`é`", Kind::Code)
            ]
        );
    }

    #[test]
    fn badge_colors() {
        assert_eq!(hue("UI"), Hue::Blue);
        assert_eq!(hue("fix"), Hue::Red);
        assert_eq!(hue("chore"), Hue::Muted);
        assert_eq!(hue("Refactor"), Hue::Cyan);
        // Stable and case-insensitive for the rest, and never the muted slot.
        assert_eq!(hue("n8n"), hue("N8N"));
        assert_ne!(hue("ops"), Hue::Muted);
    }
}
