mod common;

use crate::common::TestEnvironment;

#[test]
fn prefers_declared_methods_over_standard_ones() {
    let environment = TestEnvironment::prepare(&["rust", "cargo", "library"]);

    environment.write(
        "src/lib.rs",
        r#"
pub struct Basket {
    pub count: bool,
}

impl Basket {
    pub fn new(count: bool) -> Self {
        Self { count }
    }

    pub fn len(&self) -> bool {
        self.count
    }

    pub fn unwrap(&self) -> bool {
        !self.count
    }

    pub fn is_empty(&self) -> bool {
        self.len()
    }
}

pub struct Operations;

impl Operations {
    pub fn inspect(basket: Basket) -> bool {
        basket.len() && !basket.unwrap() && basket.is_empty()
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
import { Basket, Operations } from './dist/index.js';

assert.equal(Operations.inspect(Basket.new(true)), true);
assert.equal(Operations.inspect(Basket.new(false)), false);
"#,
    );
}

#[test]
fn rejects_standard_method_on_custom_type() {
    let environment = TestEnvironment::prepare(&["rust", "cargo", "library"]);

    environment.write(
        "src/lib.rs",
        r#"
pub struct Basket;

impl Basket {
    pub fn inspect(other: Basket) -> usize {
        other.len()
    }
}
"#,
    );

    environment.configure(&[(".", "generated")]);
    environment.assert_rejection("generate", "unsupported method on Rust type: Basket::len");

    assert!(!environment.path("generated").exists());
}

#[test]
fn rejects_unresolved_associated_function() {
    let environment = TestEnvironment::prepare(&["rust", "cargo", "library"]);

    environment.write(
        "src/lib.rs",
        r#"
pub struct Operations;

impl Operations {

    pub fn text() -> String {
        String::new()
    }

}
"#,
    );

    environment.configure(&[(".", "generated")]);
    environment.assert_rejection("generate", "unresolved Rust path");

    assert!(!environment.path("generated").exists());
}

#[test]
fn rejects_unresolved_types() {
    let environment = TestEnvironment::prepare(&["rust", "cargo", "library"]);

    environment.write(
        "src/lib.rs",
        r#"
pub struct Operations;

impl Operations {

    pub fn inspect(value: missing::Thing) -> bool {
        true
    }

}
"#,
    );

    environment.configure(&[(".", "generated")]);
    environment.assert_rejection("generate", "unresolved Rust type");

    assert!(!environment.path("generated").exists());
}

#[test]
fn keeps_homonyms_of_distinct_modules_apart() {
    let environment = TestEnvironment::prepare(&["rust", "cargo", "library"]);

    environment.write(
        "src/lib.rs",
        r#"
mod database;
mod network;

pub struct Operations;

impl Operations {
    pub fn open() -> bool {
        let first = network::Connection::new(true);
        let second = database::Connection::new(false);

        first.is_remote() && !second.is_remote()
    }
}
"#,
    );

    environment.write(
        "src/network.rs",
        r#"
pub struct Connection {
    remote: bool,
}

impl Connection {
    pub fn new(remote: bool) -> Self {
        Self { remote }
    }

    pub fn is_remote(&self) -> bool {
        self.remote
    }
}
"#,
    );

    environment.write(
        "src/database.rs",
        r#"
pub struct Connection {
    remote: bool,
}

impl Connection {
    pub fn new(remote: bool) -> Connection {
        Connection { remote }
    }

    pub fn is_remote(&self) -> bool {
        self.remote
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

assert.equal(Operations.open(), true);
"#,
    );
}

#[test]
fn respects_lexical_binding_scopes() {
    let environment = TestEnvironment::prepare(&["rust", "cargo", "library"]);

    environment.write(
        "src/lib.rs",
        r#"
mod helpers;

use helpers::Answer;

pub struct Operations;

impl Operations {
    #[allow(non_snake_case)]
    pub fn scoped(flag: bool) -> bool {
        let first = Answer::yes();

        let inner = {
            let Answer = flag;
            Answer
        };

        first && inner == flag && Answer::yes()
    }
}
"#,
    );

    environment.write(
        "src/helpers.rs",
        r#"
pub struct Answer;

impl Answer {
    pub fn yes() -> bool {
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

assert.equal(Operations.scoped(true), true);
assert.equal(Operations.scoped(false), true);
"#,
    );
}
