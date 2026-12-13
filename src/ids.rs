//! Player ids and item names as text.

/// The usual hyphenated form of a UUID given as its two halves.
pub fn uuid_string(high: u64, low: u64) -> String {
    let v = (u128::from(high) << 64) | u128::from(low);
    let h = format!("{v:032x}");
    format!(
        "{}-{}-{}-{}-{}",
        &h[0..8],
        &h[8..12],
        &h[12..16],
        &h[16..20],
        &h[20..32]
    )
}

/// Reads a UUID with or without hyphens into its two halves.
pub fn parse_uuid(text: &str) -> Option<(u64, u64)> {
    let hex: String = text.chars().filter(|c| *c != '-').collect();
    if hex.len() != 32 {
        return None;
    }
    let v = u128::from_str_radix(&hex, 16).ok()?;
    Some(((v >> 64) as u64, v as u64))
}

/// `minecraft:diamond_sword` becomes `Diamond Sword`.
pub fn pretty_item_name(id: &str) -> String {
    let path = id.rsplit(':').next().unwrap_or(id);
    path.split('_')
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut c = w.chars();
            c.next()
                .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
                .unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Removes `&` and `§` colour codes, for names that go into search and the log.
pub fn strip_codes(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if (c == '&' || c == '§') && chars.peek().is_some_and(|n| n.is_ascii_alphanumeric()) {
            chars.next();
            continue;
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uuid_round_trip() {
        let s = "069a79f4-44e9-4726-a5be-fca90e38aaf5";
        let (h, l) = parse_uuid(s).unwrap();
        assert_eq!(uuid_string(h, l), s);
        assert_eq!(parse_uuid("069a79f444e94726a5befca90e38aaf5"), Some((h, l)));
        assert_eq!(parse_uuid("nope"), None);
        assert_eq!(uuid_string(0, 1), "00000000-0000-0000-0000-000000000001");
    }

    #[test]
    fn names() {
        assert_eq!(pretty_item_name("minecraft:diamond_sword"), "Diamond Sword");
        assert_eq!(pretty_item_name("tnt"), "Tnt");
        assert_eq!(strip_codes("&6Gold §lBold & more"), "Gold Bold & more");
    }
}
