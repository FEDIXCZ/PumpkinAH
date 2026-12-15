# Customising the GUI: `gui.json`

There are five windows: `main`, `confirm`, `my_listings`, `collection` and `categories`. Each window has:

- `title`: text with `&` colour codes and placeholders, e.g. `"&8Auction House &7({page}/{pages})"`.
- `rows`: 1 to 6.
- `content_slots`: slots where listings go, e.g. `"0-44"` or `"10-16,19-25"`.
- `filler`: an icon for every other empty slot, or `null` for none.
- `buttons`: a list of buttons.

Example button (the balance button in the main window):

```json
{
  "slot": 49,
  "action": "refresh",
  "item": "minecraft:gold_ingot",
  "name": "{t:gui.balance}",
  "lore": ["&6{balance}", "", "&8{t:gui.click_to_refresh}"],
  "glint": false
}
```

- Icon keys: `item`, `amount`, `name`, `lore`, `glint` (enchantment shine), `model` (item model from a resource pack).
- Actions: `none`, `prev_page`, `next_page`, `sort`, `categories`, `my_listings`, `collection`, `back`, `close`, `confirm`, `cancel`, `refresh`, `collect_all`.
- Lines added under each item: `listing_lore`, `own_listing_lore`, `confirm_lore`, `my_listing_lore`, `collection_lore`.
- `category_icons`: one icon per category (`all`, `blocks`, `tools`, `combat`, `armor`, `food`, `potions`, `books`, `other`).
- Window placeholders: `{page}`, `{pages}`, `{balance}`, `{category}`, `{sort}`, `{search}`, `{my_count}`, `{my_limit}`, `{collection_count}`.
- Listing placeholders: `{price}`, `{seller}`, `{expires}`, `{amount}`, `{item}`, `{id}`, and `{reason}` in the collection box.
- `{t:key}` inserts the text `key` from the player's language file, so one `gui.json` works for every language.

To start over, delete `gui.json` and run `/ah reload`; the default is written again.
