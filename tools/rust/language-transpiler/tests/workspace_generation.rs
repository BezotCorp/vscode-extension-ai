mod common;

use crate::common::TestEnvironment;

#[test]
fn generates_order_management_workspace() {
    let environment = TestEnvironment::prepare(&["rust", "cargo", "workspace"]);

    environment.configure(&[
        ("domain", "generated/domain"),
        ("application", "generated/application"),
        ("cli", "generated/cli"),
    ]);

    environment.generate();
    environment.check();

    for package in ["domain", "application", "cli"] {
        assert!(
            environment
                .path(&format!("generated/{package}/src/index.ts"),)
                .is_file(),
        );
    }

    let domain = environment.read("generated/domain/src/index.ts");
    let application = environment.read("generated/application/src/index.ts");

    assert!(domain.contains("Order"));
    assert!(domain.contains("OrderLine"));
    assert!(application.contains("OrderRepository"));
}
