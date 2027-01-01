mod common;

use crate::common::TestEnvironment;

#[test]
fn writes_enum_values_as_declared() {
    let environment = TestEnvironment::prepare(&["rust", "cargo", "library"]);

    environment.write(
        "src/lib.rs",
        r#"
#[derive(serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    FullyReady,
    WaitingFor(bool),
}

#[derive(serde::Serialize)]
#[serde(tag = "kind", content = "data")]
pub enum Event {
    #[serde(rename = "started-now")]
    Started,
    Stopped(bool),
}

pub struct Operations;

impl Operations {
    pub fn ready() -> State {
        State::FullyReady
    }

    pub fn waiting(value: bool) -> State {
        State::WaitingFor(value)
    }

    pub fn is_ready(state: State) -> bool {
        match state {
            State::FullyReady => true,
            State::WaitingFor(_) => false,
        }
    }

    pub fn started() -> Event {
        Event::Started
    }

    pub fn stopped(value: bool) -> Event {
        Event::Stopped(value)
    }

    pub fn reason(event: Event) -> bool {
        match event {
            Event::Stopped(value) => value,
            Event::Started => false,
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

assert.equal(Operations.ready(), 'fully_ready');
assert.deepEqual(Operations.waiting(true), { waiting_for: true });
assert.equal(Operations.is_ready(Operations.ready()), true);
assert.equal(Operations.is_ready(Operations.waiting(false)), false);
assert.deepEqual(Operations.started(), { kind: 'started-now' });
assert.deepEqual(Operations.stopped(true), { kind: 'Stopped', data: true });
assert.equal(Operations.reason(Operations.stopped(true)), true);
assert.equal(Operations.reason(Operations.started()), false);
"#,
    );
}

#[test]
fn rejects_nested_option_from_mapping() {
    let environment = TestEnvironment::prepare(&["rust", "cargo", "library"]);

    environment.write(
        "src/lib.rs",
        r#"
pub struct Operations;

impl Operations {

    pub fn nested(value: Option<bool>) -> bool {
        let mapped = value.map(|item| Some(item));
        true
    }

}
"#,
    );

    environment.configure(&[(".", "generated")]);
    environment.assert_rejection(
        "generate",
        "Option payload cannot share the null representation",
    );

    assert!(!environment.path("generated").exists());
}

#[test]
fn rejects_colliding_serialized_variants() {
    let environment = TestEnvironment::prepare(&["rust", "cargo", "library"]);

    environment.write(
        "src/lib.rs",
        r#"
use serde::Serialize;

#[derive(Serialize)]
pub enum State {
    #[serde(rename = "same")]
    First,
    #[serde(rename = "same")]
    Second,
}
"#,
    );

    environment.configure(&[(".", "generated")]);
    environment.assert_rejection("generate", "duplicate serialized enum variant");

    assert!(!environment.path("generated").exists());
}
