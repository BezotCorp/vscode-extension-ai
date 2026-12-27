#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CatalogError {
    DuplicateProduct,
    UnknownProduct,
    InsufficientStock,
    DiscontinuedProduct,
}
