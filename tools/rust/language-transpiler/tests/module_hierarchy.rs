mod common;

use crate::common::TestEnvironment;

#[test]
fn compiles_only_the_declared_active_modules() {
    let environment = TestEnvironment::prepare(&["rust", "cargo", "library"]);

    environment.write(
        "src/lib.rs",
        r#"
mod inner;

pub use self::inner::Visible;

#[cfg(test)]
mod tests;

#[cfg(any())]
pub struct Disabled;
"#,
    );

    environment.write(
        "src/inner.rs",
        r#"
pub struct Visible;

impl Visible {
    pub fn answer() -> bool {
        true
    }

    #[cfg(test)]
    pub fn only_in_tests() -> bool {
        false
    }
}

pub struct Hidden;

impl Hidden {
    pub fn answer() -> bool {
        false
    }
}
"#,
    );

    environment.write("src/orphan.rs", r#"this is not Rust"#);

    environment.configure(&[(".", "generated")]);
    environment.generate();
    environment.check();
    environment.build_typescript("generated");
    environment.assert_script(
        "generated",
        r#"
import assert from 'node:assert/strict';
import * as generated from './dist/index.js';

assert.equal(generated.Visible.answer(), true);
assert.equal(generated.Visible.only_in_tests, undefined);
assert.equal(generated.Hidden, undefined);
assert.equal(generated.Disabled, undefined);
"#,
    );
}

#[test]
fn rejects_feature_dependent_compilation() {
    let environment = TestEnvironment::prepare(&["rust", "cargo", "library"]);

    environment.write(
        "src/lib.rs",
        r#"
#[cfg(feature = "extra")]
pub struct Extra;
"#,
    );

    environment.configure(&[(".", "generated")]);
    environment.assert_rejection("generate", "depends on the build configuration");

    assert!(!environment.path("generated").exists());
}

#[test]
fn rejects_conditional_statements() {
    let environment = TestEnvironment::prepare(&["rust", "cargo", "library"]);

    environment.write(
        "src/lib.rs",
        r#"
pub struct Operations;

impl Operations {

    pub fn inspect() -> bool {
        #[cfg(unix)]
        let value = true;
        value
    }

}
"#,
    );

    environment.configure(&[(".", "generated")]);
    environment.assert_rejection("generate", "conditional compilation inside an item body");

    assert!(!environment.path("generated").exists());
}

#[test]
fn publishes_renamed_reexports() {
    let environment = TestEnvironment::prepare(&["rust", "cargo", "library"]);

    environment.write(
        "src/lib.rs",
        r#"
mod internal;

pub use internal::Connection as PublicConnection;
"#,
    );

    environment.write(
        "src/internal.rs",
        r#"
pub struct Connection;

impl Connection {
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
import { PublicConnection } from './dist/index.js';

assert.equal(PublicConnection.ready(), true);
"#,
    );
}

#[test]
fn rejects_configured_compilation_flags() {
    let environment = TestEnvironment::prepare(&["rust", "cargo", "library"]);

    environment.write(
        "src/lib.rs",
        r#"
#[cfg(unix)]
pub struct Operations;
"#,
    );

    environment.write(
        ".cargo/config.toml",
        r#"
[build]
rustflags = ["--cfg", "custom"]
"#,
    );

    environment.configure(&[(".", "generated")]);
    environment.assert_rejection("generate", "configur");

    assert!(!environment.path("generated").exists());
}
