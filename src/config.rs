//! `config.json`: economy, fees, limits and timing.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::jsonc::{self, Comments};

pub const CONFIG_FILE: &str = "config.json";

/// The explanation written above each setting in `config.json`.
pub const COMMENTS: Comments = Comments {
    top: &[
        (
            "economy",
            "Which economy pays: \"auto\" (PVault if it answers, else basics), \"pvault\" or \"basics\".",
        ),
        (
            "basics_fraction_digits",
            "Decimal places for basics money (0 to 6). PVault reports its own.",
        ),
        (
            "basics_currency_symbol",
            "Currency symbol for basics money. PVault reports its own.",
        ),
        (
            "price_format",
            "How prices are shown. {symbol} is the currency symbol, {amount} the number.",
        ),
        (
            "listing_duration_hours",
            "Hours a listing stays up before it goes back to the seller's collection box.",
        ),
        (
            "listing_fee",
            "Paid by the seller when listing, in whole currency units. Not refunded. 0 = free.",
        ),
        (
            "sales_tax_percent",
            "Percent of the price kept from the seller on every sale (0 to 100).",
        ),
        ("min_price", "Lowest price a listing may have."),
        ("max_price", "Highest price a listing may have."),
        (
            "default_max_listings",
            "Listings a player may have up at once without a limit permission.",
        ),
        (
            "listing_limits",
            "Higher listing limits by permission node. The highest one a player has wins.\nNodes here are registered and given to nobody by default.",
        ),
        ("blacklist", "Item ids that cannot be listed."),
        (
            "default_language",
            "Language file used when a player's client language has none, e.g. \"en_us\".",
        ),
        (
            "expiry_check_seconds",
            "Seconds between checks for expired listings.",
        ),
        (
            "update_check",
            "Ask GitHub once a day for a newer PumpkinAH version and tell operators.",
        ),
        (
            "broadcast_new_listings",
            "Tell everyone online in chat when something new is listed.",
        ),
        (
            "sale_sound",
            "Sound the seller hears when their listing is bought. \"\" turns it off.",
        ),
        (
            "show_average_price",
            "After listing, show what the item recently sold for on average.",
        ),
        ("history_size", "Trades shown by /ah history (1 to 50)."),
    ],
    nested: &[],
};

/// Which economy plugin pays for sales.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum EconomyChoice {
    /// PVault if it answers, else basics.
    #[default]
    Auto,
    Pvault,
    Basics,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub economy: EconomyChoice,
    /// Decimal places basics money is rounded to. PVault reports its own.
    pub basics_fraction_digits: u32,
    /// Symbol for basics money. PVault reports its own.
    pub basics_currency_symbol: String,
    /// How a price is shown: `{symbol}` and `{amount}`.
    pub price_format: String,
    /// Hours a listing stays up before it goes back to the seller's collection box.
    pub listing_duration_hours: f64,
    /// Paid when listing, in whole currency units. Not refunded.
    pub listing_fee: f64,
    /// Percent of the price kept from the seller on every sale.
    pub sales_tax_percent: f64,
    pub min_price: f64,
    pub max_price: f64,
    /// Listings a player may have up at once without a limit permission.
    pub default_max_listings: u32,
    /// Extra limits by permission node, e.g. `"PumpkinAH:limit.vip": 10`. The highest one a player
    /// has wins. Every node here is registered and given to nobody by default.
    pub listing_limits: BTreeMap<String, u32>,
    /// Item ids that cannot be listed.
    pub blacklist: Vec<String>,
    /// Language when the player's client language has no file.
    pub default_language: String,
    /// Seconds between checks for expired listings.
    pub expiry_check_seconds: u32,
    /// Ask GitHub once a day for a newer PumpkinAH release and tell operators.
    pub update_check: bool,
    /// Tell everyone online in chat when something new is listed.
    pub broadcast_new_listings: bool,
    /// Sound the seller hears when someone buys their listing, e.g.
    /// `minecraft:entity.experience_orb.pickup`. Empty turns it off.
    pub sale_sound: String,
    /// When listing, show what the item recently sold for on average.
    pub show_average_price: bool,
    /// Trades shown by `/ah history`.
    pub history_size: u32,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            economy: EconomyChoice::Auto,
            basics_fraction_digits: 2,
            basics_currency_symbol: "$".into(),
            price_format: "{symbol}{amount}".into(),
            listing_duration_hours: 48.0,
            listing_fee: 0.0,
            sales_tax_percent: 5.0,
            min_price: 1.0,
            max_price: 1_000_000_000.0,
            default_max_listings: 5,
            listing_limits: BTreeMap::from([
                ("PumpkinAH:limit.vip".to_string(), 10),
                ("PumpkinAH:limit.unlimited".to_string(), 1000),
            ]),
            blacklist: vec![
                "minecraft:bedrock".into(),
                "minecraft:barrier".into(),
                "minecraft:command_block".into(),
                "minecraft:chain_command_block".into(),
                "minecraft:repeating_command_block".into(),
                "minecraft:command_block_minecart".into(),
                "minecraft:structure_block".into(),
                "minecraft:jigsaw".into(),
                "minecraft:light".into(),
                "minecraft:debug_stick".into(),
            ],
            default_language: "en_us".into(),
            expiry_check_seconds: 30,
            update_check: true,
            broadcast_new_listings: true,
            sale_sound: "minecraft:entity.experience_orb.pickup".into(),
            show_average_price: true,
            history_size: 10,
        }
    }
}

impl Config {
    /// Parses the file and fixes values that cannot work, returning what was fixed.
    pub fn parse(text: &str) -> Result<(Self, Vec<String>), String> {
        let mut cfg: Self =
            serde_json::from_str(&jsonc::strip_comments(text)).map_err(|e| e.to_string())?;
        let warnings = cfg.sanitize();
        Ok((cfg, warnings))
    }

    pub fn sanitize(&mut self) -> Vec<String> {
        let mut w = Vec::new();
        let d = Self::default();
        if self.basics_fraction_digits > 6 {
            w.push("basics_fraction_digits above 6, using 2".into());
            self.basics_fraction_digits = 2;
        }
        if !(self.listing_duration_hours.is_finite() && self.listing_duration_hours > 0.0) {
            w.push("listing_duration_hours must be above 0, using 48".into());
            self.listing_duration_hours = d.listing_duration_hours;
        }
        if !(self.listing_fee.is_finite() && self.listing_fee >= 0.0) {
            w.push("listing_fee must be 0 or more, using 0".into());
            self.listing_fee = 0.0;
        }
        if !(self.sales_tax_percent.is_finite() && (0.0..=100.0).contains(&self.sales_tax_percent))
        {
            w.push("sales_tax_percent must be 0 to 100, using 5".into());
            self.sales_tax_percent = d.sales_tax_percent;
        }
        if !(self.min_price.is_finite() && self.min_price > 0.0) {
            w.push("min_price must be above 0, using 1".into());
            self.min_price = d.min_price;
        }
        if !(self.max_price.is_finite() && self.max_price >= self.min_price) {
            w.push("max_price must be at least min_price, using 1000000000".into());
            self.max_price = d.max_price.max(self.min_price);
        }
        if self.expiry_check_seconds == 0 {
            w.push("expiry_check_seconds must be above 0, using 30".into());
            self.expiry_check_seconds = d.expiry_check_seconds;
        }
        if self.history_size == 0 || self.history_size as usize > crate::store::HISTORY_KEEP {
            w.push(format!(
                "history_size must be 1 to {}, using 10",
                crate::store::HISTORY_KEEP
            ));
            self.history_size = d.history_size;
        }
        self.sale_sound = self.sale_sound.trim().to_string();
        if !self.price_format.contains("{amount}") {
            w.push("price_format has no {amount}, using {symbol}{amount}".into());
            self.price_format = d.price_format;
        }
        self.blacklist = self
            .blacklist
            .iter()
            .map(|s| normalize_item_id(s))
            .collect();
        self.default_language = self.default_language.to_lowercase().replace('-', "_");
        w
    }

    pub fn duration_secs(&self) -> u64 {
        (self.listing_duration_hours * 3600.0).round() as u64
    }

    pub fn is_blacklisted(&self, item_id: &str) -> bool {
        let id = normalize_item_id(item_id);
        self.blacklist.contains(&id)
    }

    /// The file text: JSON with an explanation above each setting.
    pub fn to_pretty(&self) -> String {
        encode(&serde_json::to_value(self).unwrap_or_default())
    }
}

/// `config.json` text for these values.
pub fn encode(value: &serde_json::Value) -> String {
    jsonc::encode(
        value,
        "PumpkinAH settings. Apply changes with /ah reload.",
        &COMMENTS,
    )
}

/// `diamond` and `minecraft:diamond` mean the same item.
pub fn normalize_item_id(id: &str) -> String {
    let id = id.trim().to_lowercase();
    if id.contains(':') {
        id
    } else {
        format!("minecraft:{id}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_round_trips() {
        let text = Config::default().to_pretty();
        let (cfg, warnings) = Config::parse(&text).unwrap();
        assert_eq!(cfg, Config::default());
        assert!(warnings.is_empty());
    }

    #[test]
    fn missing_fields_take_defaults() {
        let (cfg, _) = Config::parse(r#"{"sales_tax_percent": 10}"#).unwrap();
        assert!((cfg.sales_tax_percent - 10.0).abs() < f64::EPSILON);
        assert_eq!(cfg.default_max_listings, 5);
    }

    #[test]
    fn unknown_fields_are_errors() {
        assert!(Config::parse(r#"{"sales_tax": 10}"#).is_err());
    }

    #[test]
    fn bad_values_are_fixed() {
        let (cfg, w) =
            Config::parse(r#"{"sales_tax_percent": 200, "min_price": -1, "max_price": 0.5}"#)
                .unwrap();
        assert_eq!(w.len(), 3, "{w:?}");
        assert!((cfg.sales_tax_percent - 5.0).abs() < f64::EPSILON);
        assert!((cfg.min_price - 1.0).abs() < f64::EPSILON);
        assert!(cfg.max_price >= cfg.min_price);
    }

    #[test]
    fn blacklist_matches_with_or_without_namespace() {
        let (cfg, _) = Config::parse(r#"{"blacklist": ["Bedrock"]}"#).unwrap();
        assert!(cfg.is_blacklisted("minecraft:bedrock"));
        assert!(cfg.is_blacklisted("bedrock"));
        assert!(!cfg.is_blacklisted("minecraft:stone"));
    }

    #[test]
    fn update_check_defaults_on() {
        let (cfg, _) = Config::parse("{}").unwrap();
        assert!(cfg.update_check);
        let (cfg, _) = Config::parse(r#"{"update_check": false}"#).unwrap();
        assert!(!cfg.update_check);
    }

    #[test]
    fn every_setting_is_explained() {
        let text = Config::default().to_pretty();
        let keys = serde_json::to_value(Config::default()).unwrap();
        for k in keys.as_object().unwrap().keys() {
            assert!(
                COMMENTS.top.iter().any(|(c, _)| c == k),
                "no explanation for {k}"
            );
        }
        assert!(text.contains("  // Percent of the price"));
    }

    #[test]
    fn economy_names() {
        let (cfg, _) = Config::parse(r#"{"economy": "basics"}"#).unwrap();
        assert_eq!(cfg.economy, EconomyChoice::Basics);
    }
}
