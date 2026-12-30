use product_catalog::{Catalog, CatalogError, Product, ProductStatus};

#[test]
fn reserves_available_stock() {
    let mut catalog = Catalog::default();

    catalog
        .insert(Product {
            id: String::from("keyboard"),
            name: String::from("Mechanical keyboard"),
            price_cents: 8900,
            stock: 3,
            discontinued: false,
        })
        .unwrap();

    assert_eq!(catalog.reserve("keyboard", 2), Ok(17800));

    assert_eq!(
        catalog.reserve("keyboard", 2),
        Err(CatalogError::InsufficientStock),
    );

    assert_eq!(catalog.reserve("keyboard", 1), Ok(8900));

    assert_eq!(
        catalog.find("keyboard").unwrap().status(),
        ProductStatus::OutOfStock,
    );
}
