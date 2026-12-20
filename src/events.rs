//! Clicks in auction windows, closing them, joining and leaving.

use pumpkin_plugin_api::{
    Context, EventHandler, EventRef, Server,
    common::ClickType,
    events::{
        EventPriority, InventoryClickEvent, InventoryCloseEvent, InventoryDragEvent,
        PlayerJoinEvent, PlayerLeaveEvent,
    },
    scheduler,
};

use crate::{
    actions,
    gui::{self, SlotKind, View},
    gui_config::Action,
    state,
};

/// What a click asked for, worked out while handling the event and done a tick later, after the
/// server has finished undoing the click.
struct Pending {
    player: String,
    slot: SlotKind,
    view: View,
}

struct OnClick;

impl EventHandler<InventoryClickEvent> for OnClick {
    async fn handle(&self, _server: Server, event: EventRef<'_, InventoryClickEvent>) {
        let Ok(mut ev) = event.get() else { return };
        let id = crate::player_id(&ev.player);
        let raw = ev.raw_slot;
        let click = ev.click_type;
        let window = ev.window_type;
        // Decide under the lock; no awaits until it is released.
        let decision = state::with(|st| {
            let s = st.sessions.get_mut(&id)?;
            if window != Some(s.screen) {
                // Some other window is open now; ours is gone.
                st.sessions.remove(&id);
                return None;
            }
            let usable = matches!(
                click,
                ClickType::Left | ClickType::Right | ClickType::ShiftLeft | ClickType::ShiftRight
            );
            let in_window = raw >= 0 && (raw as u32) < s.size;
            let pending = if usable && in_window && !s.busy {
                s.slots.get(&(raw as u32)).copied().map(|slot| {
                    s.busy = true;
                    Pending {
                        player: id.clone(),
                        slot,
                        view: s.view.clone(),
                    }
                })
            } else {
                None
            };
            Some(pending)
        })
        .flatten();
        let Some(pending) = decision else { return };
        // Every click in an auction window is refused, in the window and in the player's own
        // inventory below it, so nothing can be taken out or put in.
        ev.cancelled = true;
        let _ = event.set(ev);
        if let Some(p) = pending {
            scheduler::schedule_delayed_task(1, move |server| async move { run(server, p).await });
        }
    }
}

async fn run(server: Server, p: Pending) {
    let Some(player) = crate::player_by_id(&server, &p.player) else {
        gui::close_session(&p.player);
        return;
    };
    let back = || match &p.view {
        View::Confirm { back, .. } | View::Categories { back } => (**back).clone(),
        _ => View::main(),
    };
    let mut reopen = Some(p.view.clone());
    match p.slot {
        SlotKind::Listing(id) => {
            actions::confirm(&player, id, p.view.clone()).await;
            reopen = None;
        }
        SlotKind::OwnListing(_) => reopen = None,
        SlotKind::MyListing(id) => actions::cancel_own(&player, id).await,
        SlotKind::Collect(id) => actions::collect_one(&player, id).await,
        SlotKind::Category(c) => {
            reopen = Some(match back() {
                View::Main { mut filter, .. } => {
                    filter.category = c;
                    View::Main { page: 0, filter }
                }
                _ => View::main(),
            });
        }
        SlotKind::Button(action) => match action {
            Action::None => reopen = None,
            Action::PrevPage | Action::NextPage => {
                let step = |page: usize| {
                    if action == Action::NextPage {
                        page + 1
                    } else {
                        page.saturating_sub(1)
                    }
                };
                reopen = Some(match p.view.clone() {
                    View::Main { page, filter } => View::Main {
                        page: step(page),
                        filter,
                    },
                    View::MyListings { page } => View::MyListings { page: step(page) },
                    View::Collection { page } => View::Collection { page: step(page) },
                    v => v,
                });
            }
            Action::Sort => {
                reopen = Some(match p.view.clone() {
                    View::Main { mut filter, .. } => {
                        filter.sort = filter.sort.next();
                        View::Main { page: 0, filter }
                    }
                    v => v,
                });
            }
            Action::Categories => {
                reopen = Some(View::Categories {
                    back: Box::new(p.view.clone()),
                });
            }
            Action::MyListings => reopen = Some(View::MyListings { page: 0 }),
            Action::Collection => reopen = Some(View::Collection { page: 0 }),
            Action::Back | Action::Cancel => reopen = Some(back()),
            Action::Close => {
                gui::close_session(&p.player);
                player.close_inventory().await;
                reopen = None;
            }
            Action::Refresh => {}
            Action::CollectAll => actions::collect_all(&player).await,
            Action::Confirm => {
                if let View::Confirm { listing, .. } = &p.view {
                    actions::buy(&server, &player, *listing).await;
                }
                reopen = Some(back());
            }
        },
    }
    match reopen {
        Some(view) => gui::open(&player, view).await,
        None => {
            state::with(|st| {
                if let Some(s) = st.sessions.get_mut(&p.player) {
                    s.busy = false;
                }
            });
        }
    }
}

struct OnDrag;

impl EventHandler<InventoryDragEvent> for OnDrag {
    async fn handle(&self, _server: Server, event: EventRef<'_, InventoryDragEvent>) {
        let Ok(mut ev) = event.get() else { return };
        let id = crate::player_id(&ev.player);
        if state::with(|st| st.sessions.contains_key(&id)).unwrap_or(false) {
            ev.cancelled = true;
            let _ = event.set(ev);
        }
    }
}

struct OnClose;

impl EventHandler<InventoryCloseEvent> for OnClose {
    async fn handle(&self, _server: Server, event: EventRef<'_, InventoryCloseEvent>) {
        let Ok(ev) = event.get() else { return };
        let id = crate::player_id(&ev.player);
        // Opening the next auction window can close the last one, so look again shortly: only
        // forget the session when no window is open any more.
        scheduler::schedule_delayed_task(2, move |server| async move {
            match crate::player_by_id(&server, &id) {
                Some(p) if p.has_open_inventory() => {}
                _ => gui::close_session(&id),
            }
        });
    }
}

struct OnJoin;

impl EventHandler<PlayerJoinEvent> for OnJoin {
    async fn handle(&self, _server: Server, event: EventRef<'_, PlayerJoinEvent>) {
        let Ok(ev) = event.get() else { return };
        let id = crate::player_id(&ev.player);
        // A moment later, so the messages are not lost among the join messages.
        scheduler::schedule_delayed_task(40, move |server| async move {
            if let Some(p) = crate::player_by_id(&server, &id) {
                actions::on_join(&p).await;
                crate::updater::notify(&p).await;
            }
        });
    }
}

struct OnLeave;

impl EventHandler<PlayerLeaveEvent> for OnLeave {
    async fn handle(&self, _server: Server, event: EventRef<'_, PlayerLeaveEvent>) {
        let Ok(ev) = event.get() else { return };
        gui::close_session(&crate::player_id(&ev.player));
    }
}

pub fn register(context: &Context) {
    context.register_event_handler(OnClick, EventPriority::Highest, true);
    context.register_event_handler(OnDrag, EventPriority::Highest, true);
    context.register_event_handler(OnClose, EventPriority::Lowest, false);
    context.register_event_handler(OnJoin, EventPriority::Lowest, false);
    context.register_event_handler(OnLeave, EventPriority::Lowest, false);
}
