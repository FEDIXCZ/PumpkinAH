//! Amounts of money in minor units (cents when the currency has two fraction digits).

/// Parses a price typed by a player, such as `150`, `12.5` or `1,000.25`.
///
/// `digits` is how many fraction digits the currency has. More digits than that are refused
/// rather than rounded, so a player never pays a different price than the one typed.
pub fn parse(text: &str, digits: u32) -> Result<i64, String> {
    let clean: String = text
        .trim()
        .chars()
        .filter(|c| *c != '_' && *c != ',')
        .collect();
    if clean.is_empty() {
        return Err("empty".into());
    }
    let (whole, frac) = match clean.split_once('.') {
        Some((w, f)) => (w, f),
        None => (clean.as_str(), ""),
    };
    if whole.is_empty() && frac.is_empty() {
        return Err("not a number".into());
    }
    if !whole.chars().all(|c| c.is_ascii_digit()) || !frac.chars().all(|c| c.is_ascii_digit()) {
        return Err("not a number".into());
    }
    if frac.len() > digits as usize {
        return Err(format!("at most {digits} decimal places"));
    }
    let scale = 10_i64.checked_pow(digits).ok_or("too many digits")?;
    let whole: i64 = if whole.is_empty() {
        0
    } else {
        whole.parse().map_err(|_| "too large".to_string())?
    };
    let mut frac_value: i64 = if frac.is_empty() {
        0
    } else {
        frac.parse().map_err(|_| "too large".to_string())?
    };
    for _ in frac.len()..digits as usize {
        frac_value *= 10;
    }
    whole
        .checked_mul(scale)
        .and_then(|w| w.checked_add(frac_value))
        .ok_or_else(|| "too large".into())
}

/// Formats minor units with the currency's fraction digits and a thousands separator.
pub fn format(amount: i64, digits: u32) -> String {
    let negative = amount < 0;
    let abs = amount.unsigned_abs();
    let scale = 10_u64.pow(digits);
    let whole = abs / scale;
    let frac = abs % scale;
    let mut grouped = String::new();
    let w = whole.to_string();
    for (i, c) in w.chars().enumerate() {
        if i > 0 && (w.len() - i).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(c);
    }
    let sign = if negative { "-" } else { "" };
    if digits == 0 || frac == 0 {
        format!("{sign}{grouped}")
    } else {
        format!("{sign}{grouped}.{frac:0width$}", width = digits as usize)
    }
}

/// Converts whole currency units from the config (such as `min_price: 1.5`) into minor units.
pub fn from_major(value: f64, digits: u32) -> i64 {
    let scaled = value * 10_f64.powi(digits as i32);
    if !scaled.is_finite() {
        return 0;
    }
    scaled.round().clamp(i64::MIN as f64, i64::MAX as f64) as i64
}

/// Converts minor units into whole units for an economy that works with decimals (basics).
pub fn to_major(amount: i64, digits: u32) -> f64 {
    amount as f64 / 10_f64.powi(digits as i32)
}

/// The tax on a sale, rounded down so the seller never gets less than the advertised share.
pub fn tax(price: i64, percent: f64) -> i64 {
    if price <= 0 || percent <= 0.0 || !percent.is_finite() {
        return 0;
    }
    let percent = percent.min(100.0);
    ((price as f64) * percent / 100.0).floor() as i64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_whole_and_fraction() {
        assert_eq!(parse("150", 2), Ok(15_000));
        assert_eq!(parse("12.5", 2), Ok(1_250));
        assert_eq!(parse("1,000.25", 2), Ok(100_025));
        assert_eq!(parse(".5", 2), Ok(50));
        assert_eq!(parse("7", 0), Ok(7));
    }

    #[test]
    fn refuses_bad_input() {
        assert!(parse("", 2).is_err());
        assert!(parse("-5", 2).is_err());
        assert!(parse("1.234", 2).is_err());
        assert!(parse("1.5", 0).is_err());
        assert!(parse("abc", 2).is_err());
        assert!(parse(".", 2).is_err());
        assert!(parse("99999999999999999999", 2).is_err());
    }

    #[test]
    fn formats() {
        assert_eq!(format(15_000, 2), "150");
        assert_eq!(format(1_250, 2), "12.50");
        assert_eq!(format(123_456_789, 2), "1,234,567.89");
        assert_eq!(format(1000, 0), "1,000");
        assert_eq!(format(-50, 2), "-0.50");
    }

    #[test]
    fn major_minor() {
        assert_eq!(from_major(1.5, 2), 150);
        assert_eq!(from_major(f64::NAN, 2), 0);
        assert!((to_major(150, 2) - 1.5).abs() < f64::EPSILON);
    }

    #[test]
    fn tax_rounds_down() {
        assert_eq!(tax(1_000, 5.0), 50);
        assert_eq!(tax(99, 5.0), 4);
        assert_eq!(tax(1_000, 0.0), 0);
        assert_eq!(tax(1_000, 150.0), 1_000);
    }
}
