mod common;

use crate::common::TestEnvironment;

const SOURCE: &str = "pub struct Product;\n";

fn library() -> TestEnvironment {
    let environment = TestEnvironment::prepare(&["rust", "cargo", "library"]);

    environment.write("src/lib.rs", SOURCE);
    environment.configure(&[(".", "generated")]);

    environment
}

fn assert_unchanged(environment: &TestEnvironment, diagnostic: &str) {
    let before = environment.snapshot("generated");

    for command in ["check", "generate"] {
        environment.assert_rejection(command, diagnostic);

        assert_eq!(before, environment.snapshot("generated"));
    }
}

#[test]
fn refuses_identical_unmanaged_files() {
    let environment = library();

    environment.generate();

    std::fs::remove_file(environment.path("generated/.language-transpiler-files"))
        .expect("cannot remove manifest");

    assert_unchanged(&environment, "unmanaged file");
}

#[test]
fn refuses_entries_differing_only_by_case() {
    for path in ["generated/src/INDEX.ts", "generated/SRC/note.txt"] {
        let environment = library();

        environment.write(path, "unmanaged\n");

        assert_unchanged(&environment, "conflicts with existing entry");
    }
}

#[test]
fn leaves_the_project_untouched_on_validation_failure_and_check() {
    let environment = library();

    environment.generate();

    let generated = environment.snapshot("generated");
    let lock = environment.read("Cargo.lock");

    environment.check();
    environment.write(
        "src/lib.rs",
        "pub struct Product;\nimpl Product { pub fn same(v: Vec<bool>) -> bool { v == v } }\n",
    );

    for command in ["check", "generate"] {
        environment.assert_rejection(command, "cannot preserve the semantics of");
    }

    assert_eq!(generated, environment.snapshot("generated"));
    assert_eq!(lock, environment.read("Cargo.lock"));
}

#[test]
fn disambiguates_files_differing_only_by_case() {
    let environment = TestEnvironment::prepare(&["rust", "cargo", "library"]);

    environment.write(
        "src/lib.rs",
        r#"
pub struct Id;
pub struct ID;
"#,
    );

    environment.configure(&[(".", "generated")]);
    environment.generate();
    environment.check();
    environment.build_typescript("generated");
}
