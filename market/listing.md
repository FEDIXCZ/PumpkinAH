# Pumpkin Market listing

Name: PumpkinAH
Category: Economy (or Utilities if Economy is not offered)
Price: Free
Status: Early Access
Icon: market/icon.jpg (512x512)
Keywords: auction, auction house, ah, economy, shop, market, trade, gui, pvault, basics

## Short description

Auction House for Pumpkin: sell and buy items in a fully configurable GUI. Works with PVault or basics.

## Description

PumpkinAH adds a server-wide auction house. Players list the item in their hand with `/ah sell <price>`,
browse everything for sale with `/ah`, and buy with two clicks. Money goes through **PVault** or the
**basics** economy.

**Features**

- Chest GUI with pages, categories, sorting and search (`/ah search <text>`)
- Confirm window before every purchase
- Collection box for expired, taken-down and bought items that did not fit
- Listing fee, sales tax, price limits, item blacklist and per-permission listing limits
- Offline sellers get paid and see a summary when they join
- Every window, button, icon, name and lore line is editable in `gui.json` (glint and resource
  pack item models included)
- Messages in each player's client language: English and Czech included, add your own in `lang/`
- Safe against duplication: items leave the inventory before a listing exists, and a listing is
  locked while it is being bought
- Audit log of every listing, sale and collection in `ah.log.jsonl`

**Requirements**

- Pumpkin 0.3.0 or newer
- PVault (recommended) or basics

**Commands**

- `/ah` - open the auction house
- `/ah sell <price> [amount]` - sell the item in your hand
- `/ah search <text>` - find listings
- `/ah listings` - your listings
- `/ah collect` - your collection box
- `/ah admin remove <id>`, `/ah admin expire <player>`, `/ah reload` - admin tools

Source and full documentation: https://github.com/FEDIXCZ/PumpkinAH
