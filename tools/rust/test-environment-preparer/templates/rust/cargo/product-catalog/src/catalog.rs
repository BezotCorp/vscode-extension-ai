use crate::{CatalogError, Product, ProductStatus};

#[derive(Default)]
pub struct Catalog {
    products: Vec<Product>,
}

impl Catalog {
    pub fn insert(&mut self, product: Product) -> Result<(), CatalogError> {
        if self.find(&product.id).is_some() {
            return Err(CatalogError::DuplicateProduct);
        }

        self.products.push(product);

        Ok(())
    }

    pub fn find(&self, id: &str) -> Option<&Product> {
        self.products.iter().find(|product| product.id == id)
    }

    pub fn reserve(&mut self, id: &str, quantity: u32) -> Result<u64, CatalogError> {
        let product = self
            .products
            .iter_mut()
            .find(|product| product.id == id)
            .ok_or(CatalogError::UnknownProduct)?;

        product.reserve(quantity)
    }

    pub fn available(&self) -> Vec<&Product> {
        self.products
            .iter()
            .filter(|product| product.status() == ProductStatus::Available)
            .collect()
    }
}
