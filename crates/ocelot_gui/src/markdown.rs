//! A small markdown renderer for the editor's preview mode.
//!
//! Covers the shapes real READMEs use -- headings, lists, fenced code,
//! quotes, rules, and the inline bold / italic / code / link spans -- with
//! enough of a parser to stay honest about what it renders and to fail
//! visibly (as plain text) on anything it does not understand.

/// One structural piece of a markdown document.
#[derive(Debug, Clone, PartialEq)]
pub enum Block {
    Heading { level: u8, text: String },
    Paragraph(String),
    Code { lang: String, lines: Vec<String> },
    List { ordered: bool, items: Vec<String> },
    Quote(Vec<String>),
    Rule,
}

/// Split a document into blocks. Line-oriented on purpose: markdown's block
/// grammar is line-oriented, and this is a preview, not a conformant parser.
pub fn parse(document: &str) -> Vec<Block> {
    let mut blocks: Vec<Block> = Vec::new();
    let mut lines = document.lines();
    let mut paragraph: Vec<String> = Vec::new();
    let mut list: Option<(bool, Vec<String>)> = None;
    let mut quote: Vec<String> = Vec::new();
    let mut code: Option<(String, Vec<String>)> = None;

    macro_rules! flush_paragraph {
        () => {
            if !paragraph.is_empty() {
                blocks.push(Block::Paragraph(paragraph.join(" ")));
                paragraph.clear();
            }
        };
    }
    macro_rules! flush_list {
        () => {
            if let Some((ordered, items)) = list.take() {
                blocks.push(Block::List { ordered, items });
            }
        };
    }
    macro_rules! flush_quote {
        () => {
            if !quote.is_empty() {
                blocks.push(Block::Quote(std::mem::take(&mut quote)));
            }
        };
    }

    for line in lines.by_ref() {
        // Fenced code wins over everything until its fence closes.
        if let Some((lang, code_lines)) = &mut code {
            if line.trim_start().starts_with("```") {
                blocks.push(Block::Code {
                    lang: lang.clone(),
                    lines: std::mem::take(code_lines),
                });
                code = None;
            } else {
                code_lines.push(line.to_string());
            }
            continue;
        }
        if line.trim_start().starts_with("```") {
            flush_paragraph!();
            flush_list!();
            flush_quote!();
            code = Some((line.trim_start()[3..].trim().to_string(), Vec::new()));
            continue;
        }

        let trimmed = line.trim();
        if trimmed.is_empty() {
            flush_paragraph!();
            flush_list!();
            flush_quote!();
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("```") {
            // An inline-closed fence (rare) still opens a block.
            let _ = rest;
        }
        let hashes = trimmed.chars().take_while(|c| *c == '#').count();
        if hashes > 0 && hashes <= 6 && trimmed[hashes..].starts_with(' ') {
            flush_paragraph!();
            flush_list!();
            flush_quote!();
            blocks.push(Block::Heading {
                level: hashes as u8,
                text: trimmed[hashes..].trim().to_string(),
            });
            continue;
        }
        let rule_chars: Vec<char> = trimmed.chars().collect();
        if rule_chars.len() >= 3
            && rule_chars
                .iter()
                .all(|c| *c == '-' || *c == '*' || *c == '_')
        {
            flush_paragraph!();
            flush_list!();
            flush_quote!();
            blocks.push(Block::Rule);
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("> ") {
            flush_paragraph!();
            flush_list!();
            quote.push(rest.to_string());
            continue;
        }
        if let Some(item) = unordered_item(trimmed) {
            flush_paragraph!();
            flush_quote!();
            match &mut list {
                Some((false, items)) => items.push(item),
                _ => {
                    flush_list!();
                    list = Some((false, vec![item]));
                }
            }
            continue;
        }
        if let Some(item) = ordered_item(trimmed) {
            flush_paragraph!();
            flush_quote!();
            match &mut list {
                Some((true, items)) => items.push(item),
                _ => {
                    flush_list!();
                    list = Some((true, vec![item]));
                }
            }
            continue;
        }
        flush_list!();
        flush_quote!();
        paragraph.push(trimmed.to_string());
    }
    if let Some((lang, code_lines)) = code {
        // An unclosed fence still shows what was written.
        blocks.push(Block::Code {
            lang,
            lines: code_lines,
        });
    }
    flush_paragraph!();
    flush_list!();
    flush_quote!();
    blocks
}

fn unordered_item(trimmed: &str) -> Option<String> {
    // The two bullet shapes are alternatives, not a chain: "- one" must not
    // then demand a "*" prefix on what is left.
    let rest = trimmed
        .strip_prefix("- ")
        .or_else(|| trimmed.strip_prefix("* "))?
        .trim();
    if rest.is_empty() {
        None
    } else {
        Some(rest.to_string())
    }
}

fn ordered_item(trimmed: &str) -> Option<String> {
    let (digits, rest) = trimmed.split_once(' ')?;
    if digits.ends_with('.') && !digits.is_empty() {
        let rest = rest.trim();
        if rest.is_empty() {
            None
        } else {
            Some(rest.to_string())
        }
    } else {
        None
    }
}

/// Inline formatting spans: bold, italic, code and links, in the order they
/// appear. Anything unmatched stays plain text, which is the honest fallback.
pub fn inline_spans(text: &str) -> Vec<(String, SpanKind)> {
    let mut spans: Vec<(String, SpanKind)> = Vec::new();
    let bytes = text.as_bytes();
    let mut cursor = 0;
    let mut plain_start = 0;
    while cursor < bytes.len() {
        if text[cursor..].starts_with("**") {
            if let Some(end) = text[cursor + 2..].find("**") {
                push_plain(&mut spans, text, plain_start, cursor);
                spans.push((
                    text[cursor + 2..cursor + 2 + end].to_string(),
                    SpanKind::Bold,
                ));
                cursor += 2 + end + 2;
                plain_start = cursor;
                continue;
            }
        }
        if text[cursor..].starts_with('*') {
            if let Some(end) = text[cursor + 1..].find('*') {
                push_plain(&mut spans, text, plain_start, cursor);
                spans.push((
                    text[cursor + 1..cursor + 1 + end].to_string(),
                    SpanKind::Italic,
                ));
                cursor += 1 + end + 1;
                plain_start = cursor;
                continue;
            }
        }
        if text[cursor..].starts_with('`') {
            if let Some(end) = text[cursor + 1..].find('`') {
                push_plain(&mut spans, text, plain_start, cursor);
                spans.push((
                    text[cursor + 1..cursor + 1 + end].to_string(),
                    SpanKind::Code,
                ));
                cursor += 1 + end + 1;
                plain_start = cursor;
                continue;
            }
        }
        if text[cursor..].starts_with('[') {
            if let Some(close) = text[cursor..].find(']') {
                let label = text[cursor + 1..cursor + close].to_string();
                let after = &text[cursor + close + 1..];
                if let Some(rest) = after.strip_prefix('(') {
                    if let Some(paren) = rest.find(')') {
                        push_plain(&mut spans, text, plain_start, cursor);
                        spans.push((format!("{} ({})", label, &rest[..paren]), SpanKind::Link));
                        cursor += close + 1 + 1 + paren + 1;
                        plain_start = cursor;
                        continue;
                    }
                }
            }
        }
        cursor += 1;
    }
    push_plain(&mut spans, text, plain_start, text.len());
    spans
}

fn push_plain(spans: &mut Vec<(String, SpanKind)>, text: &str, start: usize, end: usize) {
    if start < end {
        spans.push((text[start..end].to_string(), SpanKind::Plain));
    }
}

/// How a span is drawn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SpanKind {
    Plain,
    Bold,
    Italic,
    Code,
    Link,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headings_lists_code_and_rules_parse() {
        let blocks = parse(
            "# Title\n\nSome *intro* text.\n\n- one\n- two\n\n```rust\nfn main() {}\n```\n\n---\n",
        );
        assert!(matches!(&blocks[0], Block::Heading { level: 1, .. }));
        assert!(matches!(&blocks[1], Block::Paragraph(_)));
        assert!(matches!(
            &blocks[2],
            Block::List { ordered: false, items } if items.len() == 2
        ));
        assert!(matches!(
            &blocks[3],
            Block::Code { lang, lines } if lang == "rust" && lines.len() == 1
        ));
        assert!(matches!(blocks[4], Block::Rule));
    }

    #[test]
    fn ordered_lists_and_quotes_are_their_own_blocks() {
        let blocks = parse("1. first\n2. second\n\n> quoted words\n");
        assert!(matches!(
            &blocks[0],
            Block::List { ordered: true, items } if items.len() == 2
        ));
        assert!(matches!(&blocks[1], Block::Quote(lines) if lines.len() == 1));
    }

    #[test]
    fn inline_spans_find_the_four_shapes_and_keep_plain_text() {
        let spans = inline_spans("a **bold** *it* `code` [t](u) plain");
        let kinds: Vec<SpanKind> = spans.iter().map(|(_, k)| *k).collect();
        assert!(kinds.contains(&SpanKind::Bold));
        assert!(kinds.contains(&SpanKind::Italic));
        assert!(kinds.contains(&SpanKind::Code));
        assert!(kinds.contains(&SpanKind::Link));
        assert!(kinds.contains(&SpanKind::Plain));
    }

    #[test]
    fn an_unclosed_fence_still_renders_what_was_written() {
        let blocks = parse("before\n\n```\nunclosed\n");
        assert!(matches!(
            blocks.last(),
            Some(Block::Code { lines, .. }) if lines == &vec!["unclosed".to_string()]
        ));
    }
}
