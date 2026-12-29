mod common;

use crate::common::TestEnvironment;

fn reject(source: &str, diagnostic: &str) {
    let environment = TestEnvironment::prepare(&["rust", "cargo", "library"]);

    environment.write("src/lib.rs", source);
    environment.configure(&[(".", "generated")]);

    let output = environment.execute("generate");

    TestEnvironment::assert_failure(&output);

    let diagnostics = format!(
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );

    assert!(diagnostics.contains(diagnostic), "{diagnostics}");
}

#[test]
fn rejects_methods_with_identical_typescript_names() {
    reject(
        r#"
pub struct Product;

impl Product {
    pub fn get_value(&self) -> bool {
        true
    }

    #[allow(non_snake_case)]
    pub fn getValue(&self) -> bool {
        false
    }
}
"#,
        "TypeScript method name collision",
    );
}

#[test]
fn rejects_collision_with_derived_default() {
    reject(
        r#"
#[derive(Default)]
pub struct Product;

impl Product {
    pub fn default() -> bool {
        true
    }
}
"#,
        "TypeScript method name collision",
    );
}

#[test]
fn rejects_reserved_constructor_name() {
    reject(
        r#"
pub struct Product;

impl Product {
    pub fn constructor(&self) -> bool {
        true
    }
}
"#,
        "reserved TypeScript method name",
    );
}

#[test]
fn rejects_reserved_static_prototype_name() {
    reject(
        r#"
pub struct Product;

impl Product {
    pub fn prototype() -> bool {
        true
    }
}
"#,
        "reserved TypeScript method name",
    );
}
