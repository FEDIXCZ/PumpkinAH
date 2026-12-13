//! Money through PVault or basics, whichever the config picks and the server has.

use pumpkin_plugin_api::{ipc, uuid::Uuid};
use pvault_ipc::{Economy, account};

use crate::{config::EconomyChoice, ids, money, state};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Backend {
    PVault,
    Basics,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Currency {
    pub backend: Backend,
    pub digits: u32,
    pub symbol: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EcoError {
    /// No economy answered.
    Unavailable,
    Insufficient {
        balance: i64,
    },
    Other(String),
}

/// Who pays or gets paid: PVault knows players by UUID, basics by name.
#[derive(Debug, Clone)]
pub struct Account {
    pub id: String,
    pub name: String,
}

const BASICS: &str = "basics";

async fn try_pvault() -> Option<Currency> {
    let info = Economy::currency().await.ok()?;
    Some(Currency {
        backend: Backend::PVault,
        digits: info.fraction_digits,
        symbol: info.symbol,
    })
}

async fn basics_call(kind: &str, player: &str, amount: f64) -> Result<serde_json::Value, EcoError> {
    let msg = serde_json::json!({ "kind": kind, "player": player, "amount": amount });
    let bytes = serde_json::to_vec(&msg).map_err(|e| EcoError::Other(e.to_string()))?;
    match ipc::send_ipc_message(BASICS.to_string(), bytes).await {
        Ok(Ok(answer)) => {
            serde_json::from_slice(&answer).map_err(|e| EcoError::Other(e.to_string()))
        }
        // basics answers "unknown player" as an error string
        Ok(Err(e)) if e == "busy" || e == "not loaded" => Err(EcoError::Unavailable),
        Ok(Err(e)) => Err(EcoError::Other(e)),
        Err(_) => Err(EcoError::Unavailable),
    }
}

async fn try_basics(digits: u32, symbol: &str) -> Option<Currency> {
    // Any answer, even "unknown player", means basics is there.
    match basics_call("balance", "", 0.0).await {
        Err(EcoError::Unavailable) => None,
        _ => Some(Currency {
            backend: Backend::Basics,
            digits,
            symbol: symbol.to_string(),
        }),
    }
}

/// The economy to use, found again whenever none was found before (plugins may load after us).
pub async fn currency() -> Option<Currency> {
    let (choice, digits, symbol, known) = state::with(|st| {
        (
            st.cfg.economy,
            st.cfg.basics_fraction_digits,
            st.cfg.basics_currency_symbol.clone(),
            st.currency.clone(),
        )
    })?;
    if known.is_some() {
        return known;
    }
    let found = match choice {
        EconomyChoice::Pvault => try_pvault().await,
        EconomyChoice::Basics => try_basics(digits, &symbol).await,
        EconomyChoice::Auto => match try_pvault().await {
            Some(c) => Some(c),
            None => try_basics(digits, &symbol).await,
        },
    };
    if let Some(c) = &found {
        tracing::info!("[PumpkinAH] Using {:?} for money.", c.backend);
        state::with(|st| st.currency = Some(c.clone()));
    }
    found
}

/// Forgets the economy so the next call looks again (after reload or an unreachable economy).
pub fn forget() {
    state::with(|st| st.currency = None);
}

fn pvault_account(id: &str) -> Result<pvault_proto::AccountId, EcoError> {
    let (high, low) =
        ids::parse_uuid(id).ok_or_else(|| EcoError::Other(format!("bad player id {id}")))?;
    Ok(account::player(&Uuid { high, low }))
}

fn pvault_error(e: &pvault_ipc::Error) -> EcoError {
    match e {
        pvault_ipc::Error::Unreachable => EcoError::Unavailable,
        pvault_ipc::Error::Failed { balance, .. } if e.is_insufficient_funds() => {
            EcoError::Insufficient { balance: *balance }
        }
        other => EcoError::Other(other.to_string()),
    }
}

fn basics_result(v: &serde_json::Value, c: &Currency) -> Result<i64, EcoError> {
    let balance = v
        .get("balance")
        .and_then(serde_json::Value::as_f64)
        .map_or(0, |b| money::from_major(b, c.digits));
    match v.get("ok").and_then(serde_json::Value::as_bool) {
        Some(true) => Ok(balance),
        Some(false) => match v.get("error").and_then(serde_json::Value::as_str) {
            Some("not enough money") => Err(EcoError::Insufficient { balance }),
            Some(e) => Err(EcoError::Other(e.to_string())),
            None => Err(EcoError::Other("refused".into())),
        },
        None => Err(EcoError::Other("unexpected answer".into())),
    }
}

fn unreachable_resets<T>(r: Result<T, EcoError>) -> Result<T, EcoError> {
    if matches!(r, Err(EcoError::Unavailable)) {
        forget();
    }
    r
}

pub async fn balance(c: &Currency, who: &Account) -> Result<i64, EcoError> {
    unreachable_resets(match c.backend {
        Backend::PVault => Economy::balance(&pvault_account(&who.id)?)
            .await
            .map_err(|e| pvault_error(&e)),
        Backend::Basics => basics_result(&basics_call("balance", &who.name, 0.0).await?, c),
    })
}

pub async fn withdraw(
    c: &Currency,
    who: &Account,
    amount: i64,
    reason: &str,
) -> Result<(), EcoError> {
    if amount <= 0 {
        return Ok(());
    }
    unreachable_resets(match c.backend {
        Backend::PVault => Economy::withdraw(&pvault_account(&who.id)?, amount, reason)
            .await
            .map(|_| ())
            .map_err(|e| pvault_error(&e)),
        Backend::Basics => basics_result(
            &basics_call("withdraw", &who.name, money::to_major(amount, c.digits)).await?,
            c,
        )
        .map(|_| ()),
    })
}

pub async fn deposit(
    c: &Currency,
    who: &Account,
    amount: i64,
    reason: &str,
) -> Result<(), EcoError> {
    if amount <= 0 {
        return Ok(());
    }
    unreachable_resets(match c.backend {
        Backend::PVault => Economy::deposit(&pvault_account(&who.id)?, amount, reason)
            .await
            .map(|_| ())
            .map_err(|e| pvault_error(&e)),
        Backend::Basics => basics_result(
            &basics_call("deposit", &who.name, money::to_major(amount, c.digits)).await?,
            c,
        )
        .map(|_| ()),
    })
}

/// A price as players see it, e.g. `$12.50`.
pub fn format(c: &Currency, format: &str, amount: i64) -> String {
    format
        .replace("{symbol}", &c.symbol)
        .replace("{amount}", &money::format(amount, c.digits))
}
