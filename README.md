# PumpkinAH

An auction house for the [Pumpkin](https://github.com/Pumpkin-MC/Pumpkin) Minecraft server,
written in Rust as a WebAssembly plugin. Players list the item in their hand for a fixed price,
everyone else browses and buys in a chest window, and the money goes through
[PVault](https://github.com/vyPal/PVault) or the economy of the
[basics](https://github.com/artmasster/pumpkin-plugins) plugin. Every window, button, icon and
text can be changed in `gui.json`.

**Documentation:** [wiki](https://github.com/FEDIXCZ/PumpkinAH/wiki) · **Download:** [latest release](https://github.com/FEDIXCZ/PumpkinAH/releases/latest)

Licensed GPL-3.0-or-later, see `LICENSE`.

Status: early access. The logic is covered by unit tests, and listing, buying with PVault, sales
tax, taking down, expiry and the collection box were tested on a live Pumpkin 0.3.0 server.

## Installation

1. Put `pumpkinah.wasm` from the [latest release](https://github.com/FEDIXCZ/PumpkinAH/releases/latest)
   into the server's `plugins` folder, next to PVault or basics.
2. Start the server. When Pumpkin asks whether PumpkinAH may use `fs.read.data` and
   `fs.write.data`, answer yes. The plugin only uses its own folder `plugins/data/PumpkinAH/`.
3. The log shows `[PumpkinAH] Loaded 0 listing(s).` and the folder holds `config.json`,
   `gui.json` and `lang/` with defaults. Players can use `/ah` right away.
4. Change settings in those files, then run `/ah reload` (no restart needed).

## Requirements

- Pumpkin 0.3.0 or newer (`0.3.0+26.4-26.70`), which loads plugin API v0.2.
- An economy plugin: **PVault** (recommended) or **basics**. Without one, players can browse but
  not sell or buy.

The plugin asks for `fs.read.data` and `fs.write.data` to keep its settings and listings in its
own data folder, and for `http.outbound` to check GitHub for new versions (see
[Update check](#update-check)). Pumpkin may ask you to approve these when the plugin first loads.

## Commands

| Command | Permission | Default | Does |
| --- | --- | --- | --- |
| `/ah` (also `/auction`, `/auctionhouse`) | `PumpkinAH:use` | everyone | Opens the auction house. |
| `/ah sell <price> [amount]` | `PumpkinAH:sell` | everyone | Lists the item in your main hand. With `amount`, only that many from the stack. |
| `/ah search <text>` | `PumpkinAH:use` | everyone | Opens the auction house showing only matching items. |
| `/ah listings` | `PumpkinAH:use` | everyone | Your listings; click one to take it down. |
| `/ah collect` | `PumpkinAH:use` | everyone | Your collection box: expired, taken down and bought items that did not fit. |
| `/ah player <name>` | `PumpkinAH:use` | everyone | Opens the auction house showing only one player's listings. |
| `/ah history` | `PumpkinAH:use` | everyone | Your last trades (sold and bought) in chat. |
| `/ah help` | `PumpkinAH:use` | everyone | Command list. |
| `/ah admin remove <id>` | `PumpkinAH:admin` | operators (level 3) | Takes any listing down and returns it to its seller. |
| `/ah admin expire <player>` | `PumpkinAH:admin` | operators (level 3) | Returns all listings of a player to their collection box. |
| `/ah reload` | `PumpkinAH:admin` | operators (level 3) | Reloads `config.json`, `gui.json` and the language files. |
| `/ah update` | `PumpkinAH:admin` | operators (level 3) | Checks GitHub for a newer version now. |

Listing limits come from `default_max_listings` and the permission nodes in `listing_limits`
(for example `PumpkinAH:limit.vip`), which nobody has by default.

## How buying works

1. A player clicks a listing and confirms in the second window.
2. The listing is reserved, so nobody else can buy, cancel or expire it in the meantime.
3. The price is taken from the buyer. If that fails, the reservation ends and nothing changes.
4. The listing is removed and the item goes into the buyer's collection box in one save, then
   into the inventory if it fits.
5. The seller gets the price minus `sales_tax_percent`. The tax is removed from the economy. If the
   economy refuses the payment, it is kept as money owed and paid when the seller is next online.

Online sellers hear `sale_sound` when something sells. Every sale also goes into both players'
`/ah history` and into the item's recent prices, kept in `listings.json`.

Sellers who are offline get a summary when they join, together with any money owed and a note
about items waiting in their collection box.

Every listing, sale, take-down, expiry and collection is appended to `ah.log.jsonl` (rotated at
5 MB). Listings are saved to `listings.json` after every change.

## Configuration

All files are in the plugin's data folder (`plugins/data/PumpkinAH/`). They are written with
their defaults on first start. `config.json` and `gui.json` are JSON with `//` comments: every
setting has a short explanation above it (a file without any gets them added on the next start). When a newer PumpkinAH version adds settings, they are written
into your existing `config.json` and `gui.json` with their defaults on the next start or
`/ah reload` (logged as "Added new settings"); values you set are never changed. After editing,
run `/ah reload`. A file with a syntax error is
refused and the previous settings stay; problems with single values are fixed and logged.

### `config.json`

| Key | Default | Meaning |
| --- | --- | --- |
| `economy` | `"auto"` | `auto` (PVault, else basics), `pvault` or `basics`. |
| `basics_fraction_digits` | `2` | Decimal places for basics money. PVault reports its own. |
| `basics_currency_symbol` | `"$"` | Symbol for basics money. PVault reports its own. |
| `price_format` | `"{symbol}{amount}"` | How prices are shown. |
| `listing_duration_hours` | `48` | How long a listing stays up. |
| `listing_fee` | `0` | Paid when listing. Not refunded. |
| `sales_tax_percent` | `5` | Kept from the seller on every sale. |
| `min_price`, `max_price` | `1`, `1000000000` | Allowed price range. |
| `default_max_listings` | `5` | Listings a player may have up at once. |
| `listing_limits` | `vip: 10`, `unlimited: 1000` | Higher limits by permission node. |
| `blacklist` | bedrock, barrier, command blocks, ... | Items that cannot be listed. |
| `default_language` | `"en_us"` | Used when a player's client language has no file. |
| `expiry_check_seconds` | `30` | How often expired listings are returned. |
| `update_check` | `true` | Check GitHub once a day for a new PumpkinAH version. |
| `broadcast_new_listings` | `true` | Tell everyone online in chat when something new is listed. |
| `sale_sound` | `"minecraft:entity.experience_orb.pickup"` | Sound a seller hears when their listing is bought (players nearby hear it too). `""` turns it off. |
| `show_average_price` | `true` | After listing, show what the item recently sold for on average (last 20 sales, per item). |
| `history_size` | `10` | Trades shown by `/ah history` (1 to 50; the last 50 are kept). |

### `gui.json`

Five windows: `main`, `confirm`, `my_listings`, `collection` and `categories`. Each has:

- `title`: text with `&` colour codes and placeholders.
- `rows`: 1 to 6.
- `content_slots`: where listings, items or categories go, e.g. `"0-44"` or `"10-16,19-25"`.
- `filler`: an icon for every other empty slot, or `null`.
- `buttons`: each with `slot`, `action` and an icon.

An icon has `item` (e.g. `"minecraft:arrow"`), `amount`, `name`, `lore` (list of lines),
`glint` (enchantment shine) and `model` (an item model from a resource pack).

Button actions: `none`, `prev_page`, `next_page`, `sort`, `categories`, `my_listings`,
`collection`, `back`, `close`, `confirm`, `cancel`, `refresh`, `collect_all`.

`listing_lore`, `own_listing_lore`, `confirm_lore`, `my_listing_lore` and `collection_lore` are
the lines added under an item's own lore. `category_icons` holds one icon per category (`all`,
`blocks`, `tools`, `combat`, `armor`, `food`, `potions`, `books`, `other`).

Placeholders: `{page}`, `{pages}`, `{balance}`, `{category}`, `{sort}`, `{search}`,
`{my_count}`, `{my_limit}`, `{collection_count}` in windows, and `{price}`, `{seller}`,
`{expires}`, `{amount}`, `{item}`, `{id}` for listings, `{reason}` in the collection box.
`{t:key}` is replaced by the text `key` from the player's language file, so one `gui.json` serves
every language.

### Languages

`lang/en_us.json` and `lang/cs_cz.json` are written on first start. Texts you changed are never
overwritten; texts a newer version adds are appended to them. Each
player sees messages in their client language. Add a language by copying `en_us.json` to, for
example, `de_de.json` and translating the values. A file may contain only some keys; the rest fall
back to `default_language` and then English.

## Update check

About 10 seconds after the server starts and then once a day, PumpkinAH asks GitHub
(`api.github.com/repos/FEDIXCZ/PumpkinAH/releases/latest`) whether a newer release is out. Drafts
and pre-releases are ignored. When there is one, it is written to the server log and shown in chat
to online players with `PumpkinAH:update` (operators level 3 by default), and again to them when
they join. `/ah update` checks at once. Nothing is downloaded or installed; the notice only links
the release page. Set `update_check` to `false` to turn the daily check off. If the server has no
internet access or `http.outbound` is not approved, the check fails quietly.

## Build

Needs Rust 1.100.1 (pinned in `rust-toolchain.toml`) and the `wasm32-wasip3` target.

```
cargo test     # host target, pure logic
cargo wasm     # the plugin: target/wasm32-wasip3/release/pumpkinah.wasm
```

## For plugin authors

PumpkinAH talks to PVault through [`pvault-ipc`](https://github.com/vyPal/PVault) (0BSD) and to
basics through its JSON IPC (`{"kind": "balance" | "deposit" | "withdraw", "player", "amount"}`).
