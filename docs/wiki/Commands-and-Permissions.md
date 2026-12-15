# Commands and Permissions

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
