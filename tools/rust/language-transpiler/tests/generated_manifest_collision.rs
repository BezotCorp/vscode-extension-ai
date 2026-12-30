mod common;

use crate::common::TestEnvironment;

#[test]
fn rejects_manifest_paths_outside_generated_directory() {
    let environment = TestEnvironment::prepare(&["rust", "cargo", "library"]);

    environment.configure(&[(".", "generated")]);
    environment.generate();

    environment.write("protected.txt", "protected content\n");

    let manifest = environment.read("generated/.language-transpiler-files");

    environment.write(
        "generated/.language-transpiler-files",
        &format!("{manifest}\n../protected.txt\n"),
    );

    let before = environment.snapshot("generated");

    for command in ["check", "generate"] {
        TestEnvironment::assert_failure(&environment.execute(command));

        assert_eq!(before, environment.snapshot("generated"));

        assert_eq!(environment.read("protected.txt"), "protected content\n",);
    }
}

#[test]
fn rejects_case_insensitive_manifest_collisions() {
    let environment = TestEnvironment::prepare(&["rust", "cargo", "library"]);

    environment.configure(&[(".", "generated")]);
    environment.generate();

    let manifest = environment.read("generated/.language-transpiler-files");

    environment.write(
        "generated/.language-transpiler-files",
        &format!("{manifest}\nsrc/INDEX.ts\n"),
    );

    let before = environment.snapshot("generated");

    for command in ["check", "generate"] {
        TestEnvironment::assert_failure(&environment.execute(command));

        assert_eq!(before, environment.snapshot("generated"));
    }
}
