//! The Markdown of documentation comments as HTML (research.md R4 of
//! `specs/020-diagnostics-and-tools`): paragraphs, emphasis with `*` or `_`,
//! strong text with two, code in backticks, fenced and indented code,
//! lists, links and headings. Everything else is text, escaped.

/// `<`, `>`, `&` and `"` as entities.
pub fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '&' => out.push_str("&amp;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(c),
        }
    }
    out
}

/// A block of the text.
enum Block {
    Para(Vec<String>),
    Code(Vec<String>),
    List(bool, Vec<String>),
    Heading(usize, String),
}

/// The HTML of a Markdown text.
pub fn to_html(text: &str) -> String {
    let mut blocks: Vec<Block> = Vec::new();
    let mut lines = text.lines().peekable();
    while let Some(line) = lines.next() {
        if line.trim().is_empty() {
            continue;
        }
        if line.trim_start().starts_with("```") {
            let mut code = Vec::new();
            for l in lines.by_ref() {
                if l.trim_start().starts_with("```") {
                    break;
                }
                code.push(l.to_string());
            }
            blocks.push(Block::Code(code));
            continue;
        }
        if let Some(code) = line.strip_prefix("    ") {
            let mut code_lines = vec![code.to_string()];
            while let Some(next) = lines.peek() {
                if let Some(c) = next.strip_prefix("    ") {
                    code_lines.push(c.to_string());
                } else if next.trim().is_empty() {
                    code_lines.push(String::new());
                } else {
                    break;
                }
                lines.next();
            }
            while code_lines.last().is_some_and(String::is_empty) {
                code_lines.pop();
            }
            blocks.push(Block::Code(code_lines));
            continue;
        }
        let hashes = line.chars().take_while(|c| *c == '#').count();
        if (1..=6).contains(&hashes) && line[hashes..].starts_with(' ') {
            blocks.push(Block::Heading(
                hashes,
                line[hashes + 1..].trim().to_string(),
            ));
            continue;
        }
        if let Some((ordered, item)) = list_item(line) {
            let mut items = vec![item.to_string()];
            while let Some(next) = lines.peek() {
                match list_item(next) {
                    Some((o, i)) if o == ordered => items.push(i.to_string()),
                    // A line indented under an item continues it.
                    _ if next.starts_with("  ") && !next.trim().is_empty() => {
                        let last = items.last_mut().unwrap();
                        last.push(' ');
                        last.push_str(next.trim());
                    }
                    _ => break,
                }
                lines.next();
            }
            blocks.push(Block::List(ordered, items));
            continue;
        }
        let mut para = vec![line.trim().to_string()];
        while let Some(next) = lines.peek() {
            if next.trim().is_empty()
                || next.starts_with("    ")
                || next.trim_start().starts_with("```")
                || next.starts_with('#')
                || list_item(next).is_some()
            {
                break;
            }
            para.push(next.trim().to_string());
            lines.next();
        }
        blocks.push(Block::Para(para));
    }
    let mut out = String::new();
    for b in blocks {
        match b {
            Block::Para(lines) => {
                out.push_str("<p>");
                out.push_str(&inline(&lines.join(" ")));
                out.push_str("</p>\n");
            }
            Block::Code(lines) => {
                out.push_str("<pre><code>");
                out.push_str(&escape(&lines.join("\n")));
                out.push_str("</code></pre>\n");
            }
            Block::List(ordered, items) => {
                let tag = if ordered { "ol" } else { "ul" };
                out.push_str(&format!("<{tag}>\n"));
                for i in items {
                    out.push_str(&format!("<li>{}</li>\n", inline(&i)));
                }
                out.push_str(&format!("</{tag}>\n"));
            }
            Block::Heading(n, text) => {
                out.push_str(&format!("<h{n}>{}</h{n}>\n", inline(&text)));
            }
        }
    }
    out
}

/// `- item`, `* item` or `1. item`: whether it is numbered, and its text.
fn list_item(line: &str) -> Option<(bool, &str)> {
    if let Some(rest) = line.strip_prefix("- ").or_else(|| line.strip_prefix("* ")) {
        return Some((false, rest));
    }
    let digits = line.chars().take_while(char::is_ascii_digit).count();
    if digits > 0 {
        if let Some(rest) = line[digits..].strip_prefix(". ") {
            return Some((true, rest));
        }
    }
    None
}

/// The HTML of the text of one block: code, links, strong and emphasis.
pub fn inline(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    // Open emphasis, as the marker that opened it.
    let mut open: Vec<String> = Vec::new();
    while i < chars.len() {
        let c = chars[i];
        if c == '`' {
            if let Some(end) = find(&chars, i + 1, '`') {
                let code: String = chars[i + 1..end].iter().collect();
                out.push_str(&format!("<code>{}</code>", escape(&code)));
                i = end + 1;
                continue;
            }
        }
        if c == '[' {
            if let Some(close) = find(&chars, i + 1, ']') {
                if chars.get(close + 1) == Some(&'(') {
                    if let Some(end) = find(&chars, close + 2, ')') {
                        let label: String = chars[i + 1..close].iter().collect();
                        let url: String = chars[close + 2..end].iter().collect();
                        out.push_str(&format!(
                            "<a href=\"{}\">{}</a>",
                            escape(&url),
                            inline(&label)
                        ));
                        i = end + 1;
                        continue;
                    }
                }
            }
        }
        if c == '*' || c == '_' {
            let double = chars.get(i + 1) == Some(&c);
            let marker: String = if double {
                format!("{c}{c}")
            } else {
                c.to_string()
            };
            let len = marker.len();
            // `_` inside a word, as in `read_line`, is a letter.
            let inside_word = c == '_'
                && i > 0
                && chars[i - 1].is_alphanumeric()
                && chars.get(i + len).is_some_and(|n| n.is_alphanumeric());
            if !inside_word {
                let tag = if double { "strong" } else { "em" };
                if open.last() == Some(&marker) {
                    open.pop();
                    out.push_str(&format!("</{tag}>"));
                    i += len;
                    continue;
                }
                let next = chars.get(i + len);
                let closes_later = text_after(&chars, i + len).contains(&marker);
                if next.is_some_and(|n| !n.is_whitespace()) && closes_later {
                    open.push(marker);
                    out.push_str(&format!("<{tag}>"));
                    i += len;
                    continue;
                }
            }
        }
        out.push_str(&escape(&c.to_string()));
        i += 1;
    }
    // A marker never closed is closed at the end.
    while let Some(m) = open.pop() {
        out.push_str(if m.len() == 2 { "</strong>" } else { "</em>" });
    }
    out
}

fn find(chars: &[char], from: usize, c: char) -> Option<usize> {
    (from..chars.len()).find(|&k| chars[k] == c)
}

fn text_after(chars: &[char], from: usize) -> String {
    chars[from.min(chars.len())..].iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks() {
        let html = to_html(
            "A queue.\nOf values.\n\n# Use\n\n- one\n- two\n\n1. first\n\n    code < 1\n\n```\nfenced\n```",
        );
        assert_eq!(
            html,
            "<p>A queue. Of values.</p>\n<h1>Use</h1>\n<ul>\n<li>one</li>\n<li>two</li>\n</ul>\n\
             <ol>\n<li>first</li>\n</ol>\n<pre><code>code &lt; 1</code></pre>\n\
             <pre><code>fenced</code></pre>\n"
        );
    }

    #[test]
    fn inline_marks() {
        assert_eq!(
            inline("`a<b` *em* **strong** _also_ read_line [book](https://x.org/a?b=1&c)"),
            "<code>a&lt;b</code> <em>em</em> <strong>strong</strong> <em>also</em> read_line \
             <a href=\"https://x.org/a?b=1&amp;c\">book</a>"
        );
        assert_eq!(inline("2 * 3 = 6"), "2 * 3 = 6");
        assert_eq!(inline("<script>"), "&lt;script&gt;");
    }
}
