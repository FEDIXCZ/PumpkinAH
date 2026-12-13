//! Listings, collection boxes and money owed to sellers, saved to `listings.json`.
//!
//! Everything here is synchronous and holds no host resources, so callers take the lock, change
//! the data, save and let go before they await anything. A listing that is being bought is
//! *reserved* in memory: nobody else can buy, cancel or expire it until the purchase either
//! completes or is released. Reservations are never saved, so a restart frees them.

use std::{
    collections::BTreeMap,
    fs,
    io::Write as _,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use crate::nbt::Tree;

pub const DATA_FILE: &str = "listings.json";
pub const LOG_FILE: &str = "ah.log.jsonl";
const LOG_ROTATE_BYTES: u64 = 5 * 1024 * 1024;

/// A player's UUID in its usual hyphenated form.
pub type PlayerId = String;

/// An item taken out of the game, with everything needed to put it back.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StoredItem {
    /// Registry key, e.g. `minecraft:diamond_sword`.
    pub id: String,
    pub count: u8,
    /// Plain text name shown in messages and used by search.
    pub name: String,
    pub nbt: Tree,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Listing {
    pub id: u64,
    pub seller: PlayerId,
    pub seller_name: String,
    pub item: StoredItem,
    /// Minor units of the economy, see `money`.
    pub price: i64,
    pub created: u64,
    pub expires: u64,
    #[serde(skip)]
    pub reserved_by: Option<PlayerId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CollectReason {
    /// Nobody bought it in time.
    Expired,
    /// The seller took it down.
    Cancelled,
    /// An admin took it down.
    Removed,
    /// Bought, waiting for room in the buyer's inventory.
    Purchased,
    /// Given back after something went wrong.
    Returned,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CollectEntry {
    pub id: u64,
    pub item: StoredItem,
    pub reason: CollectReason,
    pub at: u64,
}

/// Money a seller earned but could not be paid yet (economy down, or it refused the deposit).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Payout {
    pub listing: u64,
    pub amount: i64,
    pub at: u64,
}

/// A sale the seller has not been told about yet.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SaleNotice {
    pub item: String,
    pub count: u8,
    pub buyer: String,
    /// What the seller got, after tax.
    pub earned: i64,
    pub at: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Data {
    pub next_id: u64,
    pub listings: BTreeMap<u64, Listing>,
    pub collection: BTreeMap<PlayerId, Vec<CollectEntry>>,
    pub payouts: BTreeMap<PlayerId, Vec<Payout>>,
    pub notices: BTreeMap<PlayerId, Vec<SaleNotice>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReserveError {
    /// Sold, cancelled or expired.
    Gone,
    Own,
    /// Someone else is buying it right now.
    Busy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CancelError {
    Gone,
    NotOwner,
    Busy,
}

impl Data {
    fn next(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }

    pub fn add_listing(
        &mut self,
        seller: &str,
        seller_name: &str,
        item: StoredItem,
        price: i64,
        now: u64,
        duration_secs: u64,
    ) -> u64 {
        let id = self.next();
        self.listings.insert(
            id,
            Listing {
                id,
                seller: seller.to_string(),
                seller_name: seller_name.to_string(),
                item,
                price,
                created: now,
                expires: now.saturating_add(duration_secs),
                reserved_by: None,
            },
        );
        id
    }

    pub fn active_count(&self, seller: &str) -> usize {
        self.listings
            .values()
            .filter(|l| l.seller == seller)
            .count()
    }

    /// Holds the listing for `buyer` and returns a copy of it.
    pub fn reserve(&mut self, id: u64, buyer: &str, now: u64) -> Result<Listing, ReserveError> {
        let l = self.listings.get_mut(&id).ok_or(ReserveError::Gone)?;
        if l.seller == buyer {
            return Err(ReserveError::Own);
        }
        if l.reserved_by.is_some() {
            return Err(ReserveError::Busy);
        }
        if l.expires <= now {
            return Err(ReserveError::Gone);
        }
        l.reserved_by = Some(buyer.to_string());
        Ok(l.clone())
    }

    pub fn release(&mut self, id: u64) {
        if let Some(l) = self.listings.get_mut(&id) {
            l.reserved_by = None;
        }
    }

    /// Finishes a purchase that `buyer` reserved: the listing is gone and the item waits in the
    /// buyer's collection box until it is handed over.
    pub fn complete_sale(&mut self, id: u64, buyer: &str, now: u64) -> Option<(Listing, u64)> {
        match self.listings.get(&id) {
            Some(l) if l.reserved_by.as_deref() == Some(buyer) => {}
            _ => return None,
        }
        let listing = self.listings.remove(&id)?;
        let entry =
            self.push_collection(buyer, listing.item.clone(), CollectReason::Purchased, now);
        Some((listing, entry))
    }

    /// Takes a listing down and puts the item into the seller's collection box. `admin` may take
    /// down anyone's listing.
    pub fn cancel(
        &mut self,
        id: u64,
        by: &str,
        admin: bool,
        now: u64,
    ) -> Result<Listing, CancelError> {
        let l = self.listings.get(&id).ok_or(CancelError::Gone)?;
        if !admin && l.seller != by {
            return Err(CancelError::NotOwner);
        }
        if l.reserved_by.is_some() {
            return Err(CancelError::Busy);
        }
        let listing = self.listings.remove(&id).ok_or(CancelError::Gone)?;
        let reason = if admin && listing.seller != by {
            CollectReason::Removed
        } else {
            CollectReason::Cancelled
        };
        self.push_collection(&listing.seller.clone(), listing.item.clone(), reason, now);
        Ok(listing)
    }

    /// Moves every listing past its time into its seller's collection box.
    pub fn expire(&mut self, now: u64) -> Vec<Listing> {
        let due: Vec<u64> = self
            .listings
            .values()
            .filter(|l| l.expires <= now && l.reserved_by.is_none())
            .map(|l| l.id)
            .collect();
        let mut out = Vec::new();
        for id in due {
            if let Some(l) = self.listings.remove(&id) {
                self.push_collection(
                    &l.seller.clone(),
                    l.item.clone(),
                    CollectReason::Expired,
                    now,
                );
                out.push(l);
            }
        }
        out
    }

    /// Takes every listing of `seller` down (admin expire). Reserved ones stay.
    pub fn expire_seller(&mut self, seller: &str, now: u64) -> Vec<Listing> {
        let ids: Vec<u64> = self
            .listings
            .values()
            .filter(|l| l.seller == seller && l.reserved_by.is_none())
            .map(|l| l.id)
            .collect();
        let mut out = Vec::new();
        for id in ids {
            if let Some(l) = self.listings.remove(&id) {
                self.push_collection(seller, l.item.clone(), CollectReason::Removed, now);
                out.push(l);
            }
        }
        out
    }

    pub fn push_collection(
        &mut self,
        player: &str,
        item: StoredItem,
        reason: CollectReason,
        now: u64,
    ) -> u64 {
        let id = self.next();
        self.collection
            .entry(player.to_string())
            .or_default()
            .push(CollectEntry {
                id,
                item,
                reason,
                at: now,
            });
        id
    }

    pub fn collection_of(&self, player: &str) -> &[CollectEntry] {
        self.collection.get(player).map_or(&[], Vec::as_slice)
    }

    /// Removes one entry from a player's collection box so it can be handed over.
    pub fn take_collection(&mut self, player: &str, entry: u64) -> Option<CollectEntry> {
        let list = self.collection.get_mut(player)?;
        let pos = list.iter().position(|e| e.id == entry)?;
        let e = list.remove(pos);
        if list.is_empty() {
            self.collection.remove(player);
        }
        Some(e)
    }

    /// Puts an entry back, e.g. when the inventory was full after all.
    pub fn restore_collection(&mut self, player: &str, entry: CollectEntry) {
        let list = self.collection.entry(player.to_string()).or_default();
        list.push(entry);
        list.sort_by_key(|e| e.id);
    }

    pub fn add_payout(&mut self, seller: &str, payout: Payout) {
        self.payouts
            .entry(seller.to_string())
            .or_default()
            .push(payout);
    }

    pub fn take_payouts(&mut self, seller: &str) -> Vec<Payout> {
        self.payouts.remove(seller).unwrap_or_default()
    }

    pub fn add_notice(&mut self, seller: &str, notice: SaleNotice) {
        let list = self.notices.entry(seller.to_string()).or_default();
        list.push(notice);
        // A seller who never logs in again should not grow the file forever.
        if list.len() > 100 {
            let cut = list.len() - 100;
            list.drain(..cut);
        }
    }

    pub fn take_notices(&mut self, seller: &str) -> Vec<SaleNotice> {
        self.notices.remove(seller).unwrap_or_default()
    }
}

/// The data plus where it lives on disk.
pub struct Store {
    pub data: Data,
    dir: PathBuf,
}

impl Store {
    /// Loads `listings.json` from `dir`. A missing file is an empty store; a broken one is kept
    /// aside as `listings.json.broken-<time>` so nothing is overwritten.
    pub fn load(dir: &Path, now: u64) -> (Self, Option<String>) {
        let path = dir.join(DATA_FILE);
        let mut warning = None;
        let data = match fs::read_to_string(&path) {
            Ok(text) => match serde_json::from_str::<Data>(&text) {
                Ok(mut d) => {
                    let bad: Vec<u64> = d
                        .listings
                        .values()
                        .filter(|l| l.item.nbt.validate().is_err())
                        .map(|l| l.id)
                        .collect();
                    if !bad.is_empty() {
                        warning = Some(format!(
                            "{} listing(s) with broken item data were skipped: {bad:?}",
                            bad.len()
                        ));
                        for id in bad {
                            d.listings.remove(&id);
                        }
                    }
                    let max = d
                        .listings
                        .keys()
                        .copied()
                        .chain(d.collection.values().flatten().map(|e| e.id))
                        .max()
                        .unwrap_or(0);
                    d.next_id = d.next_id.max(max);
                    d
                }
                Err(e) => {
                    let aside = dir.join(format!("{DATA_FILE}.broken-{now}"));
                    let _ = fs::rename(&path, &aside);
                    warning = Some(format!(
                        "{DATA_FILE} could not be read ({e}); moved to {} and starting empty",
                        aside.display()
                    ));
                    Data::default()
                }
            },
            Err(_) => Data::default(),
        };
        (
            Self {
                data,
                dir: dir.to_path_buf(),
            },
            warning,
        )
    }

    /// Writes the whole store through a temporary file, so a crash leaves either the old or the
    /// new file, never half of one.
    pub fn save(&self) -> std::io::Result<()> {
        let path = self.dir.join(DATA_FILE);
        let tmp = self.dir.join(format!("{DATA_FILE}.tmp"));
        let text = serde_json::to_string(&self.data).map_err(std::io::Error::other)?;
        fs::write(&tmp, text)?;
        fs::rename(&tmp, &path)
    }

    /// Appends one line to the audit log, rotating it at 5 MB.
    pub fn log(&self, now: u64, event: &str, fields: serde_json::Value) {
        let path = self.dir.join(LOG_FILE);
        if fs::metadata(&path).map(|m| m.len()).unwrap_or(0) > LOG_ROTATE_BYTES {
            let _ = fs::rename(&path, self.dir.join(format!("{LOG_FILE}.1")));
        }
        let mut line = serde_json::json!({ "at": now, "event": event });
        if let (Some(obj), serde_json::Value::Object(extra)) = (line.as_object_mut(), fields) {
            obj.extend(extra);
        }
        if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(&path) {
            let _ = writeln!(f, "{line}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nbt::Tag;

    fn item(id: &str) -> StoredItem {
        StoredItem {
            id: id.into(),
            count: 1,
            name: id.into(),
            nbt: Tree {
                root: 0,
                tags: vec![Tag::String(id.into())],
            },
        }
    }

    #[test]
    fn listing_lifecycle_purchase() {
        let mut d = Data::default();
        let id = d.add_listing("a", "Alice", item("minecraft:diamond"), 100, 10, 60);
        assert_eq!(d.active_count("a"), 1);
        assert_eq!(d.reserve(id, "a", 11), Err(ReserveError::Own));
        let l = d.reserve(id, "b", 11).unwrap();
        assert_eq!(l.price, 100);
        assert_eq!(d.reserve(id, "c", 11), Err(ReserveError::Busy));
        assert_eq!(d.cancel(id, "a", false, 11), Err(CancelError::Busy));
        assert!(d.expire(1000).is_empty(), "reserved listings never expire");
        assert!(
            d.complete_sale(id, "c", 12).is_none(),
            "only the reserver completes"
        );
        let (sold, entry) = d.complete_sale(id, "b", 12).unwrap();
        assert_eq!(sold.id, id);
        assert!(d.listings.is_empty());
        assert_eq!(d.collection_of("b")[0].id, entry);
        assert_eq!(d.collection_of("b")[0].reason, CollectReason::Purchased);
        assert_eq!(d.reserve(id, "c", 13), Err(ReserveError::Gone));
    }

    #[test]
    fn release_frees_listing() {
        let mut d = Data::default();
        let id = d.add_listing("a", "Alice", item("x"), 1, 0, 60);
        d.reserve(id, "b", 1).unwrap();
        d.release(id);
        assert!(d.reserve(id, "c", 1).is_ok());
    }

    #[test]
    fn expired_listing_cannot_be_bought_and_moves_to_collection() {
        let mut d = Data::default();
        let id = d.add_listing("a", "Alice", item("x"), 1, 0, 60);
        assert_eq!(d.reserve(id, "b", 60), Err(ReserveError::Gone));
        let gone = d.expire(60);
        assert_eq!(gone.len(), 1);
        assert_eq!(d.collection_of("a")[0].reason, CollectReason::Expired);
    }

    #[test]
    fn cancel_rules() {
        let mut d = Data::default();
        let id = d.add_listing("a", "Alice", item("x"), 1, 0, 60);
        assert_eq!(d.cancel(id, "b", false, 1), Err(CancelError::NotOwner));
        let l = d.cancel(id, "admin", true, 1).unwrap();
        assert_eq!(l.id, id);
        assert_eq!(d.collection_of("a")[0].reason, CollectReason::Removed);
        assert_eq!(d.cancel(id, "a", false, 1), Err(CancelError::Gone));
        let id2 = d.add_listing("a", "Alice", item("y"), 1, 0, 60);
        d.cancel(id2, "a", false, 1).unwrap();
        assert_eq!(d.collection_of("a")[1].reason, CollectReason::Cancelled);
    }

    #[test]
    fn collection_take_and_restore() {
        let mut d = Data::default();
        let e1 = d.push_collection("p", item("x"), CollectReason::Expired, 0);
        let e2 = d.push_collection("p", item("y"), CollectReason::Expired, 0);
        let taken = d.take_collection("p", e1).unwrap();
        assert_eq!(d.collection_of("p").len(), 1);
        assert!(d.take_collection("p", e1).is_none());
        d.restore_collection("p", taken);
        let ids: Vec<u64> = d.collection_of("p").iter().map(|e| e.id).collect();
        assert_eq!(ids, vec![e1, e2]);
    }

    #[test]
    fn expire_seller_skips_reserved() {
        let mut d = Data::default();
        let a = d.add_listing("s", "S", item("x"), 1, 0, 60);
        let _b = d.add_listing("s", "S", item("y"), 1, 0, 60);
        d.reserve(a, "buyer", 1).unwrap();
        assert_eq!(d.expire_seller("s", 2).len(), 1);
        assert_eq!(d.active_count("s"), 1);
    }

    #[test]
    fn notices_are_capped() {
        let mut d = Data::default();
        for i in 0..150 {
            d.add_notice(
                "s",
                SaleNotice {
                    item: "x".into(),
                    count: 1,
                    buyer: "b".into(),
                    earned: i,
                    at: 0,
                },
            );
        }
        let n = d.take_notices("s");
        assert_eq!(n.len(), 100);
        assert_eq!(n[0].earned, 50);
        assert!(d.take_notices("s").is_empty());
    }

    #[test]
    fn save_load_round_trip_drops_reservations() {
        let dir = std::env::temp_dir().join(format!("pumpkinah-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let (mut s, w) = Store::load(&dir, 0);
        assert!(w.is_none());
        let id = s.data.add_listing("a", "Alice", item("x"), 5, 0, 60);
        s.data.reserve(id, "b", 1).unwrap();
        s.data.add_payout(
            "a",
            Payout {
                listing: id,
                amount: 5,
                at: 1,
            },
        );
        s.save().unwrap();
        s.log(1, "test", serde_json::json!({"id": id}));
        let (s2, w) = Store::load(&dir, 0);
        assert!(w.is_none());
        assert_eq!(s2.data.listings[&id].reserved_by, None);
        assert_eq!(s2.data.payouts["a"][0].amount, 5);
        assert!(s2.data.next_id >= id);
        let log = fs::read_to_string(dir.join(LOG_FILE)).unwrap();
        assert!(log.contains("\"event\":\"test\""));

        fs::write(dir.join(DATA_FILE), "{not json").unwrap();
        let (s3, w) = Store::load(&dir, 7);
        assert!(w.unwrap().contains("could not be read"));
        assert!(s3.data.listings.is_empty());
        assert!(dir.join(format!("{DATA_FILE}.broken-7")).exists());
        let _ = fs::remove_dir_all(&dir);
    }
}
