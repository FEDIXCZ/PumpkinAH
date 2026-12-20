//! The `/ah` command tree.

use pumpkin_plugin_api::{
    Server, TextComponent,
    command::{
        Arg, ArgumentType, Command, CommandError, CommandNode, CommandSender, CommandSuggestion,
        CommandSuggestions, ConsumedArgs, StringType, SuggestionRequest,
    },
    commands::{CommandHandler, CommandSuggestionHandler},
    host::command::Number,
};
use serde_json::json;

use crate::{
    actions::{self, tell},
    browse::Filter,
    economy,
    gui::{self, View},
    items, state,
};

pub const USE: &str = "PumpkinAH:use";
pub const SELL: &str = "PumpkinAH:sell";
pub const ADMIN: &str = "PumpkinAH:admin";

#[derive(Clone, Copy)]
enum Kind {
    Open,
    Sell(bool),
    Search,
    Listings,
    Collect,
    Help,
    Reload,
    Update,
    Player,
    History,
    AdminRemove,
    AdminExpire,
}

struct Handler(Kind);

fn fail(msg: &str) -> CommandError {
    CommandError::CommandFailed(TextComponent::text(msg))
}

fn text_arg(args: &ConsumedArgs, key: &str) -> Option<String> {
    match args.get_value(key) {
        Arg::Simple(s) | Arg::Msg(s) => Some(s),
        _ => None,
    }
}

fn int_arg(args: &ConsumedArgs, key: &str) -> Option<i64> {
    match args.get_value(key) {
        Arg::Num(Ok(Number::Int32(v))) => Some(i64::from(v)),
        Arg::Num(Ok(Number::Int64(v))) => Some(v),
        _ => None,
    }
}

/// A language text for whoever sent the command, console included.
fn say(sender: &CommandSender, key: &str, args: &[(&str, String)]) {
    if let Some(p) = sender.as_player() {
        tell(&p, key, args);
        return;
    }
    if let Some(text) = state::with(|st| st.lang.fmt(&st.cfg.default_language, key, args)) {
        sender.send_message(items::chat(&text));
    }
}

async fn require(sender: &CommandSender, node: &str) -> Result<(), CommandError> {
    if sender.has_permission(node.to_string()).await {
        Ok(())
    } else {
        Err(fail("You do not have permission to do this."))
    }
}

fn help(sender: &CommandSender, admin: bool) {
    let mut keys = vec![
        "help.header",
        "help.open",
        "help.sell",
        "help.search",
        "help.listings",
        "help.collect",
        "help.player",
        "help.history",
    ];
    if admin {
        keys.extend(["help.admin", "help.reload", "help.update"]);
    }
    for k in keys {
        say(sender, k, &[]);
    }
}

impl CommandHandler for Handler {
    async fn handle(
        &self,
        sender: CommandSender,
        server: Server,
        args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        match self.0 {
            Kind::Help => {
                let admin = sender.has_permission(ADMIN.to_string()).await;
                help(&sender, admin);
            }
            Kind::Reload => {
                require(&sender, ADMIN).await?;
                match state::read_settings() {
                    Ok(s) => {
                        let n = s.warnings.len();
                        for w in &s.warnings {
                            tracing::warn!("[PumpkinAH] {w}");
                        }
                        state::with(|st| {
                            st.cfg = s.cfg;
                            st.gui = s.gui;
                            st.lang = s.lang;
                        });
                        economy::forget();
                        crate::plugin::restart_expiry();
                        if n == 0 {
                            say(&sender, "msg.reload.done", &[]);
                        } else {
                            say(&sender, "msg.reload.warnings", &[("count", n.to_string())]);
                        }
                    }
                    Err(e) => say(&sender, "msg.reload.failed", &[("error", e)]),
                }
            }
            Kind::Update => {
                require(&sender, ADMIN).await?;
                match crate::updater::fetch().await {
                    Ok(Some(release)) => {
                        let args = release.args();
                        let new = crate::update::record(Some(release));
                        if new {
                            crate::updater::announce(&server).await;
                        }
                        // The announcement already reached the log and players with the notice
                        // permission; tell the sender only if it did not reach them.
                        let told = new
                            && match sender.as_player() {
                                Some(p) => {
                                    p.has_permission(crate::update::PERMISSION.to_string())
                                        .await
                                }
                                None => true,
                            };
                        if !told {
                            say(&sender, "msg.update.available", &args);
                        }
                    }
                    Ok(None) => say(
                        &sender,
                        "msg.update.none",
                        &[("current", env!("CARGO_PKG_VERSION").to_string())],
                    ),
                    Err(e) => say(&sender, "msg.update.failed", &[("error", e)]),
                }
            }
            Kind::AdminRemove => {
                require(&sender, ADMIN).await?;
                let id = int_arg(&args, "id")
                    .and_then(|v| u64::try_from(v).ok())
                    .ok_or_else(|| fail("Missing id."))?;
                let now = state::now();
                let by = sender
                    .as_player()
                    .map_or_else(|| "console".to_string(), |p| crate::player_id(&p));
                let r = state::with(|st| {
                    let r = st.store.data.cancel(id, &by, true, now);
                    if let Ok(l) = &r {
                        state::save(st);
                        st.store.log(
                            now,
                            "admin_remove",
                            json!({"id": l.id, "by": by, "seller": l.seller, "item": l.item.name}),
                        );
                    }
                    r
                });
                match r {
                    Some(Ok(l)) => say(
                        &sender,
                        "msg.admin.removed",
                        &[("id", id.to_string()), ("seller", l.seller_name)],
                    ),
                    Some(Err(crate::store::CancelError::Busy)) => {
                        say(&sender, "msg.cancel.busy", &[])
                    }
                    _ => say(&sender, "msg.admin.not_found", &[("id", id.to_string())]),
                }
            }
            Kind::AdminExpire => {
                require(&sender, ADMIN).await?;
                let name = text_arg(&args, "player").ok_or_else(|| fail("Missing player."))?;
                let now = state::now();
                let online = server
                    .get_player_by_name(&name)
                    .map(|p| crate::player_id(&p));
                let n = state::with(|st| {
                    let id = online.clone().or_else(|| {
                        st.store
                            .data
                            .listings
                            .values()
                            .find(|l| l.seller_name.eq_ignore_ascii_case(&name))
                            .map(|l| l.seller.clone())
                    })?;
                    let gone = st.store.data.expire_seller(&id, now);
                    if !gone.is_empty() {
                        state::save(st);
                        st.store.log(
                            now,
                            "admin_expire",
                            json!({"seller": id, "count": gone.len()}),
                        );
                    }
                    Some(gone.len())
                })
                .flatten();
                match n {
                    Some(n) => say(
                        &sender,
                        "msg.admin.expired",
                        &[("count", n.to_string()), ("player", name)],
                    ),
                    None => say(&sender, "msg.admin.unknown_player", &[("player", name)]),
                }
            }
            kind => {
                let Some(player) = sender.as_player() else {
                    say(&sender, "msg.players_only", &[]);
                    return Ok(0);
                };
                match kind {
                    Kind::Open => gui::open(&player, View::main()).await,
                    Kind::Search => {
                        let query = text_arg(&args, "text")
                            .unwrap_or_default()
                            .trim()
                            .to_lowercase();
                        let filter = Filter {
                            search: if query.is_empty() {
                                None
                            } else {
                                Some(query.clone())
                            },
                            ..Filter::default()
                        };
                        let any = state::with(|st| {
                            st.store.data.listings.values().any(|l| filter.matches(l))
                        })
                        .unwrap_or(false);
                        if any {
                            gui::open(&player, View::Main { page: 0, filter }).await;
                        } else {
                            tell(&player, "msg.search.none", &[("query", query)]);
                        }
                    }
                    Kind::Player => {
                        let name =
                            text_arg(&args, "player").ok_or_else(|| fail("Missing player."))?;
                        let online = server
                            .get_player_by_name(&name)
                            .map(|p| crate::player_id(&p));
                        let seller = state::with(|st| {
                            let listings = st.store.data.listings.values();
                            match &online {
                                Some(id) => listings
                                    .clone()
                                    .any(|l| l.seller == *id)
                                    .then(|| id.clone()),
                                None => listings
                                    .clone()
                                    .find(|l| l.seller_name.eq_ignore_ascii_case(&name))
                                    .map(|l| l.seller.clone()),
                            }
                        })
                        .flatten();
                        match seller {
                            Some(id) => {
                                let filter = Filter {
                                    seller: Some(id),
                                    ..Filter::default()
                                };
                                gui::open(&player, View::Main { page: 0, filter }).await;
                            }
                            None => tell(&player, "msg.player.none", &[("player", name)]),
                        }
                    }
                    Kind::History => actions::history(&player).await,
                    Kind::Listings => gui::open(&player, View::MyListings { page: 0 }).await,
                    Kind::Collect => gui::open(&player, View::Collection { page: 0 }).await,
                    Kind::Sell(with_amount) => {
                        require(&sender, SELL).await?;
                        let price =
                            text_arg(&args, "price").ok_or_else(|| fail("Missing price."))?;
                        let amount = if with_amount {
                            int_arg(&args, "amount").and_then(|v| u32::try_from(v).ok())
                        } else {
                            None
                        };
                        actions::sell(&server, &player, &price, amount).await;
                    }
                    _ => {}
                }
            }
        }
        Ok(1)
    }
}

/// Tab completion for `/ah player`: everyone online, then sellers with listings who are not.
struct PlayerNames;

impl CommandSuggestionHandler for PlayerNames {
    async fn suggest(
        &self,
        _sender: CommandSender,
        server: Server,
        request: SuggestionRequest,
    ) -> CommandSuggestions {
        let typed = request.remaining.trim().to_lowercase();
        let mut names: Vec<String> = server
            .get_all_players()
            .iter()
            .map(pumpkin_plugin_api::Player::get_name)
            .collect();
        names.sort_by_key(|n| n.to_lowercase());
        let mut sellers: Vec<String> = state::with(|st| {
            st.store
                .data
                .listings
                .values()
                .map(|l| l.seller_name.clone())
                .collect()
        })
        .unwrap_or_default();
        sellers.sort_by_key(|n| n.to_lowercase());
        for n in sellers {
            if !names.iter().any(|m| m.eq_ignore_ascii_case(&n)) {
                names.push(n);
            }
        }
        CommandSuggestions {
            start: request.start,
            length: request.remaining.len() as u32,
            values: names
                .into_iter()
                .filter(|n| n.to_lowercase().starts_with(&typed))
                .map(|value| CommandSuggestion {
                    value,
                    tooltip: None,
                })
                .collect(),
        }
    }
}

fn lit(name: &str) -> CommandNode {
    CommandNode::literal(name)
}

pub fn build() -> Command {
    let sell = lit("sell").then(
        CommandNode::argument("price", &ArgumentType::String(StringType::SingleWord))
            .execute(Handler(Kind::Sell(false)))
            .then(
                CommandNode::argument("amount", &ArgumentType::Integer((Some(1), Some(99))))
                    .execute(Handler(Kind::Sell(true))),
            ),
    );
    let search = lit("search").then(
        CommandNode::argument("text", &ArgumentType::String(StringType::Greedy))
            .execute(Handler(Kind::Search)),
    );
    let admin = lit("admin")
        .then(
            lit("remove").then(
                CommandNode::argument("id", &ArgumentType::Long((Some(1), None)))
                    .execute(Handler(Kind::AdminRemove)),
            ),
        )
        .then(
            lit("expire").then(
                CommandNode::argument("player", &ArgumentType::String(StringType::SingleWord))
                    .suggest(PlayerNames)
                    .execute(Handler(Kind::AdminExpire)),
            ),
        );

    Command::new(
        &[
            "ah".to_string(),
            "auction".to_string(),
            "auctionhouse".to_string(),
        ],
        "Open the auction house",
    )
    .execute(Handler(Kind::Open))
    .then(sell)
    .then(search)
    .then(
        lit("player").then(
            CommandNode::argument("player", &ArgumentType::String(StringType::SingleWord))
                .suggest(PlayerNames)
                .execute(Handler(Kind::Player)),
        ),
    )
    .then(lit("history").execute(Handler(Kind::History)))
    .then(lit("listings").execute(Handler(Kind::Listings)))
    .then(lit("collect").execute(Handler(Kind::Collect)))
    .then(lit("help").execute(Handler(Kind::Help)))
    .then(lit("reload").execute(Handler(Kind::Reload)))
    .then(lit("update").execute(Handler(Kind::Update)))
    .then(admin)
}
