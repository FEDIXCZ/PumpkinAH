//! Categories, search, sorting and pages for the listing window.

use serde::{Deserialize, Serialize};

use crate::store::Listing;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Category {
    #[default]
    All,
    Blocks,
    Tools,
    Combat,
    Armor,
    Food,
    Potions,
    Books,
    Other,
}

impl Category {
    pub const ALL: [Self; 9] = [
        Self::All,
        Self::Blocks,
        Self::Tools,
        Self::Combat,
        Self::Armor,
        Self::Food,
        Self::Potions,
        Self::Books,
        Self::Other,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Blocks => "blocks",
            Self::Tools => "tools",
            Self::Combat => "combat",
            Self::Armor => "armor",
            Self::Food => "food",
            Self::Potions => "potions",
            Self::Books => "books",
            Self::Other => "other",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|c| c.key() == key)
    }

    /// Sorts an item into a category by its id. Good enough for vanilla items; anything it does
    /// not recognise is `Other`.
    pub fn of(item_id: &str) -> Self {
        let id = item_id.rsplit(':').next().unwrap_or(item_id);
        let ends = |s: &[&str]| s.iter().any(|e| id.ends_with(e));
        let is = |s: &[&str]| s.contains(&id);
        if ends(&[
            "_helmet",
            "_chestplate",
            "_leggings",
            "_boots",
            "_horse_armor",
        ]) || is(&["elytra", "turtle_helmet", "wolf_armor", "shield"])
        {
            return Self::Armor;
        }
        if ends(&["_sword", "_spear"])
            || is(&[
                "bow",
                "crossbow",
                "trident",
                "mace",
                "arrow",
                "spectral_arrow",
                "tipped_arrow",
                "wind_charge",
                "fire_charge",
            ])
        {
            return Self::Combat;
        }
        if ends(&["_pickaxe", "_axe", "_shovel", "_hoe"])
            || is(&[
                "shears",
                "fishing_rod",
                "flint_and_steel",
                "brush",
                "carrot_on_a_stick",
                "warped_fungus_on_a_stick",
                "compass",
                "recovery_compass",
                "clock",
                "spyglass",
                "lead",
                "name_tag",
                "bucket",
                "water_bucket",
                "lava_bucket",
                "milk_bucket",
                "powder_snow_bucket",
            ])
        {
            return Self::Tools;
        }
        if is(&[
            "potion",
            "splash_potion",
            "lingering_potion",
            "experience_bottle",
            "ominous_bottle",
        ]) {
            return Self::Potions;
        }
        if is(&[
            "book",
            "enchanted_book",
            "writable_book",
            "written_book",
            "knowledge_book",
        ]) {
            return Self::Books;
        }
        if is(&[
            "apple",
            "golden_apple",
            "enchanted_golden_apple",
            "bread",
            "cookie",
            "cake",
            "pumpkin_pie",
            "melon_slice",
            "glow_berries",
            "sweet_berries",
            "carrot",
            "golden_carrot",
            "potato",
            "baked_potato",
            "poisonous_potato",
            "beetroot",
            "beetroot_soup",
            "mushroom_stew",
            "rabbit_stew",
            "suspicious_stew",
            "beef",
            "cooked_beef",
            "porkchop",
            "cooked_porkchop",
            "chicken",
            "cooked_chicken",
            "mutton",
            "cooked_mutton",
            "rabbit",
            "cooked_rabbit",
            "cod",
            "cooked_cod",
            "salmon",
            "cooked_salmon",
            "tropical_fish",
            "pufferfish",
            "dried_kelp",
            "chorus_fruit",
            "honey_bottle",
            "rotten_flesh",
            "spider_eye",
        ]) {
            return Self::Food;
        }
        if ends(&[
            "_planks",
            "_log",
            "_wood",
            "_stem",
            "_hyphae",
            "_stairs",
            "_slab",
            "_wall",
            "_fence",
            "_fence_gate",
            "_door",
            "_trapdoor",
            "_bricks",
            "_brick",
            "_tiles",
            "_block",
            "_ore",
            "_glass",
            "_glass_pane",
            "_wool",
            "_carpet",
            "_concrete",
            "_concrete_powder",
            "_terracotta",
            "_leaves",
            "_sapling",
            "_button",
            "_pressure_plate",
            "_sign",
            "_hanging_sign",
            "_bed",
            "_candle",
            "_banner",
            "_shulker_box",
            "_copper",
            "_lamp",
        ]) || is(&[
            "stone",
            "cobblestone",
            "deepslate",
            "cobbled_deepslate",
            "dirt",
            "grass_block",
            "sand",
            "red_sand",
            "gravel",
            "clay",
            "andesite",
            "diorite",
            "granite",
            "tuff",
            "calcite",
            "netherrack",
            "end_stone",
            "obsidian",
            "crying_obsidian",
            "glass",
            "glowstone",
            "sandstone",
            "red_sandstone",
            "blackstone",
            "basalt",
            "mud",
            "packed_mud",
            "moss_block",
            "snow_block",
            "ice",
            "packed_ice",
            "blue_ice",
            "terracotta",
            "chest",
            "barrel",
            "furnace",
            "crafting_table",
            "torch",
            "lantern",
            "ladder",
            "scaffolding",
            "bookshelf",
            "hopper",
            "dropper",
            "dispenser",
            "observer",
            "piston",
            "sticky_piston",
            "tnt",
            "pumpkin",
            "carved_pumpkin",
            "jack_o_lantern",
            "melon",
            "hay_block",
            "sponge",
            "prismarine",
            "sea_lantern",
            "magma_block",
            "soul_sand",
            "soul_soil",
            "quartz_block",
            "purpur_block",
            "anvil",
            "enchanting_table",
            "beacon",
            "shulker_box",
        ]) {
            return Self::Blocks;
        }
        Self::Other
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Sort {
    #[default]
    Newest,
    Oldest,
    PriceLow,
    PriceHigh,
    EndingSoon,
}

impl Sort {
    pub const ALL: [Self; 5] = [
        Self::Newest,
        Self::Oldest,
        Self::PriceLow,
        Self::PriceHigh,
        Self::EndingSoon,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Self::Newest => "newest",
            Self::Oldest => "oldest",
            Self::PriceLow => "price_low",
            Self::PriceHigh => "price_high",
            Self::EndingSoon => "ending_soon",
        }
    }

    pub fn next(self) -> Self {
        let i = Self::ALL.iter().position(|s| *s == self).unwrap_or(0);
        Self::ALL[(i + 1) % Self::ALL.len()]
    }
}

/// What the listing window shows.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Filter {
    pub category: Category,
    /// Lower-case text that must appear in the item's name or id.
    pub search: Option<String>,
    /// Only this seller's listings.
    pub seller: Option<String>,
    pub sort: Sort,
}

impl Filter {
    pub fn matches(&self, l: &Listing) -> bool {
        if let Some(s) = &self.seller
            && l.seller != *s
        {
            return false;
        }
        if self.category != Category::All && Category::of(&l.item.id) != self.category {
            return false;
        }
        if let Some(q) = &self.search {
            let q = q.to_lowercase();
            let id = l.item.id.to_lowercase();
            let name = l.item.name.to_lowercase();
            // `diamond sword` also finds `minecraft:diamond_sword`.
            let q_id = q.replace(' ', "_");
            if !name.contains(&q) && !id.contains(&q_id) {
                return false;
            }
        }
        true
    }

    /// The listings this filter shows, sorted. Reserved listings stay visible: a buyer who
    /// loses the race is told it is gone.
    pub fn apply<'a>(&self, listings: impl Iterator<Item = &'a Listing>) -> Vec<&'a Listing> {
        let mut out: Vec<&Listing> = listings.filter(|l| self.matches(l)).collect();
        match self.sort {
            Sort::Newest => out.sort_by(|a, b| b.created.cmp(&a.created).then(b.id.cmp(&a.id))),
            Sort::Oldest => out.sort_by(|a, b| a.created.cmp(&b.created).then(a.id.cmp(&b.id))),
            Sort::PriceLow => out.sort_by(|a, b| unit(a).total_cmp(&unit(b)).then(a.id.cmp(&b.id))),
            Sort::PriceHigh => {
                out.sort_by(|a, b| unit(b).total_cmp(&unit(a)).then(a.id.cmp(&b.id)))
            }
            Sort::EndingSoon => out.sort_by(|a, b| a.expires.cmp(&b.expires).then(a.id.cmp(&b.id))),
        }
        out
    }
}

/// Price per item, so a stack of 64 is compared fairly with a single one.
fn unit(l: &Listing) -> f64 {
    l.price as f64 / f64::from(l.item.count.max(1))
}

/// Number of pages for `total` items, at least one so an empty window still has page 1.
pub fn pages(total: usize, per_page: usize) -> usize {
    if per_page == 0 {
        return 1;
    }
    total.div_ceil(per_page).max(1)
}

/// The items on `page` (0-based), clamping the page into range. Returns the page used.
pub fn page_of<T: Clone>(items: &[T], page: usize, per_page: usize) -> (Vec<T>, usize) {
    let last = pages(items.len(), per_page) - 1;
    let page = page.min(last);
    let start = page * per_page;
    let end = (start + per_page).min(items.len());
    (items.get(start..end).unwrap_or(&[]).to_vec(), page)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        nbt::{Tag, Tree},
        store::StoredItem,
    };

    fn listing(id: u64, item: &str, name: &str, price: i64, count: u8, created: u64) -> Listing {
        Listing {
            id,
            seller: format!("s{}", id % 2),
            seller_name: "S".into(),
            item: StoredItem {
                id: item.into(),
                count,
                name: name.into(),
                nbt: Tree {
                    root: 0,
                    tags: vec![Tag::Int(0)],
                },
            },
            price,
            created,
            expires: created + 100,
            reserved_by: None,
        }
    }

    #[test]
    fn categories() {
        assert_eq!(Category::of("minecraft:diamond_pickaxe"), Category::Tools);
        assert_eq!(Category::of("minecraft:diamond_sword"), Category::Combat);
        assert_eq!(
            Category::of("minecraft:netherite_chestplate"),
            Category::Armor
        );
        assert_eq!(Category::of("minecraft:oak_planks"), Category::Blocks);
        assert_eq!(Category::of("minecraft:cooked_beef"), Category::Food);
        assert_eq!(Category::of("minecraft:enchanted_book"), Category::Books);
        assert_eq!(Category::of("minecraft:splash_potion"), Category::Potions);
        assert_eq!(Category::of("minecraft:diamond"), Category::Other);
        assert_eq!(Category::of("minecraft:diamond_block"), Category::Blocks);
        for c in Category::ALL {
            assert_eq!(Category::from_key(c.key()), Some(c));
        }
    }

    #[test]
    fn sorting_and_filtering() {
        let ls = [
            listing(1, "minecraft:diamond_sword", "Diamond Sword", 500, 1, 10),
            listing(2, "minecraft:dirt", "Dirt", 640, 64, 20),
            listing(3, "minecraft:stone", "Excalibur", 100, 1, 30),
        ];
        let f = Filter::default();
        let ids: Vec<u64> = f.apply(ls.iter()).iter().map(|l| l.id).collect();
        assert_eq!(ids, vec![3, 2, 1]);

        let f = Filter {
            sort: Sort::PriceLow,
            ..Default::default()
        };
        let ids: Vec<u64> = f.apply(ls.iter()).iter().map(|l| l.id).collect();
        assert_eq!(ids, vec![2, 3, 1], "per-item price: dirt is 10 each");

        let f = Filter {
            search: Some("diamond sword".into()),
            ..Default::default()
        };
        assert_eq!(f.apply(ls.iter()).len(), 1);
        let f = Filter {
            search: Some("excal".into()),
            ..Default::default()
        };
        assert_eq!(f.apply(ls.iter())[0].id, 3);
        let f = Filter {
            category: Category::Blocks,
            ..Default::default()
        };
        assert_eq!(f.apply(ls.iter()).len(), 2);
        let f = Filter {
            seller: Some("s1".into()),
            ..Default::default()
        };
        assert_eq!(f.apply(ls.iter()).len(), 2);
    }

    #[test]
    fn sort_cycles() {
        let mut s = Sort::Newest;
        for _ in 0..Sort::ALL.len() {
            s = s.next();
        }
        assert_eq!(s, Sort::Newest);
    }

    #[test]
    fn paging() {
        let items: Vec<u32> = (0..100).collect();
        assert_eq!(pages(0, 45), 1);
        assert_eq!(pages(100, 45), 3);
        let (p, n) = page_of(&items, 2, 45);
        assert_eq!((p.len(), n), (10, 2));
        let (p, n) = page_of(&items, 9, 45);
        assert_eq!((p.len(), n), (10, 2), "clamped to the last page");
        let (p, n) = page_of(&Vec::<u32>::new(), 3, 45);
        assert_eq!((p.len(), n), (0, 0));
    }
}
