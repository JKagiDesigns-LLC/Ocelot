//! Bracket pair colorization helpers for Ocelot.
//!
//! Given a line of text, this module returns color indices for each bracket
//! character based on nesting depth. The GUI maps depths to theme colors.

const OPEN: [char; 5] = ['(', '[', '{', '<', '|'];
const CLOSE: [char; 5] = [')', ']', '}', '>', '|'];

/// Returns a map from byte index to bracket depth for a single line.
/// Depth 0 means the bracket matches the outermost (or unmatched) level.
/// Pipes `|` are treated as matching themselves (useful for Rust closures).
pub fn bracket_depths(line: &str) -> Vec<(usize, usize, char)> {
    let mut stack: Vec<char> = Vec::new();
    let mut out = Vec::new();
    let mut in_string = false;
    let mut in_char = false;
    let mut escape = false;

    for (byte, ch) in line.char_indices() {
        if escape {
            escape = false;
            continue;
        }
        match ch {
            '\\' if in_string || in_char => {
                escape = true;
                continue;
            }
            '"' if !in_char => {
                in_string = !in_string;
                continue;
            }
            '\'' if !in_string => {
                in_char = !in_char;
                continue;
            }
            _ => {}
        }
        if in_string || in_char {
            continue;
        }

        if let Some(idx) = OPEN.iter().position(|c| *c == ch) {
            let matching = CLOSE[idx];
            if ch == matching {
                // Self-closing bracket (`|`): toggle depth.
                if let Some(top) = stack.last() {
                    if *top == ch {
                        stack.pop();
                        out.push((byte, stack.len(), ch));
                        continue;
                    }
                }
                out.push((byte, stack.len(), ch));
                stack.push(ch);
            } else {
                out.push((byte, stack.len(), ch));
                stack.push(matching);
            }
        } else if let Some(idx) = CLOSE.iter().position(|c| *c == ch) {
            let expected_open = OPEN[idx];
            let depth = stack.len().saturating_sub(1);
            if stack.last() == Some(&ch) {
                stack.pop();
            } else if stack.last().copied() == Some(expected_open) {
                // Edge case: only open stack tracks expected close, but for pipe we stored ch.
            }
            out.push((byte, depth, ch));
        }
    }
    out
}

/// Map a bracket depth to one of four theme color names.
pub fn depth_color_name(depth: usize) -> &'static str {
    match depth % 4 {
        0 => "bracket1",
        1 => "bracket2",
        2 => "bracket3",
        _ => "bracket4",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nested_parens_depths() {
        let line = "((()))";
        let depths = bracket_depths(line);
        assert_eq!(depths.len(), 6);
        assert_eq!(depths[0].1, 0);
        assert_eq!(depths[1].1, 1);
        assert_eq!(depths[2].1, 2);
        assert_eq!(depths[3].1, 2);
        assert_eq!(depths[4].1, 1);
        assert_eq!(depths[5].1, 0);
    }

    #[test]
    fn strings_are_ignored() {
        let line = r#"("hello")"#;
        let depths = bracket_depths(line);
        assert_eq!(depths.len(), 2);
        assert_eq!(depths[0].1, 0);
        assert_eq!(depths[1].1, 0);
    }
}
