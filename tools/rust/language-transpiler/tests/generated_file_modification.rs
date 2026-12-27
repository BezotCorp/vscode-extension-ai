mod common;

use crate::common::TestEnvironment;

#[test]
fn check_detects_drift_without_modifying_files() {
    let environment = TestEnvironment::prepare(&["rust", "cargo", "library"]);

    environment.configure(&[(".", "generated")]);
    environment.generate();

    let original = environment.snapshot("generated");

    environment.write("generated/src/index.ts", "// manually modified\n");

    let modified = environment.snapshot("generated");

    TestEnvironment::assert_failure(&environment.execute("check"));

    assert_eq!(modified, environment.snapshot("generated"));

    environment.generate();
    environment.check();

    assert_eq!(original, environment.snapshot("generated"));
}
