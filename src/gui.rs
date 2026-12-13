//! The auction windows: what each one shows, and which slot does what.
//!
//! A window is drawn in two steps: everything that needs the state (texts, which listings go in
//! which slot) is worked out under the lock, then the item stacks are built and the window is
//! opened without it. The session remembers what each slot means, so a click only has to look it
//! up.

use std::collections::HashMap;

use pumpkin_plugin_api::{Player, Screen, gui::Gui};

use crate::{
    browse::{self, Category, Filter},
    economy::{self, Currency},
    gui_config::{Action, Icon, Window},
    items,
    lang::Lang,
    state::{self, State},
    store::{CollectEntry, Listing, StoredItem},
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum View {
    Main { page: usize, filter: Filter },
    Confirm { listing: u64, back: Box<View> },
    MyListings { page: usize },
    Collection { page: usize },
    Categories { back: Box<View> },
}

impl View {
    pub fn main() -> Self {
        Self::Main {
            page: 0,
            filter: Filter::default(),
        }
    }
}

/// What a slot of an open window does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlotKind {
    Button(Action),
    /// Someone else's listing: opens the confirm window.
    Listing(u64),
    /// The player's own listing in the main window: nothing.
    OwnListing(u64),
    /// In "my listings": takes it down.
    MyListing(u64),
    Collect(u64),
    Category(Category),
}

#[derive(Debug, Clone)]
pub struct Session {
    pub view: View,
    pub screen: Screen,
    pub size: u32,
    pub slots: HashMap<u32, SlotKind>,
    /// A click is being handled; further clicks are ignored until it is done.
    pub busy: bool,
}

fn screen(rows: u8) -> Screen {
    match rows {
        1 => Screen::Generic9x1,
        2 => Screen::Generic9x2,
        3 => Screen::Generic9x3,
        4 => Screen::Generic9x4,
        5 => Screen::Generic9x5,
        _ => Screen::Generic9x6,
    }
}

/// One slot's content, rendered to text but not yet an item stack.
enum Spec {
    Icon {
        icon: Icon,
        name: Option<String>,
        lore: Vec<String>,
    },
    Item {
        item: StoredItem,
        lore: Vec<String>,
    },
}

struct Plan {
    title: String,
    rows: u8,
    specs: Vec<(u32, Spec)>,
    slots: HashMap<u32, SlotKind>,
    /// The view after clamping its page.
    view: View,
}

/// Values that need an await, collected before the lock is taken.
pub struct Extras {
    pub currency: Option<Currency>,
    pub balance: Option<i64>,
    pub limit: u32,
    pub locale: String,
    pub player_id: String,
}

fn price(st: &State, c: Option<&Currency>, amount: i64) -> String {
    c.map_or_else(
        || crate::money::format(amount, st.cfg.basics_fraction_digits),
        |c| economy::format(c, &st.cfg.price_format, amount),
    )
}

fn render_lines(
    lang: &Lang,
    locale: &str,
    lines: &[String],
    args: &[(&str, String)],
) -> Vec<String> {
    lines.iter().map(|l| lang.render(locale, l, args)).collect()
}

fn listing_args(st: &State, ex: &Extras, l: &Listing, now: u64) -> Vec<(&'static str, String)> {
    vec![
        ("price", price(st, ex.currency.as_ref(), l.price)),
        ("seller", l.seller_name.clone()),
        (
            "expires",
            st.lang.duration(&ex.locale, l.expires.saturating_sub(now)),
        ),
        ("amount", l.item.count.to_string()),
        ("item", l.item.name.clone()),
        ("id", l.id.to_string()),
    ]
}

/// Adds the window's buttons and filler to a plan.
fn decorate(
    st: &State,
    ex: &Extras,
    w: &Window,
    args: &[(&str, String)],
    content: &[u32],
    plan: &mut Plan,
) {
    let mut used = std::collections::HashSet::new();
    for b in &w.buttons {
        if !used.insert(b.slot) {
            continue; // two buttons in one slot: the first wins
        }
        // A button wins over content in the same slot.
        plan.specs.retain(|(s, _)| *s != b.slot);
        plan.slots.insert(b.slot, SlotKind::Button(b.action));
        plan.specs.push((
            b.slot,
            Spec::Icon {
                icon: b.icon.clone(),
                name: b
                    .icon
                    .name
                    .as_ref()
                    .map(|n| st.lang.render(&ex.locale, n, args)),
                lore: render_lines(&st.lang, &ex.locale, &b.icon.lore, args),
            },
        ));
    }
    if let Some(f) = &w.filler {
        for slot in 0..w.size() {
            if !plan.specs.iter().any(|(s, _)| *s == slot) && !content.contains(&slot) {
                plan.specs.push((
                    slot,
                    Spec::Icon {
                        icon: f.clone(),
                        name: f.name.as_ref().map(|n| st.lang.render(&ex.locale, n, args)),
                        lore: render_lines(&st.lang, &ex.locale, &f.lore, args),
                    },
                ));
            }
        }
    }
}

fn plan(st: &State, ex: &Extras, view: View, now: u64) -> Plan {
    let me = ex.player_id.as_str();
    let my_count = st.store.data.active_count(me);
    let collection_count = st.store.data.collection_of(me).len();
    let balance = match (ex.balance, ex.currency.as_ref()) {
        (Some(b), Some(_)) => price(st, ex.currency.as_ref(), b),
        _ => "?".into(),
    };
    let base_args = |page: usize, pages: usize, filter: Option<&Filter>| {
        let mut a: Vec<(&str, String)> = vec![
            ("page", (page + 1).to_string()),
            ("pages", pages.to_string()),
            ("balance", balance.clone()),
            ("my_count", my_count.to_string()),
            ("my_limit", ex.limit.to_string()),
            ("collection_count", collection_count.to_string()),
        ];
        if let Some(f) = filter {
            a.push((
                "category",
                st.lang.render(
                    &ex.locale,
                    &format!("{{t:category.{}}}", f.category.key()),
                    &[],
                ),
            ));
            a.push((
                "sort",
                st.lang.get(&ex.locale, &format!("sort.{}", f.sort.key())),
            ));
            a.push(("search", f.search.clone().unwrap_or_default()));
        }
        a
    };
    let new_plan = |w: &Window, view: View| Plan {
        title: String::new(),
        rows: w.rows,
        specs: Vec::new(),
        slots: HashMap::new(),
        view,
    };

    match view {
        View::Main { page, filter } => {
            let w = &st.gui.main;
            let content = w.content();
            let list = filter.apply(st.store.data.listings.values());
            let pages = browse::pages(list.len(), content.len());
            let (shown, page) = browse::page_of(&list, page, content.len().max(1));
            let args = base_args(page, pages, Some(&filter));
            let mut p = new_plan(
                w,
                View::Main {
                    page,
                    filter: filter.clone(),
                },
            );
            p.title = st.lang.render(&ex.locale, &w.title, &args);
            for (slot, l) in content.iter().zip(shown) {
                let own = l.seller == me;
                let template = if own {
                    &st.gui.own_listing_lore
                } else {
                    &st.gui.listing_lore
                };
                let lore = render_lines(
                    &st.lang,
                    &ex.locale,
                    template,
                    &listing_args(st, ex, l, now),
                );
                p.slots.insert(
                    *slot,
                    if own {
                        SlotKind::OwnListing(l.id)
                    } else {
                        SlotKind::Listing(l.id)
                    },
                );
                p.specs.push((
                    *slot,
                    Spec::Item {
                        item: l.item.clone(),
                        lore,
                    },
                ));
            }
            decorate(st, ex, w, &args, &content, &mut p);
            p
        }
        View::Confirm { listing, back } => {
            let w = &st.gui.confirm;
            let content = w.content();
            let mut p = new_plan(
                w,
                View::Confirm {
                    listing,
                    back: back.clone(),
                },
            );
            let mut args = base_args(0, 1, None);
            if let Some(l) = st.store.data.listings.get(&listing) {
                args.extend(listing_args(st, ex, l, now));
                if let Some(slot) = content.first() {
                    let lore = render_lines(&st.lang, &ex.locale, &st.gui.confirm_lore, &args);
                    p.specs.push((
                        *slot,
                        Spec::Item {
                            item: l.item.clone(),
                            lore,
                        },
                    ));
                }
            }
            p.title = st.lang.render(&ex.locale, &w.title, &args);
            decorate(st, ex, w, &args, &content, &mut p);
            p
        }
        View::MyListings { page } => {
            let w = &st.gui.my_listings;
            let content = w.content();
            let filter = Filter {
                seller: Some(me.to_string()),
                ..Filter::default()
            };
            let list = filter.apply(st.store.data.listings.values());
            let pages = browse::pages(list.len(), content.len());
            let (shown, page) = browse::page_of(&list, page, content.len().max(1));
            let args = base_args(page, pages, None);
            let mut p = new_plan(w, View::MyListings { page });
            p.title = st.lang.render(&ex.locale, &w.title, &args);
            for (slot, l) in content.iter().zip(shown) {
                let lore = render_lines(
                    &st.lang,
                    &ex.locale,
                    &st.gui.my_listing_lore,
                    &listing_args(st, ex, l, now),
                );
                p.slots.insert(*slot, SlotKind::MyListing(l.id));
                p.specs.push((
                    *slot,
                    Spec::Item {
                        item: l.item.clone(),
                        lore,
                    },
                ));
            }
            decorate(st, ex, w, &args, &content, &mut p);
            p
        }
        View::Collection { page } => {
            let w = &st.gui.collection;
            let content = w.content();
            let entries: Vec<CollectEntry> = st.store.data.collection_of(me).to_vec();
            let pages = browse::pages(entries.len(), content.len());
            let (shown, page) = browse::page_of(&entries, page, content.len().max(1));
            let args = base_args(page, pages, None);
            let mut p = new_plan(w, View::Collection { page });
            p.title = st.lang.render(&ex.locale, &w.title, &args);
            for (slot, e) in content.iter().zip(shown) {
                let reason = st
                    .lang
                    .get(&ex.locale, &format!("reason.{}", reason_key(&e)));
                let a = [
                    ("reason", reason),
                    ("item", e.item.name.clone()),
                    ("amount", e.item.count.to_string()),
                ];
                let lore = render_lines(&st.lang, &ex.locale, &st.gui.collection_lore, &a);
                p.slots.insert(*slot, SlotKind::Collect(e.id));
                p.specs.push((
                    *slot,
                    Spec::Item {
                        item: e.item.clone(),
                        lore,
                    },
                ));
            }
            decorate(st, ex, w, &args, &content, &mut p);
            p
        }
        View::Categories { back } => {
            let w = &st.gui.categories;
            let content = w.content();
            let current = match back.as_ref() {
                View::Main { filter, .. } => Some(filter.clone()),
                _ => None,
            };
            let args = base_args(0, 1, current.as_ref());
            let mut p = new_plan(w, View::Categories { back: back.clone() });
            p.title = st.lang.render(&ex.locale, &w.title, &args);
            for (slot, c) in content.iter().zip(Category::ALL) {
                let Some(icon) = st.gui.category_icons.get(c.key()) else {
                    continue;
                };
                let mut icon = icon.clone();
                if current.as_ref().is_some_and(|f| f.category == c) {
                    icon.glint = true;
                }
                p.slots.insert(*slot, SlotKind::Category(c));
                p.specs.push((
                    *slot,
                    Spec::Icon {
                        name: icon
                            .name
                            .as_ref()
                            .map(|n| st.lang.render(&ex.locale, n, &args)),
                        lore: render_lines(&st.lang, &ex.locale, &icon.lore, &args),
                        icon,
                    },
                ));
            }
            decorate(st, ex, w, &args, &content, &mut p);
            p
        }
    }
}

fn reason_key(e: &CollectEntry) -> &'static str {
    use crate::store::CollectReason as R;
    match e.reason {
        R::Expired => "expired",
        R::Cancelled => "cancelled",
        R::Removed => "removed",
        R::Purchased => "purchased",
        R::Returned => "returned",
    }
}

/// Listings a player may have up at once.
pub async fn listing_limit(player: &Player) -> u32 {
    let (default, limits) =
        state::with(|st| (st.cfg.default_max_listings, st.cfg.listing_limits.clone()))
            .unwrap_or((5, Default::default()));
    let mut best = default;
    for (node, n) in limits {
        if n > best && player.has_permission(node.clone()).await {
            best = n;
        }
    }
    best
}

pub async fn extras(player: &Player) -> Extras {
    let player_id = crate::player_id(player);
    let currency = economy::currency().await;
    let balance = match &currency {
        Some(c) => economy::balance(
            c,
            &economy::Account {
                id: player_id.clone(),
                name: player.get_name(),
            },
        )
        .await
        .ok(),
        None => None,
    };
    Extras {
        currency,
        balance,
        limit: listing_limit(player).await,
        locale: player.get_locale(),
        player_id,
    }
}

/// Draws `view` for `player` and opens it, replacing whatever auction window was open.
pub async fn open(player: &Player, view: View) {
    let ex = extras(player).await;
    let now = state::now();
    let Some(p) = state::with(|st| plan(st, &ex, view, now)) else {
        return;
    };
    let scr = screen(p.rows);
    let gui = Gui::new(scr, items::text(&p.title));
    gui.set_allow_grab_items(false).await;
    gui.set_allow_put_items(false).await;
    for (slot, spec) in p.specs {
        let stack = match spec {
            Spec::Icon { icon, name, lore } => items::icon(&icon, name, lore).await,
            Spec::Item { item, lore } => items::shown(&item, &lore).await,
        };
        gui.set_item(slot, stack).await;
    }
    let id = ex.player_id.clone();
    state::with(|st| {
        st.sessions.insert(
            id,
            Session {
                view: p.view,
                screen: scr,
                size: u32::from(p.rows) * 9,
                slots: p.slots,
                busy: false,
            },
        );
    });
    player.open_gui(gui).await;
}

pub fn close_session(player_id: &str) {
    state::with(|st| st.sessions.remove(player_id));
}
