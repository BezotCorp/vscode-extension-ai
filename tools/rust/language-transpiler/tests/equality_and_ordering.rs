mod common;

use crate::common::TestEnvironment;

#[test]
fn orders_strings_as_rust_does() {
    let environment = TestEnvironment::prepare(&["rust", "cargo", "library"]);

    environment.write(
        "src/lib.rs",
        r#"
pub struct Operations;

impl Operations {

    pub fn before(left: String, right: String) -> bool {
        left < right
    }

    pub fn same(left: Vec<String>, right: String) -> bool {
        left[0usize] == right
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

assert.equal(Operations.before('\uE000', '\u{1F600}'), true);
assert.equal(Operations.before('\u{1F600}', '\uE000'), false);
assert.equal(Operations.before('a', 'b'), true);
assert.equal(Operations.same(['a'], 'a'), true);
"#,
    );
}

#[test]
fn rejects_composite_equality() {
    let environment = TestEnvironment::prepare(&["rust", "cargo", "library"]);

    environment.write(
        "src/lib.rs",
        r#"
pub struct Operations;

impl Operations {

    pub fn same(left: Vec<bool>, right: Vec<bool>) -> bool {
        left == right
    }

}
"#,
    );

    environment.configure(&[(".", "generated")]);
    environment.assert_rejection("generate", "cannot preserve the semantics of");

    assert!(!environment.path("generated").exists());
}

#[test]
fn rejects_overloaded_equality() {
    let environment = TestEnvironment::prepare(&["rust", "cargo", "library"]);

    environment.write(
        "src/lib.rs",
        r#"
pub enum Token {
    Left,
    Right,
}

impl PartialEq for Token {
    fn eq(&self, _: &Token) -> bool {
        true
    }
}

pub struct Operations;

impl Operations {
    pub fn same(left: Token, right: Token) -> bool {
        left == right
    }
}
"#,
    );

    environment.configure(&[(".", "generated")]);
    environment.assert_rejection("generate", "cannot preserve the semantics of");

    assert!(!environment.path("generated").exists());
}

#[test]
fn keeps_btree_order_after_insertion() {
    let environment = TestEnvironment::prepare(&["rust", "cargo", "library"]);

    environment.write(
        "src/lib.rs",
        r#"
use std::collections::BTreeMap;
pub struct Operations;

impl Operations {

    pub fn build() -> BTreeMap<String, bool> {
        let mut values: BTreeMap<String, bool> = BTreeMap::new();
        values.insert("c".to_owned(), true);
        values.insert("a".to_owned(), true);
        values.insert("b".to_owned(), true);
        values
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

assert.deepEqual([...Operations.build().keys()], ["a", "b", "c"]);
"#,
    );
}
