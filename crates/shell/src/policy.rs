//! The privacy policy, in the language of the program: the same text as in the repository, shown as a page in the browser.
use smooth_core::i18n;

const EN: &str = include_str!("../../../PRIVACY.md");
const RU: &str = include_str!("../../../docs/ru/PRIVACY.md");

fn text(code: &str) -> &'static str {
    if code == "ru" {
        RU
    } else {
        EN
    }
}

/// Writes the page into the data folder and gives its path.
pub fn page() -> std::io::Result<String> {
    let dir = smooth_platform::util::data_dir();
    std::fs::create_dir_all(&dir)?;
    let path = dir.join("privacy.html");
    let text = text(i18n::code());
    std::fs::write(&path, html(text, if std::ptr::eq(text, RU) { "ru" } else { "en" }))?;
    Ok(path.to_string_lossy().into_owned())
}

const LOGO: &str = include_str!("../res/logo.svg");
const STYLE: &str = "h1 svg{width:34px;height:34px;vertical-align:-7px;margin-right:12px}\
body{margin:0 auto;max-width:760px;padding:48px 24px 96px;font:16px/1.55 'Segoe UI Variable','Segoe UI',sans-serif;color:#ececec;background:#17181a}\
h1{font-size:28px;line-height:1.25}h2{font-size:20px;margin-top:40px}a{color:#8ab4f8}code{background:#26282b;padding:2px 6px;border-radius:6px;font-size:14px}\
table{border-collapse:collapse;width:100%;font-size:15px}td,th{text-align:left;vertical-align:top;padding:10px 12px;border-bottom:1px solid #303236}li{margin:4px 0}\
@media(prefers-color-scheme:light){body{color:#1d1d1f;background:#fff}a{color:#0b57d0}code{background:#eef0f2}td,th{border-color:#dcdfe3}}";

/// As much of Markdown as the policy uses: headings, lists, tables, paragraphs.
fn html(md: &str, lang: &str) -> String {
    let mut out = format!("<!doctype html><html lang=\"{lang}\"><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width\"><title>Glide Island</title><style>{STYLE}</style>\n");
    let mut open = "";
    let mut lines = md.lines().peekable();
    while let Some(l) = lines.next() {
        let block = match l {
            _ if l.starts_with("- ") => "ul",
            _ if l.starts_with('|') => "table",
            _ if l.is_empty() || l.starts_with('#') => "",
            _ => "p",
        };
        if block != open {
            if !open.is_empty() {
                out += &format!("</{open}>\n");
            }
            if !block.is_empty() {
                out += &format!("<{block}>");
            }
            open = block;
        }
        match block {
            "ul" => out += &format!("<li>{}</li>", inline(&l[2..])),
            "table" if l.starts_with("|---") => {}
            "table" => {
                let tag = if lines.peek().is_some_and(|n| n.starts_with("|---")) { "th" } else { "td" };
                out += "<tr>";
                for cell in l.trim_matches('|').split('|') {
                    out += &format!("<{tag}>{}</{tag}>", inline(cell.trim()));
                }
                out += "</tr>";
            }
            "p" => out += &format!("{}\n", inline(l)),
            _ if l.starts_with('#') => {
                let n = l.bytes().take_while(|b| *b == b'#').count();
                // The sign of the program stands before its name.
                out += &format!("<h{n}>{}{}</h{n}>\n", if n == 1 { LOGO } else { "" }, inline(l[n..].trim().rsplit_once("> ").map_or(l[n..].trim(), |x| x.1)));
            }
            _ => {}
        }
    }
    if !open.is_empty() {
        out += &format!("</{open}>");
    }
    out
}

/// Bold, code and links within a line. A link to another file of the repository stays plain text.
fn inline(s: &str) -> String {
    let s = s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let mut out = String::new();
    let mut rest = s.as_str();
    let mut bold = false;
    while let Some(i) = rest.find(['*', '`', '[']) {
        out += &rest[..i];
        rest = &rest[i..];
        if let Some(r) = rest.strip_prefix("**") {
            out += if bold { "</b>" } else { "<b>" };
            bold = !bold;
            rest = r;
        } else if let Some((code, r)) = rest.strip_prefix('`').and_then(|r| r.split_once('`')) {
            out += &format!("<code>{code}</code>");
            rest = r;
        } else if let Some((name, url, r)) = rest.strip_prefix('[').and_then(|r| r.split_once("](")).and_then(|(n, r)| r.split_once(')').map(|(u, r)| (n, u, r))) {
            out += &if url.starts_with("https://") { format!("<a href=\"{url}\">{name}</a>") } else { name.to_string() };
            rest = r;
        } else if let Some((word, r)) = rest.strip_prefix('*').and_then(|r| r.split_once('*')) {
            out += &format!("<i>{word}</i>");
            rest = r;
        } else {
            out += &rest[..1];
            rest = &rest[1..];
        }
    }
    out + rest
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lines() {
        assert_eq!(inline("**[A](https://a.b)** and `x<y` *z*"), "<b><a href=\"https://a.b\">A</a></b> and <code>x&lt;y</code> <i>z</i>");
        assert_eq!(inline("[GNU](LICENSE) 2 * 2"), "GNU 2 * 2");
    }
    #[test]
    fn both_policies_make_whole_pages() {
        for (md, lang) in [(EN, "en"), (RU, "ru")] {
            let h = html(md, lang);
            for t in ["ul", "table", "p", "h2", "b", "code", "tr", "td"] {
                assert_eq!(h.matches(&format!("<{t}>")).count(), h.matches(&format!("</{t}>")).count(), "{lang} {t}");
            }
            assert!(h.contains("Kraucifer") && h.contains("fursonek") && !h.contains("**") && !h.contains("]("));
        }
        // What one of them tells, the other does too.
        assert_eq!(EN.lines().filter(|l| l.starts_with('|')).count(), RU.lines().filter(|l| l.starts_with('|')).count());
        assert_eq!(EN.lines().filter(|l| l.starts_with('#')).count(), RU.lines().filter(|l| l.starts_with('#')).count());
        assert!(text("ru") == RU && text("de") == EN);
    }
}
