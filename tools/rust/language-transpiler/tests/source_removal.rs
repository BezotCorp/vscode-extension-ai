mod common;

use std::fs;

use crate::common::TestEnvironment;

#[test]
fn removes_obsolete_projections_only() {
    let environment = TestEnvironment::prepare(&["rust", "cargo", "library"]);

    let original = environment.read("src/lib.rs");

    environment.write(
        "src/lib.rs",
        &format!("{original}\nmod supplier;\npub use self::supplier::Supplier;\n",),
    );

    environment.write(
        "src/supplier.rs",
        "pub struct Supplier { pub name: String }\n",
    );

    environment.configure(&[(".", "generated")]);
    environment.generate();

    assert!(environment.path("generated/src/supplier.ts").is_file(),);

    environment.write("generated/src/manual.ts", "export const manual = true;\n");

    environment.write("src/lib.rs", &original);
    fs::remove_file(environment.path("src/supplier.rs")).unwrap();

    let before = environment.snapshot("generated");

    TestEnvironment::assert_failure(&environment.execute("check"));

    assert_eq!(before, environment.snapshot("generated"));

    environment.generate();
    environment.check();

    assert!(!environment.path("generated/src/supplier.ts").exists(),);

    assert_eq!(
        environment.read("generated/src/manual.ts"),
        "export const manual = true;\n",
    );
}
