//! `gui.json`: every window's title, size, slots, buttons and icons.
//!
//! Texts may use `&` colour codes, placeholders such as `{page}` and `{t:key}`, which is
//! replaced by the text `key` from the player's language file.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{
    browse::Category,
    jsonc::{self, Comments},
};

pub const GUI_FILE: &str = "gui.json";

/// The explanation written above each setting in `gui.json`. Settings inside windows and icons
/// are explained where they first appear.
pub const COMMENTS: Comments = Comments {
    top: &[
        (
            "main",
            "The auction house: all listings, with pages, sorting and categories.",
        ),
        (
            "listing_lore",
            "Lines added under a listed item's own lore in the main window.",
        ),
        (
            "own_listing_lore",
            "Lines added under the player's own listings in the main window.",
        ),
        (
            "confirm",
            "\"Do you want to buy this?\" window. The first content slot shows the item.",
        ),
        (
            "confirm_lore",
            "Lines added under the item in the confirm window.",
        ),
        (
            "my_listings",
            "The player's own listings; clicking one takes it down.",
        ),
        (
            "my_listing_lore",
            "Lines added under each item in the my listings window.",
        ),
        (
            "collection",
            "Collection box: expired, taken down and bought items waiting to be taken.",
        ),
        (
            "collection_lore",
            "Lines added under each item in the collection box.",
        ),
        (
            "categories",
            "Category picker. One icon per category, in the order of content_slots.",
        ),
        (
            "category_icons",
            "Icon of each category: all, blocks, tools, combat, armor, food, potions, books, other.",
        ),
    ],
    nested: &[
        (
            "title",
            "Window title. & colour codes and {placeholders} work.",
        ),
        ("rows", "Height of the window, 1 to 6 rows of 9 slots."),
        (
            "content_slots",
            "Slots for listings or items, e.g. \"0-44\" or \"10-16,19-25\". Slots count from 0.",
        ),
        (
            "filler",
            "Item shown in every other empty slot. null leaves them empty.",
        ),
        ("buttons", "Buttons of this window."),
        ("slot", "Slot of the button, counted from 0."),
        (
            "action",
            "What a click does: none, prev_page, next_page, sort, categories, my_listings,\ncollection, back, close, confirm, cancel, refresh, collect_all.",
        ),
        ("item", "Item id of the icon, e.g. \"minecraft:arrow\"."),
        ("amount", "Stack size shown on the icon."),
        (
            "name",
            "Icon name. & colour codes, {placeholders} and {t:language_key} work.",
        ),
        ("lore", "Lines under the icon name."),
        ("glint", "Enchantment shine on the icon."),
        (
            "model",
            "Item model from a resource pack, e.g. \"myserver:ah_next\". null = the item's own.",
        ),
    ],
};

/// What clicking a button does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    /// Decoration only.
    #[default]
    None,
    PrevPage,
    NextPage,
    /// Cycles the sort order.
    Sort,
    /// Opens the category window.
    Categories,
    MyListings,
    Collection,
    /// Back to the listing window.
    Back,
    Close,
    /// Buy (in the confirm window).
    Confirm,
    /// Do not buy (in the confirm window).
    Cancel,
    Refresh,
    /// Takes everything from the collection box that fits.
    CollectAll,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Icon {
    /// Item id, e.g. `minecraft:arrow`.
    pub item: String,
    pub amount: u8,
    pub name: Option<String>,
    pub lore: Vec<String>,
    /// Enchantment shine.
    pub glint: bool,
    /// Item model from a resource pack, e.g. `myserver:ah_next`.
    pub model: Option<String>,
}

impl Default for Icon {
    fn default() -> Self {
        Self {
            item: "minecraft:stone".into(),
            amount: 1,
            name: None,
            lore: Vec::new(),
            glint: false,
            model: None,
        }
    }
}

fn icon(item: &str, name: &str, lore: &[&str]) -> Icon {
    Icon {
        item: item.into(),
        name: Some(name.into()),
        lore: lore.iter().map(|s| (*s).to_string()).collect(),
        ..Icon::default()
    }
}

// No `deny_unknown_fields` here: serde does not support it together with `flatten`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Button {
    pub slot: u32,
    #[serde(default)]
    pub action: Action,
    #[serde(flatten)]
    pub icon: Icon,
}

fn button(slot: u32, action: Action, icon: Icon) -> Button {
    Button { slot, action, icon }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Window {
    pub title: String,
    /// 1 to 6 rows of 9 slots.
    pub rows: u8,
    /// Where listings, collection items or categories go, e.g. `"0-44"` or `"10-16,19-25"`.
    pub content_slots: String,
    /// Shown in every empty slot that is not content or a button. `null` leaves them empty.
    pub filler: Option<Icon>,
    pub buttons: Vec<Button>,
}

impl Default for Window {
    fn default() -> Self {
        Self {
            title: String::new(),
            rows: 6,
            content_slots: String::new(),
            filler: None,
            buttons: Vec::new(),
        }
    }
}

impl Window {
    pub fn size(&self) -> u32 {
        u32::from(self.rows) * 9
    }

    /// The content slots in order. Call after `GuiConfig::sanitize`.
    pub fn content(&self) -> Vec<u32> {
        parse_slots(&self.content_slots, self.size()).unwrap_or_default()
    }

    pub fn button_at(&self, slot: u32) -> Option<&Button> {
        self.buttons.iter().find(|b| b.slot == slot)
    }

    fn check(&mut self, name: &str, need_content: bool, w: &mut Vec<String>) {
        if !(1..=6).contains(&self.rows) {
            w.push(format!("{name}.rows must be 1 to 6, using 6"));
            self.rows = 6;
        }
        let size = self.size();
        let content = match parse_slots(&self.content_slots, size) {
            Ok(c) => c,
            Err(e) => {
                w.push(format!("{name}.content_slots: {e}; using none"));
                self.content_slots.clear();
                Vec::new()
            }
        };
        if need_content && content.is_empty() {
            w.push(format!(
                "{name} has no content_slots, nothing can be shown in it"
            ));
        }
        self.buttons.retain(|b| {
            if b.slot >= size {
                w.push(format!(
                    "{name}: button in slot {} is outside the window and was left out",
                    b.slot
                ));
                return false;
            }
            true
        });
        for b in &self.buttons {
            if content.contains(&b.slot) {
                w.push(format!(
                    "{name}: slot {} is both content and a button; the button wins",
                    b.slot
                ));
            }
        }
        let mut seen = std::collections::BTreeSet::new();
        for b in &self.buttons {
            if !seen.insert(b.slot) {
                w.push(format!(
                    "{name}: two buttons in slot {}; the first one is used",
                    b.slot
                ));
            }
        }
    }
}

/// Parses `"0-44"`, `"10-16, 19-25"` or `"4"` into slots below `size`, in the order written.
pub fn parse_slots(text: &str, size: u32) -> Result<Vec<u32>, String> {
    let mut out = Vec::new();
    for part in text.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        let (a, b) = match part.split_once('-') {
            Some((a, b)) => (a.trim(), b.trim()),
            None => (part, part),
        };
        let a: u32 = a
            .parse()
            .map_err(|_| format!("'{part}' is not a slot or range"))?;
        let b: u32 = b
            .parse()
            .map_err(|_| format!("'{part}' is not a slot or range"))?;
        if a > b {
            return Err(format!("'{part}' runs backwards"));
        }
        if b >= size {
            return Err(format!("'{part}' goes past the last slot ({})", size - 1));
        }
        for s in a..=b {
            if !out.contains(&s) {
                out.push(s);
            }
        }
    }
    Ok(out)
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct GuiConfig {
    /// All listings, with paging, sorting and categories.
    pub main: Window,
    /// Lines added under a listed item's own lore in `main`.
    pub listing_lore: Vec<String>,
    /// Lines added under the player's own listings in `main`.
    pub own_listing_lore: Vec<String>,
    /// "Do you want to buy this?" The first content slot shows the item.
    pub confirm: Window,
    pub confirm_lore: Vec<String>,
    /// The player's own listings; clicking one takes it down.
    pub my_listings: Window,
    pub my_listing_lore: Vec<String>,
    /// Expired, cancelled and bought items waiting to be taken.
    pub collection: Window,
    pub collection_lore: Vec<String>,
    /// One icon per category, in the order of `content_slots`.
    pub categories: Window,
    pub category_icons: BTreeMap<String, Icon>,
}

impl Default for GuiConfig {
    fn default() -> Self {
        let filler = Some(Icon {
            item: "minecraft:gray_stained_glass_pane".into(),
            name: Some(" ".into()),
            ..Icon::default()
        });
        let nav = |prev: u32, next: u32| {
            vec![
                button(
                    prev,
                    Action::PrevPage,
                    icon(
                        "minecraft:arrow",
                        "{t:gui.prev_page}",
                        &["&7{page}/{pages}"],
                    ),
                ),
                button(
                    next,
                    Action::NextPage,
                    icon(
                        "minecraft:arrow",
                        "{t:gui.next_page}",
                        &["&7{page}/{pages}"],
                    ),
                ),
            ]
        };
        let mut main_buttons = nav(45, 53);
        main_buttons.extend([
            button(
                47,
                Action::Categories,
                icon(
                    "minecraft:chest",
                    "{t:gui.categories}",
                    &["&7{t:gui.current}: &f{category}"],
                ),
            ),
            button(
                48,
                Action::Sort,
                icon(
                    "minecraft:hopper",
                    "{t:gui.sort}",
                    &["&7{t:gui.current}: &f{sort}", "&8{t:gui.click_to_change}"],
                ),
            ),
            button(
                49,
                Action::Refresh,
                icon(
                    "minecraft:gold_ingot",
                    "{t:gui.balance}",
                    &["&6{balance}", "", "&8{t:gui.click_to_refresh}"],
                ),
            ),
            button(
                50,
                Action::MyListings,
                icon(
                    "minecraft:writable_book",
                    "{t:gui.my_listings}",
                    &["&7{t:gui.active}: &f{my_count}/{my_limit}"],
                ),
            ),
            button(
                51,
                Action::Collection,
                icon(
                    "minecraft:ender_chest",
                    "{t:gui.collection}",
                    &["&7{t:gui.items}: &f{collection_count}"],
                ),
            ),
        ]);
        let mut my_buttons = nav(45, 53);
        my_buttons.push(button(
            49,
            Action::Back,
            icon("minecraft:oak_door", "{t:gui.back}", &[]),
        ));
        let mut col_buttons = nav(45, 53);
        col_buttons.push(button(
            49,
            Action::Back,
            icon("minecraft:oak_door", "{t:gui.back}", &[]),
        ));
        col_buttons.push(button(
            51,
            Action::CollectAll,
            icon("minecraft:hopper", "{t:gui.collect_all}", &[]),
        ));

        let category_icons = BTreeMap::from([
            (
                "all".to_string(),
                icon("minecraft:compass", "{t:category.all}", &[]),
            ),
            (
                "blocks".to_string(),
                icon("minecraft:grass_block", "{t:category.blocks}", &[]),
            ),
            (
                "tools".to_string(),
                icon("minecraft:iron_pickaxe", "{t:category.tools}", &[]),
            ),
            (
                "combat".to_string(),
                icon("minecraft:iron_sword", "{t:category.combat}", &[]),
            ),
            (
                "armor".to_string(),
                icon("minecraft:iron_chestplate", "{t:category.armor}", &[]),
            ),
            (
                "food".to_string(),
                icon("minecraft:bread", "{t:category.food}", &[]),
            ),
            (
                "potions".to_string(),
                icon("minecraft:potion", "{t:category.potions}", &[]),
            ),
            (
                "books".to_string(),
                icon("minecraft:enchanted_book", "{t:category.books}", &[]),
            ),
            (
                "other".to_string(),
                icon("minecraft:bundle", "{t:category.other}", &[]),
            ),
        ]);

        Self {
            main: Window {
                title: "{t:gui.title_main} &8({page}/{pages})".into(),
                rows: 6,
                content_slots: "0-44".into(),
                filler: filler.clone(),
                buttons: main_buttons,
            },
            listing_lore: vec![
                "".into(),
                "&7{t:gui.price}: &a{price}".into(),
                "&7{t:gui.seller}: &f{seller}".into(),
                "&7{t:gui.expires}: &e{expires}".into(),
                "".into(),
                "&e{t:gui.click_to_buy}".into(),
            ],
            own_listing_lore: vec![
                "".into(),
                "&7{t:gui.price}: &a{price}".into(),
                "&7{t:gui.expires}: &e{expires}".into(),
                "".into(),
                "&8{t:gui.your_listing}".into(),
            ],
            confirm: Window {
                title: "{t:gui.title_confirm}".into(),
                rows: 3,
                content_slots: "13".into(),
                filler: filler.clone(),
                buttons: vec![
                    button(
                        11,
                        Action::Confirm,
                        icon(
                            "minecraft:lime_stained_glass_pane",
                            "{t:gui.confirm}",
                            &[
                                "&7{t:gui.price}: &a{price}",
                                "&7{t:gui.balance}: &6{balance}",
                            ],
                        ),
                    ),
                    button(
                        15,
                        Action::Cancel,
                        icon("minecraft:red_stained_glass_pane", "{t:gui.cancel}", &[]),
                    ),
                ],
            },
            confirm_lore: vec![
                "".into(),
                "&7{t:gui.price}: &a{price}".into(),
                "&7{t:gui.seller}: &f{seller}".into(),
            ],
            my_listings: Window {
                title: "{t:gui.title_my_listings} &8({page}/{pages})".into(),
                rows: 6,
                content_slots: "0-44".into(),
                filler: filler.clone(),
                buttons: my_buttons,
            },
            my_listing_lore: vec![
                "".into(),
                "&7{t:gui.price}: &a{price}".into(),
                "&7{t:gui.expires}: &e{expires}".into(),
                "".into(),
                "&c{t:gui.click_to_cancel}".into(),
            ],
            collection: Window {
                title: "{t:gui.title_collection} &8({page}/{pages})".into(),
                rows: 6,
                content_slots: "0-44".into(),
                filler: filler.clone(),
                buttons: col_buttons,
            },
            collection_lore: vec![
                "".into(),
                "&7{reason}".into(),
                "&e{t:gui.click_to_take}".into(),
            ],
            categories: Window {
                title: "{t:gui.title_categories}".into(),
                rows: 3,
                content_slots: "9-17".into(),
                filler,
                buttons: vec![button(
                    22,
                    Action::Back,
                    icon("minecraft:oak_door", "{t:gui.back}", &[]),
                )],
            },
            category_icons,
        }
    }
}

impl GuiConfig {
    pub fn parse(text: &str) -> Result<(Self, Vec<String>), String> {
        let mut g: Self =
            serde_json::from_str(&jsonc::strip_comments(text)).map_err(|e| e.to_string())?;
        let w = g.sanitize();
        Ok((g, w))
    }

    pub fn sanitize(&mut self) -> Vec<String> {
        let mut w = Vec::new();
        self.main.check("main", true, &mut w);
        self.confirm.check("confirm", true, &mut w);
        self.my_listings.check("my_listings", true, &mut w);
        self.collection.check("collection", true, &mut w);
        self.categories.check("categories", true, &mut w);
        for c in Category::ALL {
            if !self.category_icons.contains_key(c.key()) {
                w.push(format!(
                    "category_icons has no '{}', using the default",
                    c.key()
                ));
                if let Some(d) = Self::default().category_icons.get(c.key()) {
                    self.category_icons.insert(c.key().to_string(), d.clone());
                }
            }
        }
        for k in self.category_icons.keys() {
            if Category::from_key(k).is_none() {
                w.push(format!("category_icons: unknown category '{k}' is ignored"));
            }
        }
        w
    }

    /// The file text: JSON with explanations.
    pub fn to_pretty(&self) -> String {
        encode(&serde_json::to_value(self).unwrap_or_default())
    }
}

/// `gui.json` text for these values.
pub fn encode(value: &serde_json::Value) -> String {
    jsonc::encode(
        value,
        "PumpkinAH windows. Apply changes with /ah reload.",
        &COMMENTS,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_valid_and_round_trips() {
        let mut g = GuiConfig::default();
        assert!(g.sanitize().is_empty(), "{:?}", g.clone().sanitize());
        let (back, w) = GuiConfig::parse(&g.to_pretty()).unwrap();
        assert!(w.is_empty());
        assert_eq!(back, g);
        assert_eq!(g.main.content().len(), 45);
        assert_eq!(g.categories.content().len(), Category::ALL.len());
    }

    #[test]
    fn slot_parsing() {
        assert_eq!(parse_slots("0-2, 5", 9), Ok(vec![0, 1, 2, 5]));
        assert_eq!(parse_slots("", 9), Ok(vec![]));
        assert_eq!(parse_slots("3-3,3", 9), Ok(vec![3]));
        assert!(parse_slots("5-2", 9).is_err());
        assert!(parse_slots("0-9", 9).is_err());
        assert!(parse_slots("x", 9).is_err());
    }

    #[test]
    fn partial_file_takes_defaults() {
        let (g, w) =
            GuiConfig::parse(r#"{"main": {"title": "AH", "rows": 3, "content_slots": "0-17"}}"#)
                .unwrap();
        assert!(w.is_empty(), "{w:?}");
        assert_eq!(g.main.title, "AH");
        assert!(g.main.buttons.is_empty());
        assert_eq!(g.confirm, GuiConfig::default().confirm);
    }

    #[test]
    fn bad_windows_are_fixed() {
        let (g, w) = GuiConfig::parse(
            r#"{"main": {"rows": 9, "content_slots": "0-60", "buttons": [{"slot": 70, "action": "next_page", "item": "minecraft:arrow"}, {"slot": 1, "item": "minecraft:arrow"}]}}"#,
        )
        .unwrap();
        assert_eq!(g.main.rows, 6);
        assert!(g.main.content().is_empty());
        assert_eq!(g.main.buttons.len(), 1);
        assert!(w.len() >= 3, "{w:?}");
    }

    #[test]
    fn unknown_action_is_an_error() {
        assert!(
            GuiConfig::parse(r#"{"main": {"buttons": [{"slot": 1, "action": "fly"}]}}"#).is_err()
        );
    }
}
