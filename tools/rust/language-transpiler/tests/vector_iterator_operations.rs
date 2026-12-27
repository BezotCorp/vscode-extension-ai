mod common;

use crate::common::TestEnvironment;

#[test]
fn preserves_vector_and_iterator_operations() {
    let environment = TestEnvironment::prepare(&["rust", "cargo", "library"]);

    environment.write(
        "src/lib.rs",
        r#"
pub struct Collections;

impl Collections {
    pub fn first(values: Vec<bool>) -> Option<bool> {
        values.first().copied()
    }

    pub fn last(values: Vec<bool>) -> Option<bool> {
        values.last().copied()
    }

    pub fn get(values: Vec<bool>, index: usize) -> Option<bool> {
        values.get(index).copied()
    }

    pub fn pop(mut values: Vec<bool>) -> Option<bool> {
        values.pop()
    }

    pub fn mutate(mut values: Vec<bool>) -> Vec<bool> {
        values.push(true);
        values.reverse();
        values.truncate(2usize);
        values
    }

    pub fn clear(mut values: Vec<bool>) -> Vec<bool> {
        values.clear();
        values
    }

    pub fn count(values: Vec<bool>, limit: usize) -> usize {
        values.iter().take(limit).count()
    }

    pub fn any(values: Vec<bool>) -> bool {
        values.iter().any(|value| *value)
    }

    pub fn all(values: Vec<bool>) -> bool {
        values.iter().all(|value| *value)
    }

    pub fn next(values: Vec<bool>) -> Option<bool> {
        values.iter().next().copied()
    }

    pub fn find_then_next(values: Vec<bool>) -> Option<bool> {
        let mut iterator = values.iter().take(4usize);
        iterator.find(|value| **value);
        iterator.next().copied()
    }

    pub fn any_then_next(values: Vec<bool>) -> Option<bool> {
        let mut iterator = values.iter().take(4usize);
        iterator.any(|value| *value);
        iterator.next().copied()
    }

    pub fn all_then_next(values: Vec<bool>) -> Option<bool> {
        let mut iterator = values.iter().take(4usize);
        iterator.all(|value| *value);
        iterator.next().copied()
    }

    pub fn skip_take(
        values: Vec<bool>,
        skip: usize,
        take: usize,
    ) -> usize {
        values.iter().skip(skip).take(take).count()
    }

    pub fn filter_count(values: Vec<bool>) -> usize {
        values.iter().filter(|value| **value).count()
    }

    pub fn truncate(mut values: Vec<bool>, length: usize) -> Vec<bool> {
        values.truncate(length);
        values
    }

    pub fn length(values: Vec<bool>) -> usize {
        values.len()
    }

    pub fn empty(values: Vec<bool>) -> bool {
        values.is_empty()
    }

    pub fn filtered_then_next(values: Vec<bool>) -> Option<bool> {
        let mut iterator = values.iter().filter(|value| **value);
        iterator.any(|value| *value);
        iterator.next().copied()
    }

    pub fn skipped_then_next(values: Vec<bool>) -> Option<bool> {
        let mut iterator = values.iter().skip(1);
        iterator.any(|value| *value);
        iterator.next().copied()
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
import { Collections } from './dist/index.js';

assert.equal(Collections.first([]), null);
assert.equal(Collections.first([false, true]), false);
assert.equal(Collections.last([]), null);
assert.equal(Collections.last([true, false]), false);

assert.equal(Collections.get([true, false], 1n), false);
assert.equal(Collections.get([true], 5n), null);
assert.equal(Collections.get([true], 18446744073709551615n), null);

assert.equal(Collections.pop([]), null);
assert.equal(Collections.pop([true, false]), false);

assert.deepEqual(Collections.mutate([true, false]), [true, false]);
assert.deepEqual(Collections.mutate([]), [true]);
assert.deepEqual(Collections.clear([true, false]), []);

assert.equal(Collections.count([true, false], 0n), 0n);
assert.equal(Collections.count([true, false], 1n), 1n);
assert.equal(Collections.count([true, false], 5n), 2n);

assert.equal(Collections.any([]), false);
assert.equal(Collections.any([false, true]), true);
assert.equal(Collections.any([false, false]), false);

assert.equal(Collections.all([]), true);
assert.equal(Collections.all([true, true]), true);
assert.equal(Collections.all([true, false]), false);

assert.equal(Collections.next([]), null);
assert.equal(Collections.next([false, true]), false);

// Early termination must consume only the necessary
// elements, without closing the underlying generator.
assert.equal(Collections.findThenNext([false, true, false]), false);
assert.equal(Collections.findThenNext([true, true]), true);
assert.equal(Collections.findThenNext([false, false]), null);
assert.equal(Collections.findThenNext([]), null);

assert.equal(Collections.anyThenNext([false, true, false]), false);
assert.equal(Collections.anyThenNext([true, true]), true);
assert.equal(Collections.anyThenNext([false, false]), null);

assert.equal(Collections.allThenNext([true, false, true]), true);
assert.equal(Collections.allThenNext([false, false]), false);
assert.equal(Collections.allThenNext([true, true]), null);

assert.equal(Collections.skipTake([true, false, true], 0n, 0n), 0n);
assert.equal(Collections.skipTake([true, false, true], 1n, 1n), 1n);
assert.equal(Collections.skipTake([true, false, true], 1n, 9n), 2n);
assert.equal(Collections.skipTake([true, false, true], 9n, 9n), 0n);

assert.equal(Collections.filterCount([]), 0n);
assert.equal(Collections.filterCount([false, true, false, true]), 2n);

assert.deepEqual(Collections.truncate([true, false], 0n), []);
assert.deepEqual(Collections.truncate([true, false], 1n), [true]);
assert.deepEqual(Collections.truncate([true, false], 2n), [true, false]);
assert.deepEqual(Collections.truncate([true, false], 10n), [true, false]);

assert.deepEqual(
  Collections.truncate([true, false], (1n << 64n) - 1n),
  [true, false],
);

assert.equal(Collections.length([]), 0n);
assert.equal(Collections.length([false, true]), 2n);
assert.equal(Collections.empty([]), true);
assert.equal(Collections.empty([false]), false);

assert.equal(Collections.filteredThenNext([true, false, true]), true);
assert.equal(Collections.filteredThenNext([false, true, false]), null);

assert.equal(Collections.skippedThenNext([false, true, false]), false);
assert.equal(Collections.skippedThenNext([true, false]), null);

assert.equal(
  Collections.skipTake([true, false], (1n << 64n) - 1n, 1n),
  0n,
);

assert.throws(() => Collections.truncate([true], -1n));
assert.throws(() => Collections.truncate([true], "1"));
"#,
        ],
    );

    TestEnvironment::assert_success(&output);
}
