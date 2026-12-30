mod common;

use crate::common::TestEnvironment;

#[test]
fn preserves_fixed_width_integer_casts() {
    let environment = TestEnvironment::prepare(&["rust", "cargo", "library"]);

    environment.write(
        "src/lib.rs",
        r#"
pub struct IntegerCasts;

impl IntegerCasts {
    pub fn narrow_unsigned(value: u16) -> u8 {
        value as u8
    }

    pub fn reinterpret_signed(value: u8) -> i8 {
        value as i8
    }

    pub fn reinterpret_unsigned(value: i8) -> u8 {
        value as u8
    }

    pub fn widen_signed(value: i8) -> i32 {
        value as i32
    }

    pub fn widen_unsigned(value: u32) -> u64 {
        value as u64
    }

    pub fn widen_into_signed(value: u32) -> i64 {
        value as i64
    }

    pub fn narrow_bigint(value: u128) -> u32 {
        value as u32
    }

    pub fn reinterpret_bigint(value: u128) -> i128 {
        value as i128
    }

    pub fn widen_negative(value: i8) -> u128 {
        value as u128
    }

    pub fn chained(value: u16) -> i32 {
        (value as i8) as i32
    }

    pub fn identity(value: u64) -> u64 {
        value as u64
    }

    pub fn checked_after_cast(value: u16) -> Option<u8> {
        (value as u8).checked_add(1u8)
    }

    pub fn float_to_unsigned(value: f64) -> u8 {
        value as u8
    }

    pub fn float_to_signed(value: f64) -> i8 {
        value as i8
    }

    pub fn float_to_wide(value: f64) -> u128 {
        value as u128
    }

    pub fn single_to_integer(value: f32) -> i32 {
        value as i32
    }

    pub fn boolean_to_integer(value: bool) -> u8 {
        value as u8
    }

    pub fn integer_to_single(value: u128) -> f32 {
        value as f32
    }

    pub fn integer_to_double(value: i128) -> f64 {
        value as f64
    }

    pub fn double_to_single(value: f64) -> f32 {
        value as f32
    }

    pub fn single_to_double(value: f32) -> f64 {
        value as f64
    }

    pub fn integer_to_pointer(value: u128) -> usize {
        value as usize
    }

    pub fn pointer_to_signed(value: usize) -> isize {
        value as isize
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
import { IntegerCasts } from './dist/index.js';

assert.equal(IntegerCasts.narrow_unsigned(255), 255);
assert.equal(IntegerCasts.narrow_unsigned(256), 0);
assert.equal(IntegerCasts.narrow_unsigned(65535), 255);

assert.equal(IntegerCasts.reinterpret_signed(127), 127);
assert.equal(IntegerCasts.reinterpret_signed(128), -128);
assert.equal(IntegerCasts.reinterpret_signed(255), -1);

assert.equal(IntegerCasts.reinterpret_unsigned(-1), 255);
assert.equal(IntegerCasts.reinterpret_unsigned(-128), 128);
assert.equal(IntegerCasts.reinterpret_unsigned(127), 127);

assert.equal(IntegerCasts.widen_signed(-128), -128);
assert.equal(IntegerCasts.widen_signed(127), 127);

assert.equal(IntegerCasts.widen_unsigned(4294967295), 4294967295n);
assert.equal(IntegerCasts.widen_into_signed(4294967295), 4294967295n);

assert.equal(IntegerCasts.narrow_bigint(4294967296n), 0);
assert.equal(IntegerCasts.narrow_bigint((1n << 128n) - 1n), 4294967295);

assert.equal(IntegerCasts.reinterpret_bigint((1n << 128n) - 1n), -1n);
assert.equal(IntegerCasts.reinterpret_bigint(1n << 127n), -(1n << 127n));

assert.equal(IntegerCasts.widen_negative(-1), (1n << 128n) - 1n);
assert.equal(IntegerCasts.widen_negative(-128), (1n << 128n) - 128n);

assert.equal(IntegerCasts.chained(255), -1);
assert.equal(IntegerCasts.chained(256), 0);

assert.equal(IntegerCasts.identity(18446744073709551615n), 18446744073709551615n);

assert.equal(IntegerCasts.checked_after_cast(256), 1);
assert.equal(IntegerCasts.checked_after_cast(255), null);

assert.equal(IntegerCasts.float_to_unsigned(42.9), 42);
assert.equal(IntegerCasts.float_to_unsigned(-42.9), 0);
assert.equal(IntegerCasts.float_to_unsigned(256), 255);
assert.equal(IntegerCasts.float_to_unsigned(Infinity), 255);
assert.equal(IntegerCasts.float_to_unsigned(-Infinity), 0);
assert.equal(IntegerCasts.float_to_unsigned(NaN), 0);

assert.equal(IntegerCasts.float_to_signed(-42.9), -42);
assert.equal(IntegerCasts.float_to_signed(-129), -128);
assert.equal(IntegerCasts.float_to_signed(128), 127);
assert.equal(IntegerCasts.float_to_signed(Infinity), 127);
assert.equal(IntegerCasts.float_to_signed(-Infinity), -128);
assert.equal(IntegerCasts.float_to_signed(NaN), 0);

assert.equal(IntegerCasts.float_to_wide(Infinity), (1n << 128n) - 1n);
assert.equal(IntegerCasts.float_to_wide(-Infinity), 0n);
assert.equal(IntegerCasts.float_to_wide(NaN), 0n);
assert.equal(IntegerCasts.float_to_wide(2 ** 100), 1n << 100n);

assert.equal(IntegerCasts.single_to_integer(Math.fround(42.9)), 42);
assert.equal(IntegerCasts.single_to_integer(Math.fround(-42.9)), -42);

assert.equal(IntegerCasts.boolean_to_integer(false), 0);
assert.equal(IntegerCasts.boolean_to_integer(true), 1);

assert.equal(IntegerCasts.integer_to_single(16777216n), 16777216);
assert.equal(IntegerCasts.integer_to_single(16777217n), 16777216);
assert.equal(IntegerCasts.integer_to_single(16777219n), 16777220);

// An intermediate f64 rounding would lose the final bit
// and produce an incorrect f32 result.
const halfway = (1n << 100n) + (1n << 76n);

assert.equal(IntegerCasts.integer_to_single(halfway), 2 ** 100);
assert.equal(
  IntegerCasts.integer_to_single(halfway + 1n),
  2 ** 100 + 2 ** 77,
);

assert.equal(
  IntegerCasts.integer_to_single((1n << 128n) - 1n),
  Infinity,
);

assert.equal(IntegerCasts.integer_to_double(-(1n << 100n)), -(2 ** 100));

assert.equal(IntegerCasts.double_to_single(0.1), Math.fround(0.1));
assert.equal(IntegerCasts.double_to_single(Infinity), Infinity);
assert.ok(Number.isNaN(IntegerCasts.double_to_single(NaN)));
assert.ok(Object.is(IntegerCasts.double_to_single(-0), -0));
assert.ok(Object.is(IntegerCasts.single_to_double(-0), -0));
assert.ok(Object.is(IntegerCasts.float_to_signed(-0), 0));

assert.equal(IntegerCasts.single_to_double(Math.fround(0.1)), Math.fround(0.1));

assert.equal(
  IntegerCasts.integer_to_pointer(1n << BigInt(pointerBits)),
  pointer(0),
);
assert.equal(
  IntegerCasts.pointer_to_signed(pointer((1n << BigInt(pointerBits)) - 1n)),
  pointer(-1),
);
"#
            .replace("__RUST_POINTER_BITS__", &usize::BITS.to_string()),
        ],
    );

    TestEnvironment::assert_success(&output);
}
