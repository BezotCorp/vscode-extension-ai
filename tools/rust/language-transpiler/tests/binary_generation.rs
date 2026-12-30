mod common;

use crate::common::TestEnvironment;

#[test]
fn generates_inventory_executable() {
    let environment = TestEnvironment::prepare(&["rust", "cargo", "binary"]);

    environment.configure(&[(".", "generated")]);
    environment.generate();
    environment.check();

    assert!(environment.path("generated/src/index.ts").is_file());

    let package: serde_json::Value =
        serde_json::from_str(&environment.read("generated/package.json")).unwrap();

    assert!(
        package.get("bin").is_some(),
        "generated executable has no package entry point",
    );

    environment.build_typescript("generated");

    let output = environment.execute_node(
        "generated",
        &["dist/main.js", "banana:5", "apple:10", "apple:-3"],
    );

    TestEnvironment::assert_success(&output);

    assert_eq!(
        String::from_utf8_lossy(&output.stdout).replace("\r\n", "\n"),
        "apple: 7\nbanana: 5\n",
    );

    let failure = environment.execute_node("generated", &["dist/main.js", "apple:-1"]);

    TestEnvironment::assert_failure(&failure);

    assert_eq!(failure.status.code(), Some(1));

    assert!(String::from_utf8_lossy(&failure.stderr).contains("InsufficientStock"),);

    let invalid = environment.execute_node("generated", &["dist/main.js", "apple:invalid"]);

    TestEnvironment::assert_failure(&invalid);

    assert_eq!(invalid.status.code(), Some(1));

    assert!(String::from_utf8_lossy(&invalid.stderr).contains("invalid quantity: invalid"),);

    let overflow = environment.execute_node(
        "generated",
        &[
            "dist/main.js",
            "apple:2147483647",
            "apple:2147483647",
            "apple:2",
        ],
    );

    TestEnvironment::assert_failure(&overflow);

    assert!(String::from_utf8_lossy(&overflow.stderr).contains("QuantityOverflow"),);
}

#[test]
fn rejects_several_binary_targets() {
    let environment = TestEnvironment::prepare(&["rust", "cargo", "library"]);

    environment.write(
        "src/lib.rs",
        r#"
pub struct Operations;
"#,
    );

    environment.write(
        "src/bin/first.rs",
        r#"
fn main() {}
"#,
    );

    environment.write(
        "src/bin/second.rs",
        r#"
fn main() {}
"#,
    );

    environment.configure(&[(".", "generated")]);
    environment.assert_rejection("generate", "target");

    assert!(!environment.path("generated").exists());
}
