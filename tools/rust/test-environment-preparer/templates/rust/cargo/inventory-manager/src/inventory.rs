use std::collections::BTreeMap;

use crate::{inventory_error::InventoryError, stock_operation::StockOperation};

#[derive(Default)]
pub(crate) struct Inventory {
    entries: BTreeMap<String, u32>,
}

impl Inventory {
    pub(crate) fn apply(
        &mut self,
        name: &str,
        operation: StockOperation,
    ) -> Result<(), InventoryError> {
        let current = self.entries.get(name).copied().unwrap_or_default();

        let quantity = match operation {
            StockOperation::Receive(quantity) => current
                .checked_add(quantity)
                .ok_or(InventoryError::QuantityOverflow)?,
            StockOperation::Dispatch(quantity) => current
                .checked_sub(quantity)
                .ok_or(InventoryError::InsufficientStock)?,
        };

        self.entries.insert(name.to_owned(), quantity);

        Ok(())
    }

    pub(crate) fn entries(&self) -> &BTreeMap<String, u32> {
        &self.entries
    }
}
