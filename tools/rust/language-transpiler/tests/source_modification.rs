mod common;

use crate::common::TestEnvironment;

#[test]
fn source_changes_are_detected_and_projected() {
    let environment = TestEnvironment::prepare(&["rust", "cargo", "library"]);

    environment.configure(&[(".", "generated")]);
    environment.generate();

    let before = environment.snapshot("generated");

    let source = environment.read("src/product_status.rs");

    assert!(source.contains("    Discontinued,"));

    environment.write(
        "src/product_status.rs",
        &source.replace("    Discontinued,", "    Discontinued,\n    Archived,"),
    );

    TestEnvironment::assert_failure(&environment.execute("check"));

    assert_eq!(before, environment.snapshot("generated"));

    environment.generate();
    environment.check();

    assert_ne!(before, environment.snapshot("generated"));

    assert!(
        environment
            .read("generated/src/product_status.ts")
            .contains("Archived"),
    );
}
