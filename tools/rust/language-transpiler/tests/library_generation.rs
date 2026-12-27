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

    environment.build_typescript("generated");

    let output = environment.execute_node(
        "generated",
        &[
            "-e",
            r#"
const assert = require("node:assert/strict");
const { Catalog, Product, u32 } = require("./dist/index.js");

const catalog = Catalog.default();

const product = new Product({
  id: "product-1",
  name: "Product",
  stock: u32(10),
  price_cents: u32(125),
  discontinued: false,
});

assert.deepEqual(catalog.insert(product), { Ok: null });

assert.deepEqual(
  catalog.insert(product),
  { Err: "DuplicateProduct" },
);

assert.deepEqual(
  catalog.reserve("product-1", u32(3)),
  { Ok: 375n },
);

assert.equal(product.stock, 7);

assert.deepEqual(
  catalog.reserve("missing", u32(1)),
  { Err: "UnknownProduct" },
);

assert.deepEqual(
  catalog.reserve("product-1", u32(8)),
  { Err: "InsufficientStock" },
);

assert.equal(product.stock, 7);

assert.deepEqual(
  catalog.reserve("product-1", u32(7)),
  { Ok: 875n },
);

assert.equal(product.stock, 0);

assert.deepEqual(catalog.available(), []);
"#,
        ],
    );

    TestEnvironment::assert_success(&output);
}
