# Configuration: `config.json`

All files live in `plugins/data/PumpkinAH/`. After editing, run `/ah reload`.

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

## Data and safety

- Listings are saved to `listings.json` after every change. Every listing, sale, take-down, expiry and collection is logged to `ah.log.jsonl` (rotated at 5 MB).
- Items leave the seller's inventory before a listing exists, and a listing is locked while it is being bought, so items cannot be duplicated.
- If the economy refuses to pay a seller, the money is kept as owed and paid when they are next online.
