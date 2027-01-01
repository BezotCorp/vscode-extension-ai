use crate::OrderError;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OrderLine {
    pub product_id: String,
    pub quantity: u32,
    pub unit_price_cents: u32,
}

impl OrderLine {
    pub fn total_cents(&self) -> Result<u64, OrderError> {
        if self.quantity == 0 {
            return Err(OrderError::InvalidQuantity);
        }

        Ok(u64::from(self.quantity) * u64::from(self.unit_price_cents))
    }
}
