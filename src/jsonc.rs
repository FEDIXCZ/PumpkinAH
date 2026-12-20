//! Settings files are JSON with `//` comments: each setting has a short explanation above it.
//! Pure text handling, host-testable.

use serde_json::Value;

/// Removes `//` line and `/* */` block comments outside of strings, so the rest parses as JSON.
pub fn strip_comments(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    let mut in_str = false;
    while let Some(c) = chars.next() {
        if in_str {
            out.push(c);
            match c {
                '\\' => out.extend(chars.next()),
                '"' => in_str = false,
                _ => {}
            }
            continue;
        }
        match (c, chars.peek()) {
            ('"', _) => {
                in_str = true;
                out.push(c);
            }
            ('/', Some('/')) => while chars.next_if(|&n| n != '\n').is_some() {},
            ('/', Some('*')) => {
                chars.next();
                let mut prev = ' ';
                for n in chars.by_ref() {
                    if prev == '*' && n == '/' {
                        break;
                    }
                    prev = n;
                }
                out.push(' ');
            }
            _ => out.push(c),
        }
    }
    out
}

/// Whether the file already has explanations. Files without any are rewritten with them.
pub fn has_comments(text: &str) -> bool {
    strip_comments(text).len() != text.len()
}

/// Explanations for a settings file.
pub struct Comments {
    /// Settings at the top level, by key.
    pub top: &'static [(&'static str, &'static str)],
    /// Settings inside sections, by key; each is explained the first time it appears.
    pub nested: &'static [(&'static str, &'static str)],
}

/// Pretty JSON with `// explanation` above each setting, under a header line.
pub fn encode(value: &Value, header: &str, comments: &Comments) -> String {
    let mut out = format!("// {header}\n");
    let mut seen = Vec::new();
    write(value, 0, comments, &mut seen, &mut out);
    out.push('\n');
    out
}

fn indent(out: &mut String, depth: usize) {
    out.push_str(&"  ".repeat(depth));
}

fn write(
    value: &Value,
    depth: usize,
    c: &Comments,
    seen: &mut Vec<&'static str>,
    out: &mut String,
) {
    match value {
        Value::Object(map) if !map.is_empty() => {
            out.push_str("{\n");
            let last = map.len() - 1;
            for (i, (k, v)) in map.iter().enumerate() {
                let note = if depth == 0 {
                    lookup(c.top, k)
                } else {
                    lookup(c.nested, k).filter(|n| {
                        let fresh = !seen.contains(n);
                        if fresh {
                            seen.push(n);
                        }
                        fresh
                    })
                };
                if let Some(note) = note {
                    for line in note.lines() {
                        indent(out, depth + 1);
                        out.push_str("// ");
                        out.push_str(line);
                        out.push('\n');
                    }
                }
                indent(out, depth + 1);
                out.push_str(&Value::String(k.clone()).to_string());
                out.push_str(": ");
                write(v, depth + 1, c, seen, out);
                if i != last {
                    out.push(',');
                }
                out.push('\n');
            }
            indent(out, depth);
            out.push('}');
        }
        Value::Array(items) if !items.is_empty() => {
            // Short lists of plain values stay on one line.
            let simple = items.iter().all(|v| !v.is_object() && !v.is_array());
            let one_line = items
                .iter()
                .map(Value::to_string)
                .collect::<Vec<_>>()
                .join(", ");
            if simple && one_line.len() + depth * 2 < 90 {
                out.push('[');
                out.push_str(&one_line);
                out.push(']');
                return;
            }
            out.push_str("[\n");
            let last = items.len() - 1;
            for (i, v) in items.iter().enumerate() {
                indent(out, depth + 1);
                write(v, depth + 1, c, seen, out);
                if i != last {
                    out.push(',');
                }
                out.push('\n');
            }
            indent(out, depth);
            out.push(']');
        }
        other => out.push_str(&other.to_string()),
    }
}

fn lookup(table: &'static [(&'static str, &'static str)], key: &str) -> Option<&'static str> {
    table.iter().find(|(k, _)| *k == key).map(|(_, v)| *v)
}

#[cfg(test)]
mod tests {
    use super::*;

    const C: Comments = Comments {
        top: &[("a", "First."), ("s", "Section.")],
        nested: &[("x", "An x.")],
    };

    #[test]
    fn comments_are_written_and_ignored_again() {
        let v: Value = serde_json::from_str(
            r#"{"a": "x//y\"/*", "s": [{"x": 1}, {"x": 2}], "e": {}, "l": [1, 2]}"#,
        )
        .unwrap();
        let text = encode(&v, "Header", &C);
        assert!(text.starts_with("// Header\n{\n  // First.\n  \"a\""));
        assert_eq!(text.matches("// An x.").count(), 1, "{text}");
        assert!(text.contains("\"l\": [1, 2]"));
        assert!(has_comments(&text));
        let back: Value = serde_json::from_str(&strip_comments(&text)).unwrap();
        assert_eq!(back, v);
    }

    #[test]
    fn plain_json_has_no_comments() {
        assert!(!has_comments(r#"{"a": "http://x /* y */"}"#));
        assert_eq!(
            strip_comments("// top\n{ /* b */ \"a\": 1, // t\n \"b\": 2 }")
                .split_whitespace()
                .collect::<String>(),
            "{\"a\":1,\"b\":2}"
        );
    }
}
