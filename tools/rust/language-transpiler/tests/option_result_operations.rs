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

assert.deepEqual(Operations.option_error(false), { Ok: false });
assert.deepEqual(Operations.option_error(null), { Err: 'missing' });

assert.equal(Operations.option_fallback(false), false);
assert.equal(Operations.option_fallback(null), true);

assert.equal(Operations.option_filter(true), true);
assert.equal(Operations.option_filter(false), null);
assert.equal(Operations.option_filter(null), null);

assert.equal(Operations.option_and_then(true), false);
assert.equal(Operations.option_and_then(null), null);

assert.equal(Operations.option_or_else(false), false);
assert.equal(Operations.option_or_else(null), true);
assert.equal(Operations.option_or(false), false);
assert.equal(Operations.option_or(null), true);

assert.equal(Operations.result_fallback({ Ok: false }), false);
assert.equal(Operations.result_fallback({ Err: 'failure' }), true);

assert.deepEqual(Operations.result_recover({ Ok: false }), { Ok: false });
assert.deepEqual(Operations.result_recover({ Err: 'failure' }), { Ok: true });

assert.equal(Operations.result_ok({ Ok: false }), true);
assert.equal(Operations.result_ok({ Err: 'failure' }), false);
assert.equal(Operations.result_err({ Ok: false }), false);
assert.equal(Operations.result_err({ Err: 'failure' }), true);

assert.equal(Operations.string_length('abc'), 3n);
assert.equal(Operations.string_length('é'), 2n);
assert.equal(Operations.string_length('😀'), 4n);

// A successful value must not evaluate the alternative.
// Accessing an empty vector would otherwise fail.
assert.equal(Operations.lazy_option(false, []), false);
assert.equal(Operations.lazy_option(null, [true]), true);
assert.throws(() => Operations.lazy_option(null, []));

assert.deepEqual(
  Operations.lazy_option_error(false, []),
  { Ok: false },
);
assert.deepEqual(
  Operations.lazy_option_error(null, ['missing']),
  { Err: 'missing' },
);
assert.throws(() => Operations.lazy_option_error(null, []));

assert.equal(Operations.lazy_result({ Ok: false }, []), false);
assert.equal(
  Operations.lazy_result({ Err: 'failure' }, [true]),
  true,
);
assert.throws(
  () => Operations.lazy_result({ Err: 'failure' }, []),
);

assert.equal(Operations.option_and_then_none(true), null);
assert.equal(Operations.option_and_then_none(false), null);
assert.equal(Operations.option_and_then_none(null), null);

assert.equal(Operations.option_or_else_none(false), false);
assert.equal(Operations.option_or_else_none(null), null);

assert.deepEqual(
  Operations.result_recover_error({ Err: 'original' }),
  { Err: 'original' },
);
assert.deepEqual(
  Operations.result_recover_error({ Ok: false }),
  { Ok: false },
);

assert.equal(Operations.option_match(true), true);
assert.equal(Operations.option_match(false), false);
assert.equal(Operations.option_match(null), true);

assert.equal(Operations.option_number(0), 0);
assert.equal(Operations.option_number(null), 42);
assert.equal(Operations.option_string(''), '');
assert.equal(Operations.option_string(null), 'fallback');

assert.equal(Operations.string_length(''), 0n);
assert.equal(Operations.string_length('aé😀'), 7n);
assert.equal(Operations.string_length('e\u0301'), 3n);
"#,
        ],
    );

    TestEnvironment::assert_success(&output);
}

#[test]
fn propagates_aliased_error_types() {
    let environment = TestEnvironment::prepare(&["rust", "cargo", "library"]);

    environment.write(
        "src/lib.rs",
        r#"
pub struct Failure;
pub type Outcome = Result<bool, Failure>;
pub struct Operations;

impl Operations {

    pub fn run(value: Outcome) -> Result<bool, Failure> {
        let value = value?;
        Ok(!value)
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


"#,
    );
}

#[test]
fn rejects_propagation_of_unknown_operations() {
    let environment = TestEnvironment::prepare(&["rust", "cargo", "library"]);

    environment.write(
        "src/lib.rs",
        r#"
pub struct Operations;

impl Operations {

    pub fn run() -> Result<bool, std::io::Error> {
        let value = mystery()?;
        Ok(value)
    }

}
"#,
    );

    environment.configure(&[(".", "generated")]);
    environment.assert_rejection("generate", "mystery");

    assert!(!environment.path("generated").exists());
}
