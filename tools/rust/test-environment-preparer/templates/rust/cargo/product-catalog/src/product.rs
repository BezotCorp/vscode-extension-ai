use crate::{CatalogError, ProductStatus};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Product {
    pub id: String,
    pub name: String,
    pub price_cents: u32,
    pub stock: u32,
    pub discontinued: bool,
}

impl Product {
    pub fn status(&self) -> ProductStatus {
        if self.discontinued {
            ProductStatus::Discontinued
        } else if self.stock == 0 {
            ProductStatus::OutOfStock
        } else {
            ProductStatus::Available
        }
    }

    pub fn reserve(&mut self, quantity: u32) -> Result<u64, CatalogError> {
        if self.discontinued {
            return Err(CatalogError::DiscontinuedProduct);
        }

        if quantity > self.stock {
            return Err(CatalogError::InsufficientStock);
        }

        self.stock -= quantity;

        Ok(u64::from(self.price_cents) * u64::from(quantity))
    }
}
