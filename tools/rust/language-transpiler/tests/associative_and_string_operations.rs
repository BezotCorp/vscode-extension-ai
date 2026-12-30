mod common;

use crate::common::TestEnvironment;

#[test]
fn preserves_associative_and_string_operations() {
    let environment = TestEnvironment::prepare(&["rust", "cargo", "library"]);

    environment.write(
        "src/lib.rs",
        r#"
use std::collections::{BTreeMap, HashMap, HashSet};

pub struct Operations;

impl Operations {
    pub fn map_get(
        values: HashMap<String, bool>,
        key: String,
    ) -> Option<bool> {
        values.get(&key).copied()
    }

    pub fn map_insert(
        mut values: HashMap<String, bool>,
        key: String,
        value: bool,
    ) -> Option<bool> {
        values.insert(key, value)
    }

    pub fn map_remove(
        mut values: HashMap<String, bool>,
        key: String,
    ) -> Option<bool> {
        values.remove(&key)
    }

    pub fn map_contains(
        values: HashMap<String, bool>,
        key: String,
    ) -> bool {
        values.contains_key(&key)
    }

    pub fn map_length(values: HashMap<String, bool>) -> usize {
        values.len()
    }

    pub fn map_empty(values: HashMap<String, bool>) -> bool {
        values.is_empty()
    }

    pub fn map_clear(
        mut values: HashMap<String, bool>,
    ) -> HashMap<String, bool> {
        values.clear();
        values
    }

    pub fn tree_get(
        values: BTreeMap<String, bool>,
        key: String,
    ) -> Option<bool> {
        values.get(&key).copied()
    }

    pub fn tree_remove(
        mut values: BTreeMap<String, bool>,
        key: String,
    ) -> Option<bool> {
        values.remove(&key)
    }

    pub fn tree_length(values: BTreeMap<String, bool>) -> usize {
        values.len()
    }

    pub fn set_contains(values: HashSet<String>, key: String) -> bool {
        values.contains(&key)
    }

    pub fn set_remove(mut values: HashSet<String>, key: String) -> bool {
        values.remove(&key)
    }

    pub fn set_length(values: HashSet<String>) -> usize {
        values.len()
    }

    pub fn set_empty(values: HashSet<String>) -> bool {
        values.is_empty()
    }

    pub fn set_clear(mut values: HashSet<String>) -> HashSet<String> {
        values.clear();
        values
    }

    pub fn contains(value: String, pattern: String) -> bool {
        value.contains(pattern.as_str())
    }

    pub fn starts_with(value: String, pattern: String) -> bool {
        value.starts_with(pattern.as_str())
    }

    pub fn ends_with(value: String, pattern: String) -> bool {
        value.ends_with(pattern.as_str())
    }

    pub fn string_empty(value: String) -> bool {
        value.is_empty()
    }
}
"#,
    );

    environment.configure(&[(".", "generated")]);
    environment.generate();
    environment.check();
    environment.build_typescript("generated");

    let output = environment.execute_node(
        "generated",
        &[
            "--input-type=module",
            "--eval",
            r#"
import assert from 'node:assert/strict';
import { Operations } from './dist/index.js';

const map = () => new Map([
  ['first', false],
  ['second', true],
]);

assert.equal(Operations.map_get(map(), 'first'), false);
assert.equal(Operations.map_get(map(), 'second'), true);
assert.equal(Operations.map_get(map(), 'missing'), null);

assert.equal(Operations.map_insert(map(), 'first', true), false);
assert.equal(Operations.map_insert(map(), 'second', false), true);
assert.equal(Operations.map_insert(map(), 'new', false), null);

assert.equal(Operations.map_remove(map(), 'first'), false);
assert.equal(Operations.map_remove(map(), 'second'), true);
assert.equal(Operations.map_remove(map(), 'missing'), null);

assert.equal(Operations.map_contains(map(), 'first'), true);
assert.equal(Operations.map_contains(map(), 'missing'), false);

assert.equal(Operations.map_length(map()), 2n);
assert.equal(Operations.map_length(new Map()), 0n);
assert.equal(Operations.map_empty(map()), false);
assert.equal(Operations.map_empty(new Map()), true);
assert.deepEqual(Operations.map_clear(map()), new Map());

assert.equal(Operations.tree_get(map(), 'first'), false);
assert.equal(Operations.tree_get(map(), 'missing'), null);
assert.equal(Operations.tree_remove(map(), 'first'), false);
assert.equal(Operations.tree_remove(map(), 'missing'), null);
assert.equal(Operations.tree_length(map()), 2n);

const set = () => new Set(['first', 'second']);

assert.equal(Operations.set_contains(set(), 'first'), true);
assert.equal(Operations.set_contains(set(), 'missing'), false);
assert.equal(Operations.set_remove(set(), 'first'), true);
assert.equal(Operations.set_remove(set(), 'missing'), false);
assert.equal(Operations.set_length(set()), 2n);
assert.equal(Operations.set_length(new Set()), 0n);
assert.equal(Operations.set_empty(set()), false);
assert.equal(Operations.set_empty(new Set()), true);
assert.deepEqual(Operations.set_clear(set()), new Set());

assert.equal(Operations.contains('aé😀z', 'é😀'), true);
assert.equal(Operations.contains('aé😀z', '😀z'), true);
assert.equal(Operations.contains('aé😀z', 'É'), false);
assert.equal(Operations.contains('abc', ''), true);
assert.equal(Operations.contains('', ''), true);
assert.equal(Operations.contains('', 'a'), false);

assert.equal(Operations.starts_with('é😀z', 'é😀'), true);
assert.equal(Operations.starts_with('é😀z', '😀'), false);
assert.equal(Operations.starts_with('abc', ''), true);

assert.equal(Operations.ends_with('aé😀', 'é😀'), true);
assert.equal(Operations.ends_with('aé😀', 'é'), false);
assert.equal(Operations.ends_with('abc', ''), true);

assert.equal(Operations.string_empty(''), true);
assert.equal(Operations.string_empty(' '), false);
assert.equal(Operations.string_empty('😀'), false);
"#,
        ],
    );

    TestEnvironment::assert_success(&output);
}
