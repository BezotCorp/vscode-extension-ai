mod common;

use crate::common::TestEnvironment;

#[test]
fn generates_result_types_without_behavior() {
    let environment = TestEnvironment::prepare(&["rust", "cargo", "library"]);

    environment.write(
        "src/lib.rs",
        r#"
pub type Outcome<T> = Result<T, String>;

pub struct Payload {
    pub value: u32,
}

pub type NestedOutcome<T> = Result<Payload, Result<T, String>>;
"#,
    );

    environment.configure(&[(".", "generated")]);
    environment.generate();
    environment.check();

    let outcome = environment.read("generated/src/outcome.ts");

    assert!(outcome.contains("RustResult<T, string>"), "{outcome}",);

    assert!(outcome.contains("./rust_runtime"), "{outcome}",);

    let nested = environment.read("generated/src/nested_outcome.ts");

    assert!(
        nested.contains("RustResult<Payload, RustResult<T, string>>"),
        "{nested}",
    );

    assert!(nested.contains("./payload"), "{nested}");
    assert!(nested.contains("./rust_runtime"), "{nested}");

    assert!(environment.path("generated/src/rust_runtime.ts").is_file(),);

    let index = environment.read("generated/src/index.ts");

    assert!(index.contains("RustResult"), "{index}");

    environment.build_typescript("generated");
}
