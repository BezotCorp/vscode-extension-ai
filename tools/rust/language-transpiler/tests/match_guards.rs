mod common;

use crate::common::TestEnvironment;

#[test]
fn preserves_match_guard_order_and_bindings() {
    let environment = TestEnvironment::prepare(&["rust", "cargo", "library"]);

    environment.write(
        "src/lib.rs",
        r#"
pub enum Reading {
    Value(bool),
    Missing,
}

pub struct Classifier;

impl Classifier {
    pub fn classify(reading: Reading) -> String {
        match reading {
            Reading::Value(value) if value => "positive".to_owned(),
            Reading::Value(value) if !value => "negative".to_owned(),
            _ => "missing".to_owned(),
        }
    }

    pub fn guarded_wildcard(reading: Reading, enabled: bool) -> String {
        match reading {
            _ if enabled => "enabled".to_owned(),
            _ => "disabled".to_owned(),
        }
    }

    pub fn classify_statement(reading: Reading) -> String {
        let mut result = "missing".to_owned();

        match reading {
            Reading::Value(value) if value => {
                result = "positive".to_owned();
            }
            Reading::Value(_) => {
                result = "negative".to_owned();
            }
            _ => {}
        }

        result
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
import { Classifier } from './dist/index.js';

assert.equal(Classifier.classify({ Value: true }), 'positive');
assert.equal(Classifier.classify({ Value: false }), 'negative');
assert.equal(Classifier.classify('Missing'), 'missing');

assert.equal(Classifier.guarded_wildcard('Missing', true), 'enabled');
assert.equal(Classifier.guarded_wildcard('Missing', false), 'disabled');

assert.equal(Classifier.classify_statement({ Value: true }), 'positive');
assert.equal(Classifier.classify_statement({ Value: false }), 'negative');
assert.equal(Classifier.classify_statement('Missing'), 'missing');
"#,
        ],
    );

    TestEnvironment::assert_success(&output);
}
