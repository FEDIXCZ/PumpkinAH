PumpkinAH adds a server-wide auction house to Pumpkin. Players put the item in their hand up for a fixed price with `/ah sell <price>`, everyone browses and buys in a chest window, and the money goes through **PVault** or the **basics** economy. Every window, button, icon and text can be changed in `gui.json`.

Full documentation: https://github.com/FEDIXCZ/PumpkinAH#readme

## Installation

1. You need **Pumpkin 0.3.0 or newer** (plugin API v0.2).
2. Install an economy plugin: **PVault** (recommended) or **basics**. Without one, players can browse but cannot sell or buy.
3. Put `pumpkinah.wasm` into the server's `plugins` folder and start the server.
4. On first start Pumpkin asks whether PumpkinAH may use `fs.read.data` and `fs.write.data`. Answer **yes**. The plugin only reads and writes its own folder `plugins/data/PumpkinAH/`.
5. The log shows `[PumpkinAH] Loaded 0 listing(s).` and the folder now holds `config.json`, `gui.json` and `lang/`. That's it: players can use `/ah` right away with the default settings.

To change settings, edit the files and run `/ah reload` in game or in the console. No restart needed.

## How to use it

- **Sell:** hold the item and type `/ah sell 100`. To sell only part of a stack, add the amount: `/ah sell 100 16`. The item leaves your inventory and appears in the auction house.
- **Buy:** type `/ah`, click a listing, then click the green confirm button. The price is taken from your balance and the item goes into your inventory (or your collection box if it is full).
- **Browse:** arrows at the bottom change pages, the chest opens categories (blocks, tools, combat, armor, food, potions, books, other), the hopper changes the sort order, `/ah search <text>` filters by item name.
- **Your listings:** `/ah listings` or the book button. Click a listing to take it down; the item goes to your collection box.
- **Collection box:** `/ah collect` or the ender chest button. Expired, taken-down and bought items that did not fit wait here. Click one item, or use "Collect all".
- **Getting paid:** the seller receives the price minus the sales tax (5 % by default). Sellers who are offline are paid anyway and get a summary when they join.

## Commands

- `/ah` (aliases `/auction`, `/auctionhouse`): open the auction house. Permission `PumpkinAH:use`.
- `/ah sell <price> [amount]`: sell the item in your main hand, amount 1-99. Permission `PumpkinAH:sell`.
- `/ah search <text>`: show only items whose name contains the text. Permission `PumpkinAH:use`.
- `/ah listings`: your listings, click to take one down. Permission `PumpkinAH:use`.
- `/ah collect`: your collection box. Permission `PumpkinAH:use`.
- `/ah help`: command list. Permission `PumpkinAH:use`.
- `/ah reload`: reload `config.json`, `gui.json` and languages. Permission `PumpkinAH:admin`.
- `/ah admin remove <id>`: take down any listing and return it to its seller. Permission `PumpkinAH:admin`. The id is shown in the listing's lore.
- `/ah admin expire <player>`: return all listings of a player to their collection box. Permission `PumpkinAH:admin`.

## Permissions

- `PumpkinAH:use`: open, browse, buy, search, listings, collect. **Everyone** by default.
- `PumpkinAH:sell`: list items. **Everyone** by default.
- `PumpkinAH:admin`: reload and admin commands. **Operators (level 3)** by default.
- `PumpkinAH:limit.vip`: up to 10 listings at once. **Nobody** by default.
- `PumpkinAH:limit.unlimited`: up to 1000 listings at once. **Nobody** by default.

Players without a limit permission can have 5 listings up at once (`default_max_listings`). You can add your own limit nodes in `config.json`; every node listed there is registered automatically. The highest limit a player has wins.

## Configuration: `config.json`

Default file with what each key does:

```json
{
  "economy": "auto",
  "basics_fraction_digits": 2,
  "basics_currency_symbol": "$",
  "price_format": "{symbol}{amount}",
  "listing_duration_hours": 48.0,
  "listing_fee": 0.0,
  "sales_tax_percent": 5.0,
  "min_price": 1.0,
  "max_price": 1000000000.0,
  "default_max_listings": 5,
  "listing_limits": {
    "PumpkinAH:limit.unlimited": 1000,
    "PumpkinAH:limit.vip": 10
  },
  "blacklist": ["minecraft:bedrock", "minecraft:barrier", "minecraft:command_block", "..."],
  "default_language": "en_us",
  "expiry_check_seconds": 30
}
```

- `economy`: `auto` uses PVault if it is installed, otherwise basics. Set `pvault` or `basics` to force one.
- `basics_fraction_digits`, `basics_currency_symbol`: decimals and symbol for basics money. PVault reports its own.
- `price_format`: how prices are shown, with `{symbol}` and `{amount}`, e.g. `"{amount} coins"`.
- `listing_duration_hours`: how long a listing stays up before it goes back to the seller's collection box.
- `listing_fee`: paid when listing, not refunded. `0` = free.
- `sales_tax_percent`: kept from the seller on every sale (0-100). The tax is removed from the economy.
- `min_price`, `max_price`: allowed price range.
- `default_max_listings`, `listing_limits`: how many listings a player may have up at once, see Permissions.
- `blacklist`: item ids that can never be listed.
- `default_language`: language for players whose client language has no file.
- `expiry_check_seconds`: how often expired listings are returned.

A file with a JSON syntax error is refused on reload and the previous settings stay. A single wrong value is replaced by its default and a warning is written to the log.

## Customising the GUI: `gui.json`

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

## Languages

`lang/en_us.json` and `lang/cs_cz.json` are created on first start and never overwritten. Each player sees messages in their own client language. To add a language, copy `en_us.json` to e.g. `de_de.json` and translate the values. Missing keys fall back to `default_language` and then English.

## Data and safety

- Listings are saved to `listings.json` after every change. Every listing, sale, take-down, expiry and collection is logged to `ah.log.jsonl` (rotated at 5 MB).
- Items leave the seller's inventory before a listing exists, and a listing is locked while it is being bought, so items cannot be duplicated.
- If the economy refuses to pay a seller, the money is kept as owed and paid when they are next online.

## Troubleshooting

- **"No economy" / cannot sell or buy:** install PVault or basics, or set `economy` to the one you have.
- **Plugin does not load:** you need Pumpkin 0.3.0+, and you must answer yes to the data folder permission prompt.
- **Changes do nothing:** run `/ah reload` and check the console for warnings.

Source code (GPL-3.0) and issues: https://github.com/FEDIXCZ/PumpkinAH
