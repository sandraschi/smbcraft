//! Products and stock when SMBCraft is linked to the embedded StockCraft.
//!
//! StockCraft is then the stock system: SMBCraft adds products and adjusts
//! stock through StockCraft's own store on `stockcraft.db` (its movement
//! ledger, moving-average cost and no-negative-stock rule included), and
//! reads items back in SMBCraft's product shape so the summary, cockpit,
//! exports, assistant and workflows see StockCraft's real stock.
//!
//! - A product's id is its SKU.
//! - StockCraft values stock at cost, not at sales price: linked, a
//!   product's `unit_price_cents` is StockCraft's moving-average unit cost,
//!   and the price given when adding a product is its opening unit cost.
//! - Adding stock books a goods receipt at the current average cost; taking
//!   it away books goods out and fails, with the counts, below zero (SMBCraft
//!   alone clamps at zero instead).
//! - Changes in StockCraft are not undoable from SMBCraft.
//!
//! Unlinked (headless demo, tests) SMBCraft keeps using its own products.

use crate::model::ProductItem;
use crate::{fleet, SmbEngine, SmbError};
use serde_json::{json, Value};
use stockcraft_core::{Item, StockError, Store};

/// Movement reference for stock SMBCraft books.
pub const REFERENCE: &str = "smbcraft";

fn stock_err(e: StockError) -> SmbError {
    match e {
        StockError::NotFound(what) => SmbError::NotFound(format!("product:{what}")),
        other => SmbError::Validation(format!("StockCraft: {other}")),
    }
}

fn product_of(i: &Item) -> ProductItem {
    ProductItem {
        id: i.sku.clone(),
        sku: i.sku.clone(),
        name: i.name.clone(),
        unit_price_cents: i.unit_cost_cents,
        stock_qty: i.qty_on_hand,
    }
}

impl SmbEngine {
    /// StockCraft's store on the linked `stockcraft.db` (created when it is
    /// not there yet, as StockCraft does); `None` when SMBCraft is not linked.
    fn stock_store(&self) -> Option<Result<Store, SmbError>> {
        let links = self.links.as_ref()?;
        let path = fleet::craft_db_path(links.db_dir.as_deref(), "stockcraft", "stockcraft.db");
        Some(Store::open(&path).map_err(stock_err))
    }

    /// The products everything reads: SMBCraft's own, or StockCraft's items
    /// in SMBCraft's shape when linked (price = average unit cost).
    /// Empty when StockCraft cannot be read; [`Self::unreadable_crafts`] says so.
    pub fn products_view(&self) -> Vec<ProductItem> {
        self.read_products().unwrap_or_default()
    }

    pub(crate) fn read_products(&self) -> Result<Vec<ProductItem>, SmbError> {
        let Some(links) = self.links.as_ref() else {
            return Ok(self.ws.products.clone());
        };
        Ok(fleet::stock_items(links.db_dir.as_deref())?
            .unwrap_or_default()
            .into_iter()
            .map(|r| ProductItem {
                id: r.sku.clone(),
                sku: r.sku,
                name: r.name,
                unit_price_cents: r.unit_cost_cents,
                stock_qty: r.qty_on_hand,
            })
            .collect())
    }

    /// A new StockCraft item, with `stock_qty` received at `unit_cost_cents`
    /// as opening stock. `None` when SMBCraft is not linked.
    pub(crate) fn stock_add_product(
        &self,
        sku: &str,
        name: &str,
        unit_cost_cents: i64,
        stock_qty: i64,
    ) -> Option<Result<Value, SmbError>> {
        let store = match self.stock_store()? {
            Ok(s) => s,
            Err(e) => return Some(Err(e)),
        };
        Some((|| {
            if store.get_item(sku).is_ok() {
                return Err(SmbError::Validation(format!(
                    "StockCraft already has SKU {sku}; adjust its stock instead"
                )));
            }
            store
                .upsert_item(sku, name, "", "", "", 0, "1600")
                .map_err(stock_err)?;
            if stock_qty > 0 {
                store
                    .receive(sku, stock_qty, unit_cost_cents, REFERENCE)
                    .map_err(stock_err)?;
            }
            let item = store.get_item(sku).map_err(stock_err)?;
            Ok(json!({ "product": product_of(&item), "in": "stockcraft" }))
        })())
    }

    /// Goods in (`delta_qty` > 0, at the current average cost) or goods out
    /// (< 0, refused below zero) for a StockCraft SKU. `None` when SMBCraft
    /// is not linked.
    pub(crate) fn stock_adjust(
        &self,
        sku: &str,
        delta_qty: i64,
    ) -> Option<Result<Value, SmbError>> {
        let store = match self.stock_store()? {
            Ok(s) => s,
            Err(e) => return Some(Err(e)),
        };
        Some((|| {
            let item = store.get_item(sku).map_err(stock_err)?;
            if delta_qty > 0 {
                store
                    .receive(sku, delta_qty, item.unit_cost_cents, REFERENCE)
                    .map_err(stock_err)?;
            } else if delta_qty < 0 {
                store.issue(sku, -delta_qty, REFERENCE).map_err(stock_err)?;
            }
            let item = store.get_item(sku).map_err(stock_err)?;
            Ok(json!({ "product": product_of(&item), "in": "stockcraft" }))
        })())
    }
}
