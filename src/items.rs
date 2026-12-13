//! Item stacks and text between the host and the store.

use pumpkin_plugin_api::{
    ItemStack, TextComponent,
    common::{NbtEntry, NbtTag, NbtTree},
};

use crate::{
    gui_config::Icon,
    ids,
    nbt::{Tag, Tree},
    store::StoredItem,
};

/// `&`-coded text as shown in item names and lore: not italic unless the text says so.
pub fn text(s: &str) -> TextComponent {
    TextComponent::from_legacy_string_with_code(s, '&').italic(false)
}

/// `&`-coded text for chat.
pub fn chat(s: &str) -> TextComponent {
    TextComponent::from_legacy_string_with_code(s, '&')
}

fn from_host(t: NbtTree) -> Tree {
    Tree {
        root: t.root,
        tags: t
            .tags
            .into_iter()
            .map(|tag| match tag {
                NbtTag::Byte(v) => Tag::Byte(v),
                NbtTag::Short(v) => Tag::Short(v),
                NbtTag::Int(v) => Tag::Int(v),
                NbtTag::Long(v) => Tag::Long(v),
                NbtTag::Float(v) => Tag::Float(v),
                NbtTag::Double(v) => Tag::Double(v),
                NbtTag::ByteArray(v) => Tag::ByteArray(v),
                NbtTag::StringTag(v) => Tag::String(v),
                NbtTag::ListTag(v) => Tag::List(v),
                NbtTag::Compound(v) => {
                    Tag::Compound(v.into_iter().map(|e| (e.key, e.value)).collect())
                }
                NbtTag::IntArray(v) => Tag::IntArray(v),
                NbtTag::LongArray(v) => Tag::LongArray(v),
            })
            .collect(),
    }
}

fn to_host(t: &Tree) -> NbtTree {
    NbtTree {
        root: t.root,
        tags: t
            .tags
            .iter()
            .map(|tag| match tag {
                Tag::Byte(v) => NbtTag::Byte(*v),
                Tag::Short(v) => NbtTag::Short(*v),
                Tag::Int(v) => NbtTag::Int(*v),
                Tag::Long(v) => NbtTag::Long(*v),
                Tag::Float(v) => NbtTag::Float(*v),
                Tag::Double(v) => NbtTag::Double(*v),
                Tag::ByteArray(v) => NbtTag::ByteArray(v.clone()),
                Tag::String(v) => NbtTag::StringTag(v.clone()),
                Tag::List(v) => NbtTag::ListTag(v.clone()),
                Tag::Compound(v) => NbtTag::Compound(
                    v.iter()
                        .map(|(k, i)| NbtEntry {
                            key: k.clone(),
                            value: *i,
                        })
                        .collect(),
                ),
                Tag::IntArray(v) => NbtTag::IntArray(v.clone()),
                Tag::LongArray(v) => NbtTag::LongArray(v.clone()),
            })
            .collect(),
    }
}

/// The name a player sees: the custom name if it has one, else the item's own name.
pub async fn display_name(stack: &ItemStack) -> String {
    match stack.get_custom_name().await {
        Some(name) => {
            let plain = ids::strip_codes(&name.get_text());
            if plain.trim().is_empty() {
                ids::pretty_item_name(&stack.get_registry_key().await)
            } else {
                plain
            }
        }
        None => ids::pretty_item_name(&stack.get_registry_key().await),
    }
}

/// Copies an item out of the game. `None` for an empty stack or one the host cannot save.
pub async fn store(stack: &ItemStack) -> Option<StoredItem> {
    let nbt = match stack.to_nbt().await {
        Ok(Some(t)) => from_host(t),
        Ok(None) => return None,
        Err(e) => {
            tracing::warn!("[PumpkinAH] Could not save an item: {e}");
            return None;
        }
    };
    nbt.validate().ok()?;
    Some(StoredItem {
        id: stack.get_registry_key().await,
        count: stack.get_count().await,
        name: display_name(stack).await,
        nbt,
    })
}

/// Rebuilds a stored item exactly as it was listed.
pub fn restore(item: &StoredItem) -> Option<ItemStack> {
    ItemStack::from_nbt(&to_host(&item.nbt))
}

/// A copy of a stored item with extra lore lines under its own, for showing in a window.
pub async fn shown(item: &StoredItem, extra_lore: &[String]) -> ItemStack {
    let stack = restore(item).unwrap_or_else(|| ItemStack::new(&item.id, item.count.max(1)));
    if !extra_lore.is_empty() {
        let mut lore = stack.get_lore().await;
        lore.extend(extra_lore.iter().map(|l| text(l)));
        stack.set_lore(lore).await;
    }
    stack
}

/// Builds a button or filler from `gui.json`, with its texts already rendered.
pub async fn icon(icon: &Icon, name: Option<String>, lore: Vec<String>) -> ItemStack {
    let stack = ItemStack::new(&icon.item, icon.amount.clamp(1, 99));
    if let Some(n) = name {
        stack.set_custom_name(Some(text(&n))).await;
    }
    if !lore.is_empty() {
        stack.set_lore(lore.iter().map(|l| text(l)).collect()).await;
    }
    if icon.glint {
        stack.set_enchantment_glint_override(Some(true)).await;
    }
    if let Some(m) = &icon.model {
        stack.set_item_model(Some(m.clone())).await;
    }
    stack
}
