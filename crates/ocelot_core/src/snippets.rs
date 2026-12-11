//! Snippet expansion engine for Ocelot.
//!
//! Supports tabstops with optional placeholders and simple Emmet-style
//! expansion for HTML and CSS selectors.

use crate::{Buffer, Position, Range, TextEdit};
use std::collections::HashMap;

/// A single tabstop inside a snippet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TabStop {
    pub index: usize,
    pub start: Position,
    pub end: Position,
    pub placeholder: String,
}

/// Parsed snippet ready to insert.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Snippet {
    pub body: String,
    pub tab_stops: Vec<TabStop>,
}

impl Snippet {
    /// Parse a VS Code-style snippet body like "for (let ${1:i} = 0; ...)".
    pub fn parse(source: &str) -> Self {
        let mut body = String::new();
        let mut tab_stops = Vec::new();
        let mut chars = source.chars().peekable();
        let mut current_line: usize = 0;
        let mut current_col: usize = 0;
        let mut active_stops: HashMap<usize, Position> = HashMap::new();

        while let Some(ch) = chars.next() {
            if ch == '\n' {
                body.push(ch);
                current_line += 1;
                current_col = 0;
                continue;
            }
            if ch == '$' && chars.peek() == Some(&'{') {
                chars.next();
                let mut idx_str = String::new();
                let mut placeholder = String::new();
                let mut in_placeholder = false;
                loop {
                    match chars.peek() {
                        Some('}') => {
                            chars.next();
                            break;
                        }
                        Some(':') if !in_placeholder => {
                            chars.next();
                            in_placeholder = true;
                        }
                        Some(c) => {
                            let c = *c;
                            chars.next();
                            if in_placeholder {
                                placeholder.push(c);
                            } else {
                                idx_str.push(c);
                            }
                        }
                        None => break,
                    }
                }
                if let Ok(index) = idx_str.parse::<usize>() {
                    let start = Position {
                        line: current_line,
                        column: current_col,
                    };
                    let resolved = if placeholder.is_empty() {
                        &idx_str
                    } else {
                        &placeholder
                    };
                    for ch in resolved.chars() {
                        body.push(ch);
                        current_col += 1;
                    }
                    let end = Position {
                        line: current_line,
                        column: current_col,
                    };
                    tab_stops.push(TabStop {
                        index,
                        start,
                        end,
                        placeholder: placeholder.clone(),
                    });
                    active_stops.insert(index, start);
                } else {
                    body.push_str(&format!(r#"\${{{}}}"#, idx_str));
                    current_col += 2 + idx_str.chars().count();
                }
            } else {
                body.push(ch);
                current_col += 1;
            }
        }

        tab_stops.sort_by_key(|t| t.index);
        Snippet { body, tab_stops }
    }

    /// Insert the snippet at the given cursor position, returning the edit and
    /// the position where the primary cursor should land (first tabstop or end).
    pub fn insert_at(&self, pos: Position) -> (TextEdit, Position) {
        let newline_count = self.body.chars().filter(|c| *c == '\n').count();
        let end_line = pos.line + newline_count;
        let last_line_len = self
            .body
            .split('\n')
            .next_back()
            .map(|l| l.chars().count())
            .unwrap_or(0);
        let end_col = if newline_count > 0 {
            last_line_len
        } else {
            pos.column + last_line_len
        };
        let end = Position {
            line: end_line,
            column: end_col,
        };
        let edit = TextEdit {
            range: Range::empty(pos),
            new_text: self.body.clone(),
        };
        let cursor = self
            .tab_stops
            .first()
            .map(|t| Position {
                line: pos.line + t.start.line,
                column: if t.start.line == 0 {
                    pos.column + t.start.column
                } else {
                    t.start.column
                },
            })
            .unwrap_or(end);
        (edit, cursor)
    }
}

/// Expand a tiny Emmet-like abbreviation into HTML.
/// Supports: tag names, classes `.`, ids `#`, multiplication `*n`, child `>`.
pub fn expand_emmet(abbrev: &str) -> String {
    if abbrev.is_empty() {
        return String::new();
    }
    let mut result = String::new();
    for token in abbrev
        .split(',')
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
    {
        result.push_str(&expand_emmet_node(token));
    }
    result
}

fn expand_emmet_node(token: &str) -> String {
    let mut parts = Vec::new();
    let mut current_tag = String::new();
    let mut classes = Vec::new();
    let mut id = None;
    let mut multiplier = 1;
    let mut chars = token.chars().peekable();

    while let Some(ch) = chars.next() {
        match ch {
            '.' => {
                if !current_tag.is_empty() {
                    parts.push(current_tag.clone());
                    current_tag.clear();
                }
                let mut class = String::new();
                while let Some(c) = chars.peek() {
                    if matches!(c, 'a'..='z' | 'A'..='Z' | '0'..='9' | '-' | '_') {
                        class.push(*c);
                        chars.next();
                    } else {
                        break;
                    }
                }
                if !class.is_empty() {
                    classes.push(class);
                }
            }
            '#' => {
                if !current_tag.is_empty() {
                    parts.push(current_tag.clone());
                    current_tag.clear();
                }
                let mut id_buf = String::new();
                while let Some(c) = chars.peek() {
                    if matches!(c, 'a'..='z' | 'A'..='Z' | '0'..='9' | '-' | '_') {
                        id_buf.push(*c);
                        chars.next();
                    } else {
                        break;
                    }
                }
                id = Some(id_buf);
            }
            '*' => {
                let mut num = String::new();
                while let Some(c) = chars.peek() {
                    if c.is_ascii_digit() {
                        num.push(*c);
                        chars.next();
                    } else {
                        break;
                    }
                }
                multiplier = num.parse::<usize>().unwrap_or(1).max(1);
            }
            '>' => {
                if !current_tag.is_empty() {
                    parts.push(current_tag.clone());
                    current_tag.clear();
                }
                // If no explicit tag, children default to a div.
                if current_tag.is_empty() && parts.is_empty() {
                    current_tag.push_str("div");
                }
            }
            _ => current_tag.push(ch),
        }
    }
    if current_tag.is_empty() {
        current_tag = parts.pop().unwrap_or_else(|| "div".to_string());
    } else {
        // The last current_tag is the outermost element; parts are inner children.
        parts.push(current_tag.clone());
    }
    // Now parts is ordered [innermost, ..., outermost].
    parts.reverse();

    let mut attrs = String::new();
    if let Some(id) = id {
        attrs.push_str(&format!(" id=\"{}\"", id));
    }
    if !classes.is_empty() {
        attrs.push_str(&format!(" class=\"{}\"", classes.join(" ")));
    }

    let body = if !parts.is_empty() {
        // `parts` is now ordered innermost -> outermost; build inner HTML without recursion.
        let innermost = parts.remove(0);
        let mut inner = format!("<{innermost}></{innermost}>");
        for parent in parts {
            inner = format!("<{parent}>{}</{parent}>", inner);
        }
        inner
    } else {
        String::new()
    };

    let mut out = String::new();
    for i in 1..=multiplier {
        let inner = if multiplier > 1 {
            body.replace("$", &i.to_string())
        } else {
            body.clone()
        };
        out.push_str(&format!(
            "<{}{}>{}</{}>\n",
            current_tag, attrs, inner, current_tag
        ));
    }
    out
}

/// Apply a snippet to a buffer at the given position.
pub fn insert_snippet(buffer: &mut Buffer, snippet: &Snippet, pos: Position) -> Position {
    let (edit, cursor) = snippet.insert_at(pos);
    buffer.apply_edit(&edit);
    cursor
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_tabstop_with_placeholder() {
        let s = Snippet::parse("console.log(${1:message});");
        assert_eq!(s.body, "console.log(message);");
        assert_eq!(s.tab_stops.len(), 1);
        assert_eq!(s.tab_stops[0].index, 1);
        assert_eq!(s.tab_stops[0].placeholder, "message");
    }

    #[test]
    fn expands_simple_emmet() {
        let html = expand_emmet("div.container");
        assert_eq!(html, "<div class=\"container\"></div>\n");
    }

    #[test]
    fn expands_emmet_with_id_and_child() {
        let html = expand_emmet("nav#menu>ul>li*3");
        assert!(!html.is_empty());
        assert!(html.contains("menu"));
        assert!(html.contains("<ul>"));
        assert!(html.contains("<li>"));
        assert!(html.contains("</li>"));
    }

    #[test]
    fn inserts_snippet_into_buffer() {
        let mut b = Buffer::new("fn main() {}");
        let snippet = Snippet::parse("for ${1:i} in ${2:items} {}");
        let cursor = insert_snippet(
            &mut b,
            &snippet,
            Position {
                line: 0,
                column: 11,
            },
        );
        assert_eq!(b.text(), "fn main() {for i in items {}}");
        assert_eq!(cursor.line, 0);
        assert_eq!(cursor.column, 15);
    }
}
