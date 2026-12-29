mod common;

use serde_json::{Value, json};

use crate::common::TestEnvironment;

#[test]
fn generates_linked_runtime_distributions() {
    let environment = TestEnvironment::prepare(&["rust", "cargo", "workspace"]);

    environment.write(
        "language-transpiler.json",
        &serde_json::to_string_pretty(&json!({
            "groups": [{
                "target": "typescript",
                "runtimes": ["node", "browser", "generic"],
                "projects": [
                    {
                        "source": "domain",
                        "output": "generated/domain"
                    },
                    {
                        "source": "application",
                        "output": "generated/application"
                    }
                ]
            }]
        }))
        .unwrap(),
    );

    let output = environment.execute("generate");
    TestEnvironment::assert_success(&output);

    let publication: Value =
        serde_json::from_slice(&output.stdout).expect("publication output must contain only JSON");

    assert!(publication["publication"]["typescript"].is_array(),);

    for package in ["domain", "application"] {
        let manifest: Value =
            serde_json::from_str(&environment.read(&format!("generated/{package}/package.json")))
                .unwrap();

        for runtime in ["node", "browser", "generic"] {
            for path in [
                format!("src/{runtime}/index.ts"),
                format!("dist/{runtime}/index.js"),
                format!("dist/{runtime}/index.d.ts"),
                format!("tsconfig.{runtime}.json"),
            ] {
                assert!(
                    environment
                        .path(&format!("generated/{package}/{path}"))
                        .is_file(),
                    "missing {package}: {path}",
                );
            }

            let expected = format!("./dist/{runtime}/index.js");

            assert_eq!(
                manifest["exports"]["."][runtime]["default"].as_str(),
                Some(expected.as_str()),
            );
        }

        assert_eq!(
            manifest["exports"]["."]["default"]["default"],
            "./dist/generic/index.js",
        );
    }

    let domain: Value =
        serde_json::from_str(&environment.read("generated/domain/package.json")).unwrap();

    let application: Value =
        serde_json::from_str(&environment.read("generated/application/package.json")).unwrap();

    let domain_name = domain["name"].as_str().unwrap();

    assert_eq!(application["dependencies"][domain_name], domain["version"],);

    environment.check();

    let before = environment.snapshot("generated");

    environment.generate();

    assert_eq!(before, environment.snapshot("generated"),);
}

#[test]
fn rejects_a_dependency_without_the_requested_runtime() {
    let environment = TestEnvironment::prepare(&["rust", "cargo", "workspace"]);

    environment.write(
        "language-transpiler.json",
        &serde_json::to_string_pretty(&json!({
            "groups": [
                {
                    "target": "typescript",
                    "runtime": "node",
                    "projects": [{
                        "source": "domain",
                        "output": "generated/domain"
                    }]
                },
                {
                    "target": "typescript",
                    "runtime": "browser",
                    "projects": [{
                        "source": "application",
                        "output": "generated/application"
                    }]
                }
            ]
        }))
        .unwrap(),
    );

    let output = environment.execute("generate");

    TestEnvironment::assert_failure(&output);

    let diagnostic = String::from_utf8_lossy(&output.stderr);

    assert!(
        diagnostic.contains("compatible runtime variant"),
        "{diagnostic}",
    );

    assert!(!environment.path("generated/domain/package.json").exists(),);

    assert!(
        !environment
            .path("generated/application/package.json")
            .exists(),
    );
}

#[test]
fn links_single_runtime_consumers_to_distributions() {
    let environment = TestEnvironment::prepare(&["rust", "cargo", "workspace"]);

    environment.write(
        "language-transpiler.json",
        &serde_json::to_string_pretty(&json!({
            "groups": [
                {
                    "target": "typescript",
                    "runtimes": ["node", "browser"],
                    "projects": [{
                        "source": "domain",
                        "output": "generated/domain"
                    }]
                },
                {
                    "target": "typescript",
                    "runtime": "node",
                    "projects": [{
                        "source": "application",
                        "output": "generated/application"
                    }]
                }
            ]
        }))
        .unwrap(),
    );

    environment.generate();
    environment.check();

    assert!(
        environment
            .path("generated/application/dist/index.js")
            .is_file(),
    );

    assert!(
        environment
            .path("generated/domain/dist/node/index.js")
            .is_file(),
    );

    assert!(
        environment
            .path("generated/domain/dist/browser/index.js")
            .is_file(),
    );

    environment.link_generated_dependencies("generated/application", &["generated/domain"]);

    environment.build_typescript("generated/application");
}

#[test]
fn rejects_distributions_with_incompatible_dependency_runtimes() {
    let environment = TestEnvironment::prepare(&["rust", "cargo", "workspace"]);

    environment.write(
        "language-transpiler.json",
        &serde_json::to_string_pretty(&json!({
            "groups": [
                {
                    "target": "typescript",
                    "runtime": "node",
                    "projects": [{
                        "source": "domain",
                        "output": "generated/domain"
                    }]
                },
                {
                    "target": "typescript",
                    "runtimes": ["node", "generic"],
                    "projects": [{
                        "source": "application",
                        "output": "generated/application"
                    }]
                }
            ]
        }))
        .unwrap(),
    );

    let output = environment.execute("generate");

    TestEnvironment::assert_failure(&output);

    assert!(String::from_utf8_lossy(&output.stderr).contains("compatible runtime variant"),);

    assert!(!environment.path("generated/domain/package.json").exists());
}
