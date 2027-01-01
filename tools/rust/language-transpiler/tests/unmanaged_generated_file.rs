mod common;

use crate::common::TestEnvironment;

#[test]
fn preserves_conflicting_unmanaged_files() {
    let environment = TestEnvironment::prepare(&["rust", "cargo", "library"]);

    environment.configure(&[(".", "generated")]);
    environment.write("generated/src/index.ts", "// unmanaged source\n");

    let before = environment.snapshot("generated");

    for command in ["check", "generate"] {
        TestEnvironment::assert_failure(&environment.execute(command));

        assert_eq!(before, environment.snapshot("generated"));
    }
}

#[test]
fn preserves_unrelated_files_during_generation() {
    let environment = TestEnvironment::prepare(&["rust", "cargo", "library"]);

    environment.configure(&[(".", "generated")]);

    environment.write("generated/notes.txt", "unmanaged content\n");

    environment.generate();
    environment.check();
    environment.generate();

    assert_eq!(
        environment.read("generated/notes.txt"),
        "unmanaged content\n",
    );
}
