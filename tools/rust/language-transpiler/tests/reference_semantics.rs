mod common;

use crate::common::TestEnvironment;

#[test]
fn rejects_primitive_mutation_through_references() {
    let environment = TestEnvironment::prepare(&["rust", "cargo", "library"]);

    environment.write(
        "src/lib.rs",
        r#"
pub struct Operations;

impl Operations {

    pub fn increment(value: &mut u8) {
        *value += 1;
    }

}
"#,
    );

    environment.configure(&[(".", "generated")]);
    environment.assert_rejection("generate", "mutates a primitive through a reference");

    assert!(!environment.path("generated").exists());
}

#[test]
fn rejects_converting_question_mark() {
    let environment = TestEnvironment::prepare(&["rust", "cargo", "library"]);

    environment.write(
        "src/lib.rs",
        r#"
pub struct First;
pub struct Second;
pub struct Operations;

impl Operations {
    pub fn convert(value: Result<bool, First>) -> Result<bool, Second> {
        Ok(value?)
    }
}
"#,
    );

    environment.configure(&[(".", "generated")]);
    environment.assert_rejection(
        "generate",
        "question-mark error conversion is not supported",
    );

    assert!(!environment.path("generated").exists());
}

#[test]
fn rejects_return_inside_value_expressions() {
    let environment = TestEnvironment::prepare(&["rust", "cargo", "library"]);

    environment.write(
        "src/lib.rs",
        r#"
pub struct Operations;

impl Operations {

    pub fn choose(value: Option<bool>) -> bool {
        let chosen = match value {
            Some(item) => item,
            None => return false,
        };

        !chosen
    }

}
"#,
    );

    environment.configure(&[(".", "generated")]);
    environment.assert_rejection("generate", "inside a value expression");

    assert!(!environment.path("generated").exists());
}

#[test]
fn copies_shallow_composite_values() {
    let environment = TestEnvironment::prepare(&["rust", "cargo", "library"]);

    environment.write(
        "src/lib.rs",
        r#"
pub struct Operations;

impl Operations {

    pub fn copy() -> bool {
        let mut values: [bool; 2] = [true, true];
        let other = values;
        values[0] = false;
        other[0] && !values[0]
    }

}
"#,
    );

    environment.configure(&[(".", "generated")]);
    environment.generate();
    environment.check();
    environment.build_typescript("generated");
    environment.assert_script(
        "generated",
        r#"
import assert from 'node:assert/strict';
import { Operations } from './dist/index.js';

assert.equal(Operations.copy(), true);
"#,
    );
}

#[test]
fn rejects_implicit_nested_composite_copies() {
    let environment = TestEnvironment::prepare(&["rust", "cargo", "library"]);

    environment.write(
        "src/lib.rs",
        r#"
pub struct Operations;

impl Operations {

    pub fn copy(values: [[bool; 2]; 2]) -> bool {
        let other = values;
        true
    }

}
"#,
    );

    environment.configure(&[(".", "generated")]);
    environment.assert_rejection("generate", "implicit copy of a composite Rust value");

    assert!(!environment.path("generated").exists());
}

#[test]
fn assigns_indexed_elements() {
    let environment = TestEnvironment::prepare(&["rust", "cargo", "library"]);

    environment.write(
        "src/lib.rs",
        r#"
pub struct Operations;

impl Operations {
    pub fn replace() -> bool {
        let mut values: [bool; 2] = [true, true];
        values[0] = false;
        values[0]
    }
}
"#,
    );

    environment.configure(&[(".", "generated")]);
    environment.generate();
    environment.check();
    environment.build_typescript("generated");
    environment.assert_script(
        "generated",
        r#"
import assert from 'node:assert/strict';
import { Operations } from './dist/index.js';

assert.equal(Operations.replace(), false);
"#,
    );
}
