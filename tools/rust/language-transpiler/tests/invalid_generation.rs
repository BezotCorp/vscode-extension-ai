mod common;

use crate::common::TestEnvironment;

#[test]
fn invalid_source_preserves_previous_generation() {
    let environment = TestEnvironment::prepare(&["rust", "cargo", "library"]);

    environment.configure(&[(".", "generated")]);
    environment.generate();

    let before = environment.snapshot("generated");

    environment.write("src/product.rs", "pub struct Product {");

    TestEnvironment::assert_failure(&environment.execute("generate"));

    assert_eq!(before, environment.snapshot("generated"));
}
