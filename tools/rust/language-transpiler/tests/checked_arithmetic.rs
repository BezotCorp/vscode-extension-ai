mod common;

use crate::common::TestEnvironment;

#[test]
fn preserves_checked_integer_arithmetic() {
    let environment = TestEnvironment::prepare(&["rust", "cargo", "library"]);

    environment.write(
        "src/lib.rs",
        r#"
pub struct Arithmetic;

impl Arithmetic {
    pub fn multiply(left: u8, right: u8) -> Option<u8> {
        left.checked_mul(right)
    }

    pub fn divide(left: i32, right: i32) -> Option<i32> {
        left.checked_div(right)
    }

    pub fn remainder(left: i32, right: i32) -> Option<i32> {
        left.checked_rem(right)
    }

    pub fn add(left: u8, right: u8) -> Option<u8> {
        left.checked_add(right)
    }

    pub fn subtract(left: i8, right: i8) -> Option<i8> {
        left.checked_sub(right)
    }

    pub fn multiply_wide(left: u128, right: u128) -> Option<u128> {
        left.checked_mul(right)
    }

    pub fn divide_wide(left: i128, right: i128) -> Option<i128> {
        left.checked_div(right)
    }

    pub fn add_pointer(left: usize, right: usize) -> Option<usize> {
        left.checked_add(right)
    }

    pub fn increment(value: u8) -> Option<u8> {
        value.checked_add(1)
    }

    pub fn decrement(value: i32) -> Option<i32> {
        value.checked_sub(1)
    }

    pub fn add_wide_literal(value: u128) -> Option<u128> {
        value.checked_add(1)
    }

    pub fn absolute(value: i8) -> u8 {
        value.unsigned_abs()
    }

    pub fn absolute_wide(value: i128) -> u128 {
        value.unsigned_abs()
    }

    pub fn absolute_pointer(value: isize) -> usize {
        value.unsigned_abs()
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
import { Arithmetic } from './dist/index.js';

assert.equal(Arithmetic.multiply(10, 20), 200);
assert.equal(Arithmetic.multiply(20, 20), null);
assert.equal(Arithmetic.multiply(255, 1), 255);
assert.equal(Arithmetic.multiply(255, 0), 0);

assert.equal(Arithmetic.divide(7, 2), 3);
assert.equal(Arithmetic.divide(-7, 2), -3);
assert.equal(Arithmetic.divide(7, 0), null);
assert.equal(Arithmetic.divide(-2147483648, -1), null);

assert.equal(Arithmetic.remainder(7, 2), 1);
assert.equal(Arithmetic.remainder(-7, 2), -1);
assert.equal(Arithmetic.remainder(7, 0), null);
assert.equal(Arithmetic.remainder(-2147483648, -1), null);

assert.equal(Arithmetic.add(254, 1), 255);
assert.equal(Arithmetic.add(255, 1), null);
assert.equal(Arithmetic.subtract(-127, 1), -128);
assert.equal(Arithmetic.subtract(-128, 1), null);
assert.equal(Arithmetic.subtract(127, -1), null);

const unsignedMaximum = (1n << 128n) - 1n;
const signedMinimum = -(1n << 127n);

assert.equal(Arithmetic.multiply_wide(unsignedMaximum, 1n), unsignedMaximum);
assert.equal(Arithmetic.multiply_wide(unsignedMaximum, 2n), null);
assert.equal(Arithmetic.multiply_wide(unsignedMaximum, 0n), 0n);
assert.equal(Arithmetic.divide_wide(signedMinimum, -1n), null);
assert.equal(Arithmetic.divide_wide(signedMinimum, 1n), signedMinimum);
assert.equal(Arithmetic.divide_wide(1n, 0n), null);

const pointerMaximum = pointer((1n << BigInt(pointerBits)) - 1n);

assert.equal(Arithmetic.add_pointer(pointerMaximum, pointer(0)), pointerMaximum);
assert.equal(Arithmetic.add_pointer(pointerMaximum, pointer(1)), null);

// Invalid JavaScript arguments must not be interpreted
// as valid Rust operands.
assert.throws(() => Arithmetic.add(-1, 1));
assert.throws(() => Arithmetic.add(256, 0));
assert.throws(() => Arithmetic.add(0.5, 1));
assert.throws(() => Arithmetic.add(NaN, 1));
assert.throws(() => Arithmetic.add("1", 1));
assert.throws(() => Arithmetic.multiply_wide(1, 1n));
assert.throws(() => Arithmetic.multiply_wide("1", 1n));

assert.equal(Arithmetic.increment(254), 255);
assert.equal(Arithmetic.increment(255), null);

assert.equal(Arithmetic.decrement(-2147483647), -2147483648);
assert.equal(Arithmetic.decrement(-2147483648), null);

assert.equal(Arithmetic.add_wide_literal(0n), 1n);
assert.equal(Arithmetic.add_wide_literal((1n << 128n) - 1n), null);

assert.equal(Arithmetic.absolute(-128), 128);
assert.equal(Arithmetic.absolute(127), 127);
assert.equal(Arithmetic.absolute(0), 0);
assert.throws(() => Arithmetic.absolute(128));
assert.throws(() => Arithmetic.absolute(1n));

assert.equal(Arithmetic.absolute_wide(-(1n << 127n)), 1n << 127n);
assert.equal(Arithmetic.absolute_wide(-1n), 1n);
assert.throws(() => Arithmetic.absolute_wide(1));

const pointerSignBit = 1n << BigInt(pointerBits - 1);

assert.equal(
  Arithmetic.absolute_pointer(pointer(-pointerSignBit)),
  pointer(pointerSignBit),
);
"#
            .replace("__RUST_POINTER_BITS__", &usize::BITS.to_string()),
        ],
    );

    TestEnvironment::assert_success(&output);
}
