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

assert.equal(Operations.mapGet(map(), 'first'), false);
assert.equal(Operations.mapGet(map(), 'second'), true);
assert.equal(Operations.mapGet(map(), 'missing'), null);

assert.equal(Operations.mapInsert(map(), 'first', true), false);
assert.equal(Operations.mapInsert(map(), 'second', false), true);
assert.equal(Operations.mapInsert(map(), 'new', false), null);

assert.equal(Operations.mapRemove(map(), 'first'), false);
assert.equal(Operations.mapRemove(map(), 'second'), true);
assert.equal(Operations.mapRemove(map(), 'missing'), null);

assert.equal(Operations.mapContains(map(), 'first'), true);
assert.equal(Operations.mapContains(map(), 'missing'), false);

assert.equal(Operations.mapLength(map()), 2n);
assert.equal(Operations.mapLength(new Map()), 0n);
assert.equal(Operations.mapEmpty(map()), false);
assert.equal(Operations.mapEmpty(new Map()), true);
assert.deepEqual(Operations.mapClear(map()), new Map());

assert.equal(Operations.treeGet(map(), 'first'), false);
assert.equal(Operations.treeGet(map(), 'missing'), null);
assert.equal(Operations.treeRemove(map(), 'first'), false);
assert.equal(Operations.treeRemove(map(), 'missing'), null);
assert.equal(Operations.treeLength(map()), 2n);

const set = () => new Set(['first', 'second']);

assert.equal(Operations.setContains(set(), 'first'), true);
assert.equal(Operations.setContains(set(), 'missing'), false);
assert.equal(Operations.setRemove(set(), 'first'), true);
assert.equal(Operations.setRemove(set(), 'missing'), false);
assert.equal(Operations.setLength(set()), 2n);
assert.equal(Operations.setLength(new Set()), 0n);
assert.equal(Operations.setEmpty(set()), false);
assert.equal(Operations.setEmpty(new Set()), true);
assert.deepEqual(Operations.setClear(set()), new Set());

assert.equal(Operations.contains('aé😀z', 'é😀'), true);
assert.equal(Operations.contains('aé😀z', '😀z'), true);
assert.equal(Operations.contains('aé😀z', 'É'), false);
assert.equal(Operations.contains('abc', ''), true);
assert.equal(Operations.contains('', ''), true);
assert.equal(Operations.contains('', 'a'), false);

assert.equal(Operations.startsWith('é😀z', 'é😀'), true);
assert.equal(Operations.startsWith('é😀z', '😀'), false);
assert.equal(Operations.startsWith('abc', ''), true);

assert.equal(Operations.endsWith('aé😀', 'é😀'), true);
assert.equal(Operations.endsWith('aé😀', 'é'), false);
assert.equal(Operations.endsWith('abc', ''), true);

assert.equal(Operations.stringEmpty(''), true);
assert.equal(Operations.stringEmpty(' '), false);
assert.equal(Operations.stringEmpty('😀'), false);
"#,
        ],
    );

    TestEnvironment::assert_success(&output);
}
