mod common;

use crate::common::TestEnvironment;

#[test]
fn rejects_manifest_paths_outside_generated_directory() {
    let environment = TestEnvironment::prepare(&["rust", "cargo", "library"]);

    environment.configure(&[(".", "generated")]);
    environment.generate();

    environment.write("protected.txt", "protected content");

    let manifest = "generated/.language-transpiler-files";
    let original = environment.read(manifest);

    environment.write(manifest, &format!("{original}../protected.txt\n"));

    let before = environment.snapshot("generated");

    for command in ["check", "generate"] {
        TestEnvironment::assert_failure(&environment.execute(command));

        assert_eq!(environment.read("protected.txt"), "protected content",);

        assert_eq!(before, environment.snapshot("generated"));
    }
}
