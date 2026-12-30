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
fn keeps_distinct_rust_method_names_distinct() {
    let environment = TestEnvironment::prepare(&["rust", "cargo", "library"]);

    environment.write(
        "src/lib.rs",
        r#"
pub struct Product;

impl Product {
    pub fn get_value() -> bool {
        true
    }

    #[allow(non_snake_case)]
    pub fn getValue() -> bool {
        false
    }
}
"#,
    );

    environment.configure(&[(".", "generated")]);
    environment.generate();
    environment.build_typescript("generated");
    environment.assert_script(
        "generated",
        r#"
import assert from 'node:assert/strict';
import { Product } from './dist/index.js';

assert.equal(Product.get_value(), true);
assert.equal(Product.getValue(), false);
"#,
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

#[test]
fn rejects_reserved_static_length_name() {
    reject(
        r#"
pub struct Collections;

impl Collections {
    pub fn length(values: Vec<bool>) -> usize {
        values.len()
    }
}
"#,
        "reserved TypeScript method name: Collections::length maps to length",
    );
}
