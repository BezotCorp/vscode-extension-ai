mod common;

use crate::common::TestEnvironment;

#[test]
fn rejects_overlapping_package_destinations() {
    let environment = TestEnvironment::prepare(&["rust", "cargo", "workspace"]);

    environment.configure(&[
        ("domain", "generated"),
        ("application", "generated/application"),
    ]);

    TestEnvironment::assert_failure(&environment.execute("generate"));

    assert!(!environment.path("generated").exists());
}

#[test]
fn rejects_generation_inside_rust_sources() {
    let environment = TestEnvironment::prepare(&["rust", "cargo", "library"]);

    let before = environment.snapshot("src");

    environment.configure(&[(".", "src/generated")]);

    for command in ["check", "generate"] {
        TestEnvironment::assert_failure(&environment.execute(command));

        assert_eq!(before, environment.snapshot("src"));
    }
}
