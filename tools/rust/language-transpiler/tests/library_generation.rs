mod common;

use crate::common::TestEnvironment;

#[test]
fn generates_product_catalog() {
    let environment = TestEnvironment::prepare(&["rust", "cargo", "library"]);

    environment.configure(&[(".", "generated")]);
    environment.generate();
    environment.check();

    let index = environment.read("generated/src/index.ts");

    for name in ["Catalog", "CatalogError", "Product", "ProductStatus"] {
        assert!(index.contains(name), "missing export: {name}");
    }

    assert!(environment.path("generated/package.json").is_file());
    assert!(environment.path("generated/tsconfig.json").is_file());
}
