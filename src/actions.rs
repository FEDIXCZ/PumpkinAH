//! What players and admins do: list, buy, take down, collect, and the expiry pump.
//!
//! The order of steps matters for safety. Items leave the player before a listing exists, a
//! listing is reserved before money moves, and a bought item goes into the buyer's collection
//! box in the same save that removes the listing. If the server stops halfway, an item can be
//! stuck in a collection box, but it is never in two places at once.

use pumpkin_plugin_api::{ItemStack, Player, Server, host::sounds::SoundCategory};
use serde_json::json;

use crate::{
    economy::{self, Account, Currency, EcoError},
    gui::{self, View},
    items, money,
    state::{self, State},
    store::{CollectEntry, Payout, ReserveError, SaleNotice, Trade},
};

/// Sends a message from the language file, with the prefix, to a player.
pub fn tell(player: &Player, key: &str, args: &[(&str, String)]) {
    let locale = player.get_locale();
    let Some(text) = state::with(|st| {
        format!(
            "{}{}",
            st.lang.get(&locale, "prefix"),
            st.lang.fmt(&locale, key, args)
        )
    }) else {
        return;
    };
    player.send_system_message(items::chat(&text), false);
}

fn price(st: &State, c: &Currency, amount: i64) -> String {
    economy::format(c, &st.cfg.price_format, amount)
}

fn fmt_price(c: &Currency, amount: i64) -> String {
    state::with(|st| price(st, c, amount)).unwrap_or_else(|| money::format(amount, c.digits))
}

fn account(player: &Player) -> Account {
    Account {
        id: crate::player_id(player),
        name: player.get_name(),
    }
}

/// Gives an item back to a player, dropping what does not fit.
async fn give_back(player: &Player, stack: ItemStack) {
    player.get_inventory().give_item(stack, true).await;
}

fn eco_unavailable(player: &Player, e: &EcoError) {
    match e {
        EcoError::Unavailable => tell(player, "msg.no_economy", &[]),
        EcoError::Other(err) => {
            tracing::warn!("[PumpkinAH] Economy error: {err}");
            tell(player, "msg.economy_error", &[]);
        }
        EcoError::Insufficient { .. } => tell(player, "msg.economy_error", &[]),
    }
}

/// `/ah sell <price> [amount]`: lists the item in the main hand.
pub async fn sell(server: &Server, player: &Player, price_text: &str, amount: Option<u32>) {
    let Some(c) = economy::currency().await else {
        tell(player, "msg.no_economy", &[]);
        return;
    };
    let Some((min, max, fee, duration)) = state::with(|st| {
        (
            money::from_major(st.cfg.min_price, c.digits),
            money::from_major(st.cfg.max_price, c.digits),
            money::from_major(st.cfg.listing_fee, c.digits),
            st.cfg.duration_secs(),
        )
    }) else {
        return;
    };
    let price = match money::parse(price_text, c.digits) {
        Ok(p) => p,
        Err(e) => {
            tell(player, "msg.sell.bad_price", &[("error", e)]);
            return;
        }
    };
    if price < min || price > max {
        tell(
            player,
            "msg.sell.price_range",
            &[("min", fmt_price(&c, min)), ("max", fmt_price(&c, max))],
        );
        return;
    }
    let me = crate::player_id(player);
    let limit = gui::listing_limit(player).await;
    let count = state::with(|st| st.store.data.active_count(&me)).unwrap_or(0);
    if count >= limit as usize {
        tell(
            player,
            "msg.sell.limit",
            &[("count", count.to_string()), ("limit", limit.to_string())],
        );
        return;
    }

    // Take the item first, so it cannot be moved or used while it is being listed.
    let inv = player.get_inventory();
    let slot = u32::from(inv.get_selected_slot());
    let Some(held) = inv.as_inventory().remove_item(slot).await else {
        tell(player, "msg.sell.no_item", &[]);
        return;
    };
    let id = held.get_registry_key().await;
    if state::with(|st| st.cfg.is_blacklisted(&id)).unwrap_or(true) {
        let name = items::display_name(&held).await;
        give_back(player, held).await;
        tell(player, "msg.sell.blacklisted", &[("item", name)]);
        return;
    }
    let have = u32::from(held.get_count().await);
    let amount = amount.unwrap_or(have);
    if amount == 0 || amount > have {
        give_back(player, held).await;
        tell(
            player,
            "msg.sell.bad_amount",
            &[("count", have.to_string())],
        );
        return;
    }
    let listed = if amount < have {
        let rest = held.with_count((have - amount) as u8).await;
        let part = held.with_count(amount as u8).await;
        give_back(player, rest).await;
        part
    } else {
        held
    };

    let who = account(player);
    if fee > 0 {
        match economy::withdraw(&c, &who, fee, "PumpkinAH listing fee").await {
            Ok(()) => {}
            Err(EcoError::Insufficient { balance }) => {
                give_back(player, listed).await;
                tell(
                    player,
                    "msg.sell.fee_missing",
                    &[
                        ("fee", fmt_price(&c, fee)),
                        ("balance", fmt_price(&c, balance)),
                    ],
                );
                return;
            }
            Err(e) => {
                give_back(player, listed).await;
                eco_unavailable(player, &e);
                return;
            }
        }
    }

    let Some(stored) = items::store(&listed).await else {
        give_back(player, listed).await;
        if fee > 0 {
            let _ = economy::deposit(&c, &who, fee, "PumpkinAH listing fee refund").await;
        }
        tell(player, "msg.economy_error", &[]);
        return;
    };
    let now = state::now();
    let name = stored.name.clone();
    let shown_count = stored.count;
    let saved = state::with(|st| {
        let id = st.store.data.add_listing(&me, &who.name, stored, price, now, duration);
        if state::save(st) {
            st.store.log(
                now,
                "list",
                json!({"id": id, "seller": me, "seller_name": who.name, "item": name, "count": shown_count, "price": price, "fee": fee}),
            );
            Some(id)
        } else {
            st.store.data.listings.remove(&id);
            None
        }
    })
    .flatten();
    if saved.is_none() {
        give_back(player, listed).await;
        if fee > 0 {
            let _ = economy::deposit(&c, &who, fee, "PumpkinAH listing fee refund").await;
        }
        tell(player, "msg.economy_error", &[]);
        return;
    }
    if fee > 0 {
        tell(player, "msg.sell.fee_paid", &[("fee", fmt_price(&c, fee))]);
    }
    let expires =
        state::with(|st| st.lang.duration(&player.get_locale(), duration)).unwrap_or_default();
    tell(
        player,
        "msg.sell.listed",
        &[
            ("count", shown_count.to_string()),
            ("item", name.clone()),
            ("price", fmt_price(&c, price)),
            ("expires", expires),
        ],
    );
    let (average, broadcast) = state::with(|st| {
        let avg = if st.cfg.show_average_price {
            st.store.data.average_unit_price(&id)
        } else {
            None
        };
        (avg, st.cfg.broadcast_new_listings)
    })
    .unwrap_or((None, false));
    if let Some((avg, sales)) = average {
        tell(
            player,
            "msg.sell.average",
            &[
                ("item", name.clone()),
                ("price", fmt_price(&c, avg)),
                ("sales", sales.to_string()),
            ],
        );
    }
    if broadcast {
        let args = [
            ("seller", who.name.clone()),
            ("count", shown_count.to_string()),
            ("item", name),
            ("price", fmt_price(&c, price)),
        ];
        for other in server.get_all_players() {
            if crate::player_id(&other) != me {
                tell(&other, "msg.broadcast.listed", &args);
            }
        }
    }
}

/// `/ah history`: the player's last trades in chat.
pub async fn history(player: &Player) {
    let me = crate::player_id(player);
    let currency = economy::currency().await;
    let locale = player.get_locale();
    let now = state::now();
    let lines = state::with(|st| {
        let digits = currency
            .as_ref()
            .map_or(st.cfg.basics_fraction_digits, |c| c.digits);
        st.store
            .data
            .history_of(&me)
            .into_iter()
            .take(st.cfg.history_size as usize)
            .map(|h| {
                let key = match h.kind {
                    Trade::Sold => "msg.history.sold",
                    Trade::Bought => "msg.history.bought",
                };
                let price = currency
                    .as_ref()
                    .map_or_else(|| money::format(h.price, digits), |c| price(st, c, h.price));
                let args = [
                    ("when", st.lang.duration(&locale, now.saturating_sub(h.at))),
                    ("count", h.count.to_string()),
                    ("item", h.item.clone()),
                    ("other", h.other.clone()),
                    ("price", price),
                ];
                (key, args)
            })
            .collect::<Vec<_>>()
    })
    .unwrap_or_default();
    if lines.is_empty() {
        tell(player, "msg.history.empty", &[]);
        return;
    }
    tell(player, "msg.history.header", &[]);
    for (key, args) in lines {
        tell(player, key, &args);
    }
}

/// Plays the configured sale sound to a seller, if there is one.
fn sale_sound(player: &Player) {
    let Some(sound) = state::with(|st| st.cfg.sale_sound.clone()).filter(|s| !s.is_empty()) else {
        return;
    };
    player.get_world().play_custom_sound(
        &sound,
        SoundCategory::Players,
        player.get_position(),
        1.0,
        1.0,
    );
}

/// Buys a listing the player confirmed.
pub async fn buy(server: &Server, player: &Player, listing_id: u64) {
    let Some(c) = economy::currency().await else {
        tell(player, "msg.no_economy", &[]);
        return;
    };
    let me = crate::player_id(player);
    let now = state::now();
    let listing = match state::with(|st| st.store.data.reserve(listing_id, &me, now)) {
        Some(Ok(l)) => l,
        Some(Err(ReserveError::Gone)) | None => return tell(player, "msg.buy.gone", &[]),
        Some(Err(ReserveError::Own)) => return tell(player, "msg.buy.own", &[]),
        Some(Err(ReserveError::Busy)) => return tell(player, "msg.buy.busy", &[]),
    };
    let release = || {
        state::with(|st| st.store.data.release(listing_id));
    };

    let buyer = account(player);
    let reason = format!("PumpkinAH: bought listing #{listing_id}");
    match economy::withdraw(&c, &buyer, listing.price, &reason).await {
        Ok(()) => {}
        Err(EcoError::Insufficient { balance }) => {
            release();
            tell(
                player,
                "msg.buy.no_money",
                &[
                    ("price", fmt_price(&c, listing.price)),
                    ("balance", fmt_price(&c, balance)),
                ],
            );
            return;
        }
        Err(e) => {
            release();
            eco_unavailable(player, &e);
            return;
        }
    }

    let now = state::now();
    let tax = state::with(|st| money::tax(listing.price, st.cfg.sales_tax_percent)).unwrap_or(0);
    let earned = listing.price - tax;
    let done = state::with(|st| {
        let (sold, entry) = st.store.data.complete_sale(listing_id, &me, now)?;
        st.store.data.record_trade(&sold, &me, &buyer.name, now);
        state::save(st);
        st.store.log(
            now,
            "sale",
            json!({"id": sold.id, "seller": sold.seller, "buyer": me, "buyer_name": buyer.name, "item": sold.item.name, "count": sold.item.count, "price": sold.price, "tax": tax}),
        );
        Some((sold, entry))
    })
    .flatten();
    let Some((sold, entry)) = done else {
        // Cannot happen while the reservation holds, but never keep money for nothing.
        let _ = economy::deposit(&c, &buyer, listing.price, "PumpkinAH refund").await;
        release();
        tell(player, "msg.buy.gone", &[]);
        return;
    };

    // Pay the seller; if that fails, the money is owed and paid later.
    let seller = Account {
        id: sold.seller.clone(),
        name: sold.seller_name.clone(),
    };
    let paid = economy::deposit(
        &c,
        &seller,
        earned,
        &format!("PumpkinAH: sold listing #{listing_id}"),
    )
    .await;
    if let Err(e) = &paid {
        tracing::warn!(
            "[PumpkinAH] Could not pay {} for listing #{listing_id}: {e:?}. Will retry.",
            seller.name
        );
        state::with(|st| {
            st.store.data.add_payout(
                &seller.id,
                Payout {
                    listing: listing_id,
                    amount: earned,
                    at: now,
                },
            );
            state::save(st);
            st.store.log(
                now,
                "payout_owed",
                json!({"id": listing_id, "seller": seller.id, "amount": earned}),
            );
        });
    }

    // Tell the seller now, or when they come back.
    let online = crate::player_by_id(server, &seller.id);
    match &online {
        Some(s) => {
            sale_sound(s);
            tell(
                s,
                "msg.sold",
                &[
                    ("buyer", buyer.name.clone()),
                    ("count", sold.item.count.to_string()),
                    ("item", sold.item.name.clone()),
                    ("earned", fmt_price(&c, earned)),
                ],
            );
            if paid.is_err() {
                tell(
                    s,
                    "msg.payout_pending",
                    &[("amount", fmt_price(&c, earned))],
                );
            }
        }
        None => {
            state::with(|st| {
                st.store.data.add_notice(
                    &seller.id,
                    SaleNotice {
                        item: sold.item.name.clone(),
                        count: sold.item.count,
                        buyer: buyer.name.clone(),
                        earned,
                        at: now,
                    },
                );
                state::save(st);
            });
        }
    }

    tell(
        player,
        "msg.buy.done",
        &[
            ("count", sold.item.count.to_string()),
            ("item", sold.item.name.clone()),
            ("price", fmt_price(&c, sold.price)),
        ],
    );
    if !deliver(player, entry).await {
        tell(player, "msg.buy.to_collection", &[]);
    }
}

/// Hands one collection box entry to the player if it fits. Returns whether it did.
pub async fn deliver(player: &Player, entry_id: u64) -> bool {
    let me = crate::player_id(player);
    let Some(entry) = state::with(|st| {
        st.store
            .data
            .collection_of(&me)
            .iter()
            .find(|e| e.id == entry_id)
            .cloned()
    })
    .flatten() else {
        return false;
    };
    let Some(stack) = items::restore(&entry.item) else {
        tracing::warn!(
            "[PumpkinAH] Collection entry #{entry_id} of {me} cannot be rebuilt; left in place."
        );
        return false;
    };
    let inv = player.get_inventory();
    if !inv.as_inventory().has_space_for(stack.clone().await).await {
        return false;
    }
    // Out of the box (and saved) before it goes into the inventory: never in both.
    let taken: Option<CollectEntry> = state::with(|st| {
        let e = st.store.data.take_collection(&me, entry_id)?;
        if state::save(st) {
            st.store.log(
                state::now(),
                "collect",
                json!({"entry": e.id, "player": me, "item": e.item.name, "count": e.item.count}),
            );
            Some(e)
        } else {
            st.store.data.restore_collection(&me, e);
            None
        }
    })
    .flatten();
    if taken.is_none() {
        return false;
    }
    if let Some(left) = inv.as_inventory().add_item(stack).await {
        // Filled up in the meantime: whatever is left drops at the player's feet.
        give_back(player, left).await;
    }
    true
}

/// Takes one entry from the collection window.
pub async fn collect_one(player: &Player, entry_id: u64) {
    let item = state::with(|st| {
        st.store
            .data
            .collection_of(&crate::player_id(player))
            .iter()
            .find(|e| e.id == entry_id)
            .map(|e| (e.item.name.clone(), e.item.count))
    })
    .flatten();
    let Some((name, count)) = item else { return };
    if deliver(player, entry_id).await {
        tell(
            player,
            "msg.collect.taken",
            &[("count", count.to_string()), ("item", name)],
        );
    } else {
        tell(player, "msg.collect.full", &[]);
    }
}

/// Takes everything that fits from the collection box.
pub async fn collect_all(player: &Player) {
    let me = crate::player_id(player);
    let ids: Vec<u64> = state::with(|st| {
        st.store
            .data
            .collection_of(&me)
            .iter()
            .map(|e| e.id)
            .collect()
    })
    .unwrap_or_default();
    if ids.is_empty() {
        tell(player, "msg.collect.empty", &[]);
        return;
    }
    let mut taken = 0;
    for id in ids {
        if deliver(player, id).await {
            taken += 1;
        } else {
            tell(player, "msg.collect.full", &[]);
            break;
        }
    }
    if taken > 0 {
        tell(
            player,
            "msg.collect.taken_all",
            &[("count", taken.to_string())],
        );
    }
}

/// Takes one of the player's own listings down.
pub async fn cancel_own(player: &Player, listing_id: u64) {
    use crate::store::CancelError as E;
    let me = crate::player_id(player);
    let now = state::now();
    let result = state::with(|st| {
        let r = st.store.data.cancel(listing_id, &me, false, now);
        if let Ok(l) = &r {
            state::save(st);
            st.store.log(
                now,
                "cancel",
                json!({"id": l.id, "seller": me, "item": l.item.name}),
            );
        }
        r
    });
    match result {
        Some(Ok(l)) => tell(
            player,
            "msg.cancel.done",
            &[("count", l.item.count.to_string()), ("item", l.item.name)],
        ),
        Some(Err(E::Busy)) => tell(player, "msg.cancel.busy", &[]),
        Some(Err(E::NotOwner)) => tell(player, "msg.cancel.not_owner", &[]),
        Some(Err(E::Gone)) | None => tell(player, "msg.cancel.gone", &[]),
    }
}

/// Pays out money owed to a seller. Returns what was paid.
pub async fn pay_owed(seller: &Account) -> i64 {
    let Some(c) = economy::currency().await else {
        return 0;
    };
    let owed = state::with(|st| {
        let p = st.store.data.take_payouts(&seller.id);
        if !p.is_empty() {
            state::save(st);
        }
        p
    })
    .unwrap_or_default();
    let mut paid = 0;
    for p in owed {
        let reason = format!("PumpkinAH: sold listing #{}", p.listing);
        if economy::deposit(&c, seller, p.amount, &reason)
            .await
            .is_ok()
        {
            paid += p.amount;
            state::with(|st| {
                st.store.log(
                    state::now(),
                    "payout_paid",
                    json!({"id": p.listing, "seller": seller.id, "amount": p.amount}),
                )
            });
        } else {
            state::with(|st| {
                st.store.data.add_payout(&seller.id, p);
                state::save(st);
            });
        }
    }
    paid
}

/// When a player joins: money owed, sales while away and items waiting.
pub async fn on_join(player: &Player) {
    let me = account(player);
    let notices = state::with(|st| {
        let n = st.store.data.take_notices(&me.id);
        if !n.is_empty() {
            state::save(st);
        }
        n
    })
    .unwrap_or_default();
    let c = economy::currency().await;
    if !notices.is_empty() {
        let total: i64 = notices.iter().map(|n| n.earned).sum();
        let total = c
            .as_ref()
            .map_or_else(|| total.to_string(), |c| fmt_price(c, total));
        tell(
            player,
            "msg.sold_offline",
            &[("count", notices.len().to_string()), ("total", total)],
        );
    }
    let paid = pay_owed(&me).await;
    if paid > 0
        && let Some(c) = &c
    {
        tell(player, "msg.payout_paid", &[("amount", fmt_price(c, paid))]);
    }
    let waiting = state::with(|st| st.store.data.collection_of(&me.id).len()).unwrap_or(0);
    if waiting > 0 {
        tell(
            player,
            "msg.collect.waiting",
            &[("count", waiting.to_string())],
        );
    }
}

/// Moves expired listings to collection boxes and retries money owed to online sellers.
pub async fn expiry_pump(server: Server) {
    let now = state::now();
    let expired = state::with(|st| {
        let gone = st.store.data.expire(now);
        if !gone.is_empty() {
            state::save(st);
            for l in &gone {
                st.store.log(
                    now,
                    "expire",
                    json!({"id": l.id, "seller": l.seller, "item": l.item.name}),
                );
            }
        }
        gone
    })
    .unwrap_or_default();
    let mut per_seller: std::collections::BTreeMap<String, usize> = Default::default();
    for l in &expired {
        *per_seller.entry(l.seller.clone()).or_default() += 1;
    }
    for (seller, n) in per_seller {
        if let Some(p) = crate::player_by_id(&server, &seller) {
            tell(&p, "msg.expired_notice", &[("count", n.to_string())]);
        }
    }
    let owed: Vec<String> =
        state::with(|st| st.store.data.payouts.keys().cloned().collect()).unwrap_or_default();
    for id in owed {
        if let Some(p) = crate::player_by_id(&server, &id) {
            let acc = account(&p);
            let paid = pay_owed(&acc).await;
            if paid > 0
                && let Some(c) = economy::currency().await
            {
                tell(&p, "msg.payout_paid", &[("amount", fmt_price(&c, paid))]);
            }
        }
    }
}

/// Opens the confirm window for a listing.
pub async fn confirm(player: &Player, listing_id: u64, back: View) {
    gui::open(
        player,
        View::Confirm {
            listing: listing_id,
            back: Box::new(back),
        },
    )
    .await;
}
