mod common;

use crate::common::TestEnvironment;

#[test]
fn preserves_numeric_operations() {
    let environment = TestEnvironment::prepare(&["rust", "cargo", "library"]);

    environment.write(
        "src/lib.rs",
        r#"
pub struct NumericOperations;

impl NumericOperations {
    pub fn add(left: u8, right: u8) -> u8 {
        left + right
    }

    pub fn divide(left: i32, right: i32) -> i32 {
        left / right
    }

    pub fn remainder(left: i32, right: i32) -> i32 {
        left % right
    }

    pub fn negate(value: i64) -> i64 {
        -value
    }

    pub fn minimum() -> i8 {
        -128i8
    }

    pub fn complement(value: u128) -> u128 {
        !value
    }

    pub fn signed_complement(value: i8) -> i8 {
        !value
    }

    pub fn intersection(left: u64, right: u64) -> u64 {
        left & right
    }

    pub fn union(left: u64, right: u64) -> u64 {
        left | right
    }

    pub fn difference(left: u64, right: u64) -> u64 {
        left ^ right
    }

    pub fn shift_left(value: u128, count: u32) -> u128 {
        value << count
    }

    pub fn shift_right(value: i128, count: u8) -> i128 {
        value >> count
    }

    pub fn narrow_shift(value: u8, count: u32) -> u8 {
        value << count
    }

    pub fn pointer_shift(value: usize, count: u8) -> usize {
        value << count
    }

    pub fn compound(mut value: u64, mask: u64, count: u32) -> u64 {
        value |= mask;
        value <<= count;
        value
    }

    pub fn less_than(left: i128, right: i128) -> bool {
        left < right
    }

    pub fn single_add(left: f32, right: f32) -> f32 {
        left + right
    }

    pub fn single_divide(left: f32, right: f32) -> f32 {
        left / right
    }

    pub fn single_negate(value: f32) -> f32 {
        -value
    }

    pub fn single_literal() -> f32 {
        0.1f32
    }

    pub fn single_compound(mut value: f32, other: f32) -> f32 {
        value += other;
        value
    }

    pub fn double_add(left: f64, right: f64) -> f64 {
        left + right
    }

    pub fn increment(value: u8) -> u8 {
        value + 1
    }

    pub fn add_negative(value: i8) -> i8 {
        value + (-1)
    }

    pub fn wide_increment(value: u128) -> u128 {
        value + 1
    }

    pub fn shift_literal(value: u64) -> u64 {
        value << 32
    }

    pub fn compare_literal(value: u64) -> bool {
        value > 4294967296
    }

    pub fn chained_bitwise(value: u64) -> u64 {
        (value | 1) << 1
    }

    pub fn compare_then_cast(value: u8) -> u8 {
        (value > 0) as u8
    }

    pub fn compound_unit(mut value: u8) {
        value += 1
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
import { NumericOperations as Operations } from './dist/index.js';

assert.equal(Operations.add(254, 1), 255);
assert.throws(() => Operations.add(255, 1));

assert.equal(Operations.divide(-7, 2), -3);
assert.equal(Operations.remainder(-7, 2), -1);
assert.throws(() => Operations.divide(1, 0));
assert.throws(() => Operations.divide(-2147483648, -1));
assert.throws(() => Operations.remainder(-2147483648, -1));

assert.equal(Operations.negate(-42n), 42n);
assert.throws(() => Operations.negate(-(1n << 63n)));
assert.equal(Operations.minimum(), -128);

const maximum = (1n << 128n) - 1n;

assert.equal(Operations.complement(0n), maximum);
assert.equal(Operations.complement(maximum), 0n);
assert.equal(Operations.signed_complement(0), -1);
assert.equal(Operations.signed_complement(-128), 127);

const high = 1n << 63n;

assert.equal(Operations.intersection(high | 1n, high), high);
assert.equal(Operations.union(high, 1n), high | 1n);
assert.equal(Operations.difference(high | 1n, high), 1n);

assert.equal(Operations.shift_left(1n, 127), 1n << 127n);
assert.equal(Operations.shift_left(maximum, 1), maximum - 1n);
assert.equal(Operations.shift_right(-3n, 1), -2n);
assert.equal(Operations.shift_right(-(1n << 127n), 127), -1n);

assert.equal(Operations.narrow_shift(128, 1), 0);
assert.equal(Operations.narrow_shift(255, 1), 254);
assert.throws(() => Operations.narrow_shift(1, 8));
assert.throws(() => Operations.shift_left(1n, 128));

assert.equal(
  Operations.pointer_shift(pointer(1), pointerBits - 1),
  pointer(1n << BigInt(pointerBits - 1)),
);
assert.throws(() => Operations.pointer_shift(pointer(1), pointerBits));

assert.equal(Operations.compound(1n, 2n, 3), 24n);

assert.equal(Operations.less_than(-(1n << 127n), 0n), true);
assert.equal(Operations.less_than(1n << 100n, 1n << 99n), false);

const a = Math.fround(0.1);
const b = Math.fround(0.2);

assert.equal(Operations.single_add(a, b), Math.fround(a + b));
assert.equal(Operations.single_compound(a, b), Math.fround(a + b));
assert.equal(Operations.single_divide(1, 3), Math.fround(1 / 3));
assert.equal(Operations.single_divide(1, 0), Infinity);
assert.ok(Number.isNaN(Operations.single_divide(0, 0)));

assert.ok(Object.is(Operations.single_negate(0), -0));
assert.ok(Object.is(Operations.single_negate(-0), 0));
assert.equal(Operations.single_literal(), Math.fround(0.1));

assert.equal(Operations.double_add(0.1, 0.2), 0.1 + 0.2);

assert.equal(Operations.increment(254), 255);
assert.throws(() => Operations.increment(255));

assert.equal(Operations.add_negative(-127), -128);
assert.throws(() => Operations.add_negative(-128));

assert.equal(Operations.wide_increment(1n << 100n), (1n << 100n) + 1n);
assert.equal(Operations.shift_literal(1n), 1n << 32n);
assert.equal(Operations.compare_literal(1n << 32n), false);
assert.equal(Operations.compare_literal((1n << 32n) + 1n), true);

assert.equal(Operations.chained_bitwise(2n), 6n);
assert.equal(Operations.compare_then_cast(0), 0);
assert.equal(Operations.compare_then_cast(1), 1);

assert.throws(() => Operations.add(1n, 2));
assert.throws(() => Operations.add("1", 2));
assert.throws(() => Operations.union(1, 2n));
assert.throws(() => Operations.shift_left(1, 2));
"#
            .replace("__RUST_POINTER_BITS__", &usize::BITS.to_string()),
        ],
    );

    TestEnvironment::assert_success(&output);
}

#[test]
fn displays_floats_as_rust_does() {
    let environment = TestEnvironment::prepare(&["rust", "cargo", "library"]);

    environment.write(
        "src/lib.rs",
        r#"
pub struct Operations;

impl Operations {

    pub fn show(value: f64) -> String {
        value.to_string()
    }

    pub fn debug(value: f64) {
        println!("{:?}", value);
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

assert.equal(Operations.show(-0), '-0');
assert.equal(Operations.show(1e21), '1000000000000000000000');
const lines = [];
console.log = (line) => lines.push(line);
Operations.debug(1);
Operations.debug(1e16);
assert.deepEqual(lines, ['1.0', '1e16']);
"#,
    );
}
