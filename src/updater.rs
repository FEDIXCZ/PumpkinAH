//! Update check glue (wasm only): asks GitHub after load and once a day, logs a newer release and
//! tells players with `PumpkinAH:update` (default operators), now and when they join.

use pumpkin_plugin_api::{Player, Server};

use crate::{
    actions::tell,
    http, state,
    update::{self, API_HOST, LATEST_PATH, PERMISSION},
};

/// First check about 10 seconds after load, then once a day (in ticks).
pub const FIRST_DELAY_TICKS: u64 = 200;
pub const PERIOD_TICKS: u64 = 20 * 60 * 60 * 24;

/// Asks GitHub for the latest release. `Ok(None)`: this version is current (or nothing is
/// published yet).
pub async fn fetch() -> Result<Option<update::Release>, String> {
    let agent = concat!("PumpkinAH/", env!("CARGO_PKG_VERSION"));
    let (status, body) = http::get(
        API_HOST,
        LATEST_PATH,
        &[
            ("user-agent", agent),
            ("accept", "application/vnd.github+json"),
        ],
    )
    .await?;
    match status {
        200 => Ok(update::newer_release(
            &String::from_utf8_lossy(&body),
            env!("CARGO_PKG_VERSION"),
        )),
        404 => Ok(None),
        other => Err(format!("HTTP {other}")),
    }
}

/// The scheduled check. Failures (rate limit, no network, no `http.outbound`) are retried
/// with the next run.
pub async fn check(server: Server) {
    if !state::with(|st| st.cfg.update_check).unwrap_or(false) {
        return;
    }
    let found = match fetch().await {
        Ok(found) => found,
        Err(e) => {
            tracing::debug!("[PumpkinAH] update check failed: {e}");
            return;
        }
    };
    if update::record(found) {
        announce(&server).await;
    }
}

/// Logs the known newer release and tells online players with the permission.
pub async fn announce(server: &Server) {
    let Some(release) = update::latest() else {
        return;
    };
    let args = release.args();
    if let Some(line) = state::with(|st| {
        st.lang
            .fmt(&st.cfg.default_language, "msg.update.available", &args)
    }) {
        tracing::info!("[PumpkinAH] {}", strip_colors(&line));
    }
    for player in server.get_all_players() {
        notify(&player).await;
    }
}

/// Tells one player about the known newer release, if they have the permission.
pub async fn notify(player: &Player) {
    let Some(release) = update::latest() else {
        return;
    };
    if player.has_permission(PERMISSION.to_string()).await {
        tell(player, "msg.update.available", &release.args());
    }
}

/// `&a` style colour codes out, for the console.
fn strip_colors(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        let code = chars
            .peek()
            .is_some_and(|n| n.is_ascii_hexdigit() || "klmnorKLMNOR".contains(*n));
        if (c == '&' || c == '§') && code {
            chars.next();
        } else {
            out.push(c);
        }
    }
    out
}
