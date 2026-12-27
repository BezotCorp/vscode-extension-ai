mod common;

use crate::common::TestEnvironment;

#[test]
fn preserves_existing_typescript_package_version() {
    let environment = TestEnvironment::prepare(&["rust", "cargo", "library"]);

    environment.configure(&[(".", "generated")]);
    environment.generate();

    let mut package: serde_json::Value =
        serde_json::from_str(&environment.read("generated/package.json")).unwrap();

    package["version"] = serde_json::json!("2.4.7");

    environment.write(
        "generated/package.json",
        &serde_json::to_string_pretty(&package).unwrap(),
    );

    environment.generate();
    environment.check();

    let generated: serde_json::Value =
        serde_json::from_str(&environment.read("generated/package.json")).unwrap();

    assert_eq!(generated["version"], "2.4.7");
}
