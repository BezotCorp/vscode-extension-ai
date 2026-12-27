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

    environment.build_typescript("generated/cli");

    environment.link_generated_package("generated/domain", "@generated/order-domain");

    environment.link_generated_package("generated/application", "@generated/order-application");

    let output = environment.execute_node(
        "generated/cli",
        &["dist/main.js", "order-1", "product-1", "3", "120"],
    );

    TestEnvironment::assert_success(&output);

    assert_eq!(
        String::from_utf8_lossy(&output.stdout).replace("\r\n", "\n"),
        "order-1: 360 cents\n",
    );

    let failure = environment.execute_node(
        "generated/cli",
        &["dist/main.js", "order-1", "product-1", "0", "120"],
    );

    TestEnvironment::assert_failure(&failure);

    assert_eq!(failure.status.code(), Some(1));

    assert!(String::from_utf8_lossy(&failure.stderr).contains("InvalidQuantity"),);
}
