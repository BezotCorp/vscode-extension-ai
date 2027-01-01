mod common;

use crate::common::TestEnvironment;

#[test]
fn repeated_generation_preserves_output() {
    let environment = TestEnvironment::prepare(&["rust", "cargo", "library"]);

    environment.configure(&[(".", "generated")]);
    environment.generate();

    let before = environment.snapshot("generated");

    environment.generate();
    environment.check();

    assert_eq!(before, environment.snapshot("generated"));
}
