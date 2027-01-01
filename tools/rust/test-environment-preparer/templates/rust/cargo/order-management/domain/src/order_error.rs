#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OrderError {
    EmptyOrder,
    InvalidQuantity,
    InvalidStatus,
    DuplicateOrder,
    UnknownOrder,
    TotalOverflow,
}
