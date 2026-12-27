mod common;

use crate::common::TestEnvironment;

#[test]
fn preserves_option_and_result_operations() {
    let environment = TestEnvironment::prepare(&["rust", "cargo", "library"]);

    environment.write(
        "src/lib.rs",
        r#"
pub struct Operations;

impl Operations {
    pub fn option_error(value: Option<bool>) -> Result<bool, String> {
        value.ok_or_else(|| "missing".to_owned())
    }

    pub fn option_fallback(value: Option<bool>) -> bool {
        value.unwrap_or_else(|| true)
    }

    pub fn option_filter(value: Option<bool>) -> Option<bool> {
        value.filter(|item| *item)
    }

    pub fn option_and_then(value: Option<bool>) -> Option<bool> {
        value.and_then(|item| Some(!item))
    }

    pub fn option_or_else(value: Option<bool>) -> Option<bool> {
        value.or_else(|| Some(true))
    }

    pub fn option_or(value: Option<bool>) -> Option<bool> {
        value.or(Some(true))
    }

    pub fn result_fallback(value: Result<bool, String>) -> bool {
        value.unwrap_or_else(|_| true)
    }

    pub fn result_recover(value: Result<bool, String>) -> Result<bool, String> {
        value.or_else(|_| Ok(true))
    }

    pub fn result_ok(value: Result<bool, String>) -> bool {
        value.is_ok()
    }

    pub fn result_err(value: Result<bool, String>) -> bool {
        value.is_err()
    }

    pub fn string_length(value: String) -> usize {
        value.len()
    }

    pub fn lazy_option(value: Option<bool>, alternatives: Vec<bool>) -> bool {
        value.unwrap_or_else(|| alternatives[0])
    }

    pub fn lazy_option_error(
        value: Option<bool>,
        alternatives: Vec<String>,
    ) -> Result<bool, String> {
        value.ok_or_else(|| alternatives[0].clone())
    }

    pub fn lazy_result(
        value: Result<bool, String>,
        alternatives: Vec<bool>,
    ) -> bool {
        value.unwrap_or_else(|_| alternatives[0])
    }

    pub fn option_and_then_none(value: Option<bool>) -> Option<bool> {
        value.and_then(|_| None)
    }

    pub fn option_or_else_none(value: Option<bool>) -> Option<bool> {
        value.or_else(|| None)
    }

    pub fn result_recover_error(
        value: Result<bool, String>,
    ) -> Result<bool, String> {
        value.or_else(|error| Err(error))
    }

    pub fn option_match(value: Option<bool>) -> bool {
        match value {
            Some(item) => item,
            None => true,
        }
    }

    pub fn option_number(value: Option<u32>) -> u32 {
        value.unwrap_or(42u32)
    }

    pub fn option_string(value: Option<String>) -> String {
        value.unwrap_or("fallback".to_owned())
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

assert.deepEqual(Operations.optionError(false), { Ok: false });
assert.deepEqual(Operations.optionError(null), { Err: 'missing' });

assert.equal(Operations.optionFallback(false), false);
assert.equal(Operations.optionFallback(null), true);

assert.equal(Operations.optionFilter(true), true);
assert.equal(Operations.optionFilter(false), null);
assert.equal(Operations.optionFilter(null), null);

assert.equal(Operations.optionAndThen(true), false);
assert.equal(Operations.optionAndThen(null), null);

assert.equal(Operations.optionOrElse(false), false);
assert.equal(Operations.optionOrElse(null), true);
assert.equal(Operations.optionOr(false), false);
assert.equal(Operations.optionOr(null), true);

assert.equal(Operations.resultFallback({ Ok: false }), false);
assert.equal(Operations.resultFallback({ Err: 'failure' }), true);

assert.deepEqual(Operations.resultRecover({ Ok: false }), { Ok: false });
assert.deepEqual(Operations.resultRecover({ Err: 'failure' }), { Ok: true });

assert.equal(Operations.resultOk({ Ok: false }), true);
assert.equal(Operations.resultOk({ Err: 'failure' }), false);
assert.equal(Operations.resultErr({ Ok: false }), false);
assert.equal(Operations.resultErr({ Err: 'failure' }), true);

assert.equal(Operations.stringLength('abc'), 3n);
assert.equal(Operations.stringLength('é'), 2n);
assert.equal(Operations.stringLength('😀'), 4n);

// A successful value must not evaluate the alternative.
// Accessing an empty vector would otherwise fail.
assert.equal(Operations.lazyOption(false, []), false);
assert.equal(Operations.lazyOption(null, [true]), true);
assert.throws(() => Operations.lazyOption(null, []));

assert.deepEqual(
  Operations.lazyOptionError(false, []),
  { Ok: false },
);
assert.deepEqual(
  Operations.lazyOptionError(null, ['missing']),
  { Err: 'missing' },
);
assert.throws(() => Operations.lazyOptionError(null, []));

assert.equal(Operations.lazyResult({ Ok: false }, []), false);
assert.equal(
  Operations.lazyResult({ Err: 'failure' }, [true]),
  true,
);
assert.throws(
  () => Operations.lazyResult({ Err: 'failure' }, []),
);

assert.equal(Operations.optionAndThenNone(true), null);
assert.equal(Operations.optionAndThenNone(false), null);
assert.equal(Operations.optionAndThenNone(null), null);

assert.equal(Operations.optionOrElseNone(false), false);
assert.equal(Operations.optionOrElseNone(null), null);

assert.deepEqual(
  Operations.resultRecoverError({ Err: 'original' }),
  { Err: 'original' },
);
assert.deepEqual(
  Operations.resultRecoverError({ Ok: false }),
  { Ok: false },
);

assert.equal(Operations.optionMatch(true), true);
assert.equal(Operations.optionMatch(false), false);
assert.equal(Operations.optionMatch(null), true);

assert.equal(Operations.optionNumber(0), 0);
assert.equal(Operations.optionNumber(null), 42);
assert.equal(Operations.optionString(''), '');
assert.equal(Operations.optionString(null), 'fallback');

assert.equal(Operations.stringLength(''), 0n);
assert.equal(Operations.stringLength('aé😀'), 7n);
assert.equal(Operations.stringLength('e\u0301'), 3n);
"#,
        ],
    );

    TestEnvironment::assert_success(&output);
}
