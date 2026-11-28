//! Notes are HTML on the server; the client shows and edits plain text.

/// Drop everything between `open` and `close` (case-insensitive), both included.
fn drop_between(html: &str, open: &str, close: &str) -> String {
    let lower = html.to_ascii_lowercase();
    let mut out = String::new();
    let mut at = 0;
    while let Some(start) = lower[at..].find(open).map(|i| at + i) {
        out.push_str(&html[at..start]);
        match lower[start..].find(close) {
            Some(end) => at = start + end + close.len(),
            None => return out,
        }
    }
    out.push_str(&html[at..]);
    out
}

/// A task note as plain text, whether the server stored it as HTML or as text.
pub fn body_text(body: &mstodo_api::Body) -> String {
    if body.content_type.eq_ignore_ascii_case("html") {
        plain_text(&body.content)
    } else {
        body.content.replace('\r', "").trim().to_string()
    }
}

/// HTML to plain text: block ends and `<br>` become newlines, tags dropped, common entities decoded.
/// Exchange stores notes as whole documents (`<head>`, `<style>`, comments, CRLF); none of that is text.
// shortcut: handles the markup To Do and Exchange write (div, p, br, span, font, b, i, a, ul/li); use an HTML parser if rich notes show up garbled.
pub fn plain_text(html: &str) -> String {
    let mut html = html.replace('\r', "");
    for (open, close) in [
        ("<!--", "-->"),
        ("<head", "</head>"),
        ("<style", "</style>"),
        ("<script", "</script>"),
    ] {
        html = drop_between(&html, open, close);
    }
    // Source newlines are layout in HTML; only tags make lines.
    let html = html.replace('\n', "");
    let mut out = String::new();
    let mut rest = html.as_str();
    while let Some(start) = rest.find('<') {
        out.push_str(&rest[..start]);
        let Some(end) = rest[start..].find('>') else {
            rest = &rest[start..];
            break;
        };
        let tag = rest[start + 1..start + end].trim().to_ascii_lowercase();
        let name = tag
            .trim_start_matches('/')
            .split([' ', '/'])
            .next()
            .unwrap_or("");
        let closing = tag.starts_with('/');
        if name == "br" || (closing && matches!(name, "div" | "p" | "li")) {
            out.push('\n');
        }
        rest = &rest[start + end + 1..];
    }
    out.push_str(rest);
    let text = out
        .replace("&nbsp;", " ")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&amp;", "&");
    // A `<div><br></div>` empty line yields two newlines; collapse to one per line.
    text.replace("\n\n", "\n").trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::plain_text;

    #[test]
    fn round_trips_what_patch_note_writes() {
        let html = mstodo_api::patch::note("a <b> & c\n\nd", jiff::Timestamp::UNIX_EPOCH)["Body"]
            ["Content"]
            .as_str()
            .unwrap()
            .to_string();
        assert_eq!(plain_text(&html), "a <b> & c\n\nd");
    }

    #[test]
    fn web_notes() {
        assert_eq!(plain_text("<div>one</div><div>two</div>"), "one\ntwo");
        assert_eq!(plain_text("<p>x&nbsp;y</p>"), "x y");
        assert_eq!(plain_text("plain"), "plain");
    }

    #[test]
    fn text_bodies_keep_their_lines() {
        let body = mstodo_api::Body {
            content: "a\r\n\r\nb\r\n".into(),
            content_type: "Text".into(),
        };
        assert_eq!(super::body_text(&body), "a\n\nb");
    }

    #[test]
    fn exchange_documents() {
        let head = "<html><head><meta http-equiv=\"Content-Type\" content=\"text/html; charset=utf-8\">\r\n<meta name=\"Generator\" content=\"Microsoft Exchange Server\">\r\n<!-- converted from text -->\r\n<style><!-- .EmailQuote { margin-left: 1pt; } --></style></head>\r\n";
        let note = format!(
            "{head}<body>\r\n<font size=\"2\"><span style=\"font-size:11pt;\"><div class=\"PlainText\">Rania</div></span></font>\r\n</body>\r\n</html>\r\n"
        );
        assert_eq!(plain_text(&note), "Rania");
        let empty = format!(
            "{head}<body>\r\n<font size=\"2\"><span style=\"font-size:11pt;\"><div class=\"PlainText\"></div></span></font>\r\n</body>\r\n</html>\r\n"
        );
        assert_eq!(plain_text(&empty), "");
        assert_eq!(plain_text(""), "");
    }
}
