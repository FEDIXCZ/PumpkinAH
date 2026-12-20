//! Plugin entry point.

use pumpkin_plugin_api::{
    Context, Plugin, PluginMetadata, Result,
    host::permission::{Permission, PermissionDefault, PermissionLevel},
    permissions::{FS_READ_DATA, FS_WRITE_DATA, HTTP_OUTBOUND},
    register_plugin, scheduler,
};

use crate::{actions, commands, events, state, update, updater};

struct PumpkinAh;

/// (Re)starts the expiry task with the configured period.
pub fn restart_expiry() {
    let Some((old, secs)) = state::with(|st| (st.expiry_task.take(), st.cfg.expiry_check_seconds))
    else {
        return;
    };
    if let Some(id) = old {
        scheduler::cancel_task(id);
    }
    let ticks = u64::from(secs) * 20;
    let id = scheduler::schedule_repeating_task(ticks, ticks, actions::expiry_pump);
    state::with(|st| st.expiry_task = Some(id));
}

fn permission(node: &str, description: &str, default: PermissionDefault) -> Permission {
    Permission {
        node: node.into(),
        description: description.into(),
        default,
        children: Vec::new(),
    }
}

impl Plugin for PumpkinAh {
    fn new() -> Self {
        Self
    }

    fn metadata(&self) -> PluginMetadata {
        PluginMetadata {
            name: "PumpkinAH".into(),
            version: env!("CARGO_PKG_VERSION").into(),
            authors: vec!["FEDIX".into()],
            description:
                "Auction house: sell and buy items in a configurable GUI (PVault or basics economy)"
                    .into(),
            dependencies: Vec::new(),
            permissions: vec![
                FS_READ_DATA.into(),
                FS_WRITE_DATA.into(),
                HTTP_OUTBOUND.into(),
            ],
        }
    }

    async fn on_load(&self, context: Context) -> Result<()> {
        state::init();

        context.register_permission(&permission(
            commands::USE,
            "Open the auction house",
            PermissionDefault::Allow,
        ))?;
        context.register_permission(&permission(
            commands::SELL,
            "List items in the auction house",
            PermissionDefault::Allow,
        ))?;
        context.register_permission(&permission(
            commands::ADMIN,
            "Remove listings and reload the auction house",
            PermissionDefault::Op(PermissionLevel::Three),
        ))?;
        context.register_permission(&permission(
            update::PERMISSION,
            "Get a notice when a new PumpkinAH version is out",
            PermissionDefault::Op(PermissionLevel::Three),
        ))?;
        let limits: Vec<String> =
            state::with(|st| st.cfg.listing_limits.keys().cloned().collect()).unwrap_or_default();
        for node in limits {
            if let Err(e) = context.register_permission(&permission(
                &node,
                "Raises the listing limit",
                PermissionDefault::Deny,
            )) {
                tracing::warn!("[PumpkinAH] Could not register {node}: {e}");
            }
        }

        context
            .register_command(commands::build(), commands::USE.into())
            .await;
        events::register(&context);
        restart_expiry();
        scheduler::schedule_repeating_task(
            updater::FIRST_DELAY_TICKS,
            updater::PERIOD_TICKS,
            updater::check,
        );
        Ok(())
    }

    async fn on_unload(&self, _context: Context) -> Result<()> {
        if let Some(st) = state::shutdown() {
            if let Some(id) = st.expiry_task {
                scheduler::cancel_task(id);
            }
            if let Err(e) = st.store.save() {
                tracing::error!("[PumpkinAH] Could not save listings on unload: {e}");
            }
        }
        Ok(())
    }
}

register_plugin!(PumpkinAh);
