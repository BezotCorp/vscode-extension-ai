mod common;

use crate::common::TestEnvironment;

#[test]
fn generates_default_values_for_integer_aliases_and_pointer_types() {
    let environment = TestEnvironment::prepare(&["rust", "cargo", "library"]);

    environment.write(
        "src/lib.rs",
        r#"
pub type Count = u32;

#[derive(Default)]
pub struct Settings {
    pub value: usize,
    pub offset: isize,
    pub count: Count,
}

impl Settings {
    pub fn value(&self) -> usize {
        self.value
    }
}
"#,
    );

    environment.configure(&[(".", "generated")]);

    environment.generate();
    environment.check();

    let output = environment.execute_node(
        "generated",
        &[
            "--input-type=module",
            "-e",
            r#"
import assert from "node:assert/strict";
import { Settings } from "./dist/index.js";

const settings = Settings.default();

assert.equal(Number(settings.value()), 0);
assert.equal(Number(settings.offset), 0);
assert.equal(settings.count, 0);
"#,
        ],
    );

    TestEnvironment::assert_success(&output);
}
