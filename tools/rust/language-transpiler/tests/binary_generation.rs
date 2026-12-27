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
}
