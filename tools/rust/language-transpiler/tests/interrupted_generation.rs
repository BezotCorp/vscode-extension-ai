mod common;

use std::fs;

use crate::common::TestEnvironment;

#[test]
fn restores_missing_managed_projections() {
    let environment = TestEnvironment::prepare(&["rust", "cargo", "library"]);

    environment.configure(&[(".", "generated")]);
    environment.generate();

    let expected = environment.snapshot("generated");

    fs::remove_file(environment.path("generated/src/index.ts")).unwrap();

    fs::remove_file(environment.path("generated/dist/index.js")).unwrap();

    let interrupted = environment.snapshot("generated");

    TestEnvironment::assert_failure(&environment.execute("check"));

    assert_eq!(interrupted, environment.snapshot("generated"));

    environment.generate();
    environment.check();

    assert_eq!(expected, environment.snapshot("generated"));
}

#[test]
fn removes_obsolete_owned_projections_after_interruption() {
    let environment = TestEnvironment::prepare(&["rust", "cargo", "library"]);

    environment.configure(&[(".", "generated")]);
    environment.generate();

    let expected = environment.snapshot("generated");

    let manifest = environment.read("generated/.language-transpiler-files");

    environment.write("generated/src/obsolete.ts", "export {};\n");

    environment.write(
        "generated/.language-transpiler-files",
        &format!("{manifest}\nsrc/obsolete.ts\n"),
    );

    let interrupted = environment.snapshot("generated");

    TestEnvironment::assert_failure(&environment.execute("check"));

    assert_eq!(interrupted, environment.snapshot("generated"));

    environment.generate();
    environment.check();

    assert_eq!(expected, environment.snapshot("generated"));
}
