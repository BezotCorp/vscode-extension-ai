mod common;

use serde_json::Value;

use crate::common::TestEnvironment;

#[test]
fn separates_publication_json_from_generation_diagnostics() {
    let environment = TestEnvironment::prepare(&["rust", "cargo", "library"]);

    environment.configure(&[(".", "generated")]);

    let output = environment.execute("generate");

    TestEnvironment::assert_success(&output);

    let publication: Value = serde_json::from_slice(&output.stdout)
        .expect("generation stdout is not valid publication JSON");

    let batches = publication["publication"]["typescript"]
        .as_array()
        .expect("publication batches are missing");

    let manifest: Value =
        serde_json::from_str(&environment.read("generated/package.json")).unwrap();

    if manifest["private"].as_bool() == Some(true) {
        assert!(batches.is_empty());
    } else {
        assert_eq!(batches.len(), 1);
        assert_eq!(batches[0][0]["name"], manifest["name"]);
        assert_eq!(batches[0][0]["version"], manifest["version"]);
    }

    assert!(String::from_utf8_lossy(&output.stderr).contains("language-transpiler:"),);
}
