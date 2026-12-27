#[derive(Debug, PartialEq, Eq)]
pub(crate) enum InventoryError {
    InsufficientStock,
    QuantityOverflow,
}
