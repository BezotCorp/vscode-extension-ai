mod common;

use crate::common::TestEnvironment;

#[test]
fn keeps_source_names_apart_from_generated_names() {
    let environment = TestEnvironment::prepare(&["rust", "cargo", "library"]);

    environment.write(
        "src/lib.rs",
        r#"
pub struct Operations;

impl Operations {
    pub fn get_value() -> bool {
        true
    }

    #[allow(non_snake_case)]
    pub fn getValue() -> bool {
        false
    }

    pub fn shadowing(__rust_match_0: bool, usize: bool, rustOptionUnwrap: Option<bool>) -> bool {
        match rustOptionUnwrap {
            Some(value) => value && usize,
            None => __rust_match_0,
        }
    }

    pub fn question(__rust_result: Option<bool>) -> Option<bool> {
        let value = __rust_result?;

        Some(!value)
    }

    pub fn r#default(r#type: bool) -> bool {
        r#type
    }

    pub fn literal() -> String {
        "rustLen( u8. NodeTcpListener".to_owned()
    }

    pub fn member() -> bool {
        Operations::usize()
    }

    pub fn usize() -> bool {
        true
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

assert.equal(Operations.get_value(), true);
assert.equal(Operations.getValue(), false);
assert.equal(Operations.shadowing(true, true, null), true);
assert.equal(Operations.shadowing(true, false, true), false);
assert.equal(Operations.question(true), false);
assert.equal(Operations.question(null), null);
assert.equal(Operations.default(true), true);
assert.equal(Operations.literal(), 'rustLen( u8. NodeTcpListener');
assert.equal(Operations.member(), true);
"#,
    );
}

#[test]
fn keeps_bindings_named_like_runtime_helpers() {
    let environment = TestEnvironment::prepare(&["rust", "cargo", "library"]);

    environment.write(
        "src/lib.rs",
        r#"
pub struct Operations;

impl Operations {

    pub fn check(rustDisplayFloat: f64, rustBTreeOrder: bool) -> String {
        if rustBTreeOrder {
            rustDisplayFloat.to_string()
        } else {
            "".to_owned()
        }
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

assert.equal(Operations.check(2.5, true), '2.5');
"#,
    );
}

#[test]
fn accepts_types_named_like_typescript_globals() {
    let environment = TestEnvironment::prepare(&["rust", "cargo", "library"]);

    environment.write(
        "src/lib.rs",
        r#"
pub struct Map;

impl Map {
    pub fn ready() -> bool {
        true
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
import * as generated from './dist/index.js';
assert.equal(Object.values(generated).some((value) => value.ready?.()), true);
"#,
    );
}
