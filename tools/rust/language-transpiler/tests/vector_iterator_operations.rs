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

    pub fn vector_length(values: Vec<bool>) -> usize {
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
            &r#"
const pointerBits = __RUST_POINTER_BITS__;
const pointer = (value) => pointerBits <= 32
  ? Number(value)
  : BigInt(value);
import assert from 'node:assert/strict';
import { Collections } from './dist/index.js';
import { rustTake, rustSkip } from './dist/rust_runtime.js';

const pointerMaximum = pointer((1n << BigInt(pointerBits)) - 1n);

assert.equal(Collections.first([]), null);
assert.equal(Collections.first([false, true]), false);
assert.equal(Collections.last([]), null);
assert.equal(Collections.last([true, false]), false);

assert.equal(Collections.get([true, false], pointer(1)), false);
assert.equal(Collections.get([true], pointer(5)), null);
assert.equal(Collections.get([true], pointerMaximum), null);

assert.equal(Collections.pop([]), null);
assert.equal(Collections.pop([true, false]), false);

assert.deepEqual(Collections.mutate([true, false]), [true, false]);
assert.deepEqual(Collections.mutate([]), [true]);
assert.deepEqual(Collections.clear([true, false]), []);

assert.equal(Collections.count([true, false], pointer(0)), pointer(0));
assert.equal(Collections.count([true, false], pointer(1)), pointer(1));
assert.equal(Collections.count([true, false], pointer(5)), pointer(2));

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
assert.equal(Collections.find_then_next([false, true, false]), false);
assert.equal(Collections.find_then_next([true, true]), true);
assert.equal(Collections.find_then_next([false, false]), null);
assert.equal(Collections.find_then_next([]), null);

assert.equal(Collections.any_then_next([false, true, false]), false);
assert.equal(Collections.any_then_next([true, true]), true);
assert.equal(Collections.any_then_next([false, false]), null);

assert.equal(Collections.all_then_next([true, false, true]), true);
assert.equal(Collections.all_then_next([false, false]), false);
assert.equal(Collections.all_then_next([true, true]), null);

assert.equal(Collections.skip_take([true, false, true], pointer(0), pointer(0)), pointer(0));
assert.equal(Collections.skip_take([true, false, true], pointer(1), pointer(1)), pointer(1));
assert.equal(Collections.skip_take([true, false, true], pointer(1), pointer(9)), pointer(2));
assert.equal(Collections.skip_take([true, false, true], pointer(9), pointer(9)), pointer(0));

assert.equal(Collections.filter_count([]), pointer(0));
assert.equal(Collections.filter_count([false, true, false, true]), pointer(2));

assert.deepEqual(Collections.truncate([true, false], pointer(0)), []);
assert.deepEqual(Collections.truncate([true, false], pointer(1)), [true]);
assert.deepEqual(Collections.truncate([true, false], pointer(2)), [true, false]);
assert.deepEqual(Collections.truncate([true, false], pointer(10)), [true, false]);

assert.deepEqual(
  Collections.truncate([true, false], pointerMaximum),
  [true, false],
);

assert.equal(Collections.vector_length([]), pointer(0));
assert.equal(Collections.vector_length([false, true]), pointer(2));
assert.equal(Collections.empty([]), true);
assert.equal(Collections.empty([false]), false);

assert.equal(Collections.filtered_then_next([true, false, true]), true);
assert.equal(Collections.filtered_then_next([false, true, false]), null);

assert.equal(Collections.skipped_then_next([false, true, false]), false);
assert.equal(Collections.skipped_then_next([true, false]), null);

assert.equal(
  Collections.skip_take([true, false], pointerMaximum, pointer(1)),
  pointer(0),
);

assert.throws(() => Collections.truncate([true], pointer(-1)));
assert.throws(() => Collections.truncate([true], "1"));

// Iterator adapters validate their arguments immediately.
for (const adapter of [rustTake, rustSkip]) {
  for (const invalid of [-1n, -1, 1.5, NaN, Infinity, "1"]) {
    assert.throws(() => adapter([true], invalid));
  }
}

// Constructing an adapter must not consume its source.
let consumed = 0;

function* source() {
  for (const value of [false, true, false]) {
    consumed++;
    yield value;
  }
}

const taken = rustTake(source(), 2n);
assert.equal(consumed, 0);
assert.deepEqual(taken.next(), { value: false, done: false });
assert.equal(consumed, 1);
assert.deepEqual(taken.next(), { value: true, done: false });
assert.equal(consumed, 2);
assert.equal(taken.next().done, true);
assert.equal(consumed, 2);

consumed = 0;

const skipped = rustSkip(source(), 1n);
assert.equal(consumed, 0);
assert.deepEqual(skipped.next(), { value: true, done: false });
assert.equal(consumed, 2);
assert.deepEqual(skipped.next(), { value: false, done: false });
assert.equal(consumed, 3);
assert.equal(skipped.next().done, true);

consumed = 0;

const empty = rustTake(source(), 0n);
assert.equal(empty.next().done, true);
assert.equal(consumed, 0);
"#
            .replace("__RUST_POINTER_BITS__", &usize::BITS.to_string()),
        ],
    );

    TestEnvironment::assert_success(&output);
}
