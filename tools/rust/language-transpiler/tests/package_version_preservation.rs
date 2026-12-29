mod common;

use crate::common::TestEnvironment;

#[test]
fn restores_the_cargo_package_version() {
    let environment = TestEnvironment::prepare(&["rust", "cargo", "library"]);

    environment.configure(&[(".", "generated")]);
    environment.generate();

    let mut package: serde_json::Value =
        serde_json::from_str(&environment.read("generated/package.json")).unwrap();

    let expected_version = package["version"].clone();

    package["version"] = serde_json::json!("99.99.99");

    environment.write(
        "generated/package.json",
        &serde_json::to_string_pretty(&package).unwrap(),
    );

    TestEnvironment::assert_failure(&environment.execute("check"));

    environment.generate();
    environment.check();

    let generated: serde_json::Value =
        serde_json::from_str(&environment.read("generated/package.json")).unwrap();

    assert_eq!(generated["version"], expected_version);
}
