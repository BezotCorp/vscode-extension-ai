mod common;

use crate::common::TestEnvironment;

const MANIFEST: &str = r#"[package]
name = "order-application"
version.workspace = true
edition.workspace = true

[dependencies]
core_domain = { package = "order-domain", path = "../domain" }
"#;

fn workspace(application: &str) -> TestEnvironment {
    let environment = TestEnvironment::prepare(&["rust", "cargo", "workspace"]);
    let domain = environment.read("domain/src/lib.rs");

    environment.write(
        "domain/src/lib.rs",
        &format!("{domain}\npub struct Marker;\n"),
    );
    environment.write("application/Cargo.toml", MANIFEST);
    environment.write("application/src/lib.rs", application);
    environment.configure(&[
        ("domain", "generated/domain"),
        ("application", "generated/application"),
    ]);

    environment
}

#[test]
fn resolves_aliases_and_separates_homonymous_declarations() {
    let environment = workspace(
        r#"
use core_domain::OrderLine as Line;

pub struct Marker {
    pub flag: bool,
}

pub struct Reader;

impl Reader {
    pub fn quantity(line: Line) -> u32 {
        line.quantity
    }

    pub fn valid(line: Line) -> bool {
        line.total_cents().is_ok()
    }
}
"#,
    );

    environment.generate();
    environment.check();
    environment.link_generated_dependencies("generated/domain", &["generated/domain"]);
    environment.link_generated_dependencies("generated/application", &["generated/domain"]);
    environment.build_typescript("generated/domain");
    environment.build_typescript("generated/application");
    environment.assert_script(
        "generated/application",
        r#"
import assert from 'node:assert/strict';
import { Reader } from './dist/index.js';
import { OrderLine, u32 } from 'order-domain';

const line = new OrderLine({ product_id: 'p', quantity: u32(2), unit_price_cents: u32(3) });

assert.equal(Reader.quantity(line), 2);
assert.equal(Reader.valid(line), true);
"#,
    );
}

#[test]
fn rejects_names_the_dependency_does_not_export() {
    let environment =
        workspace("use core_domain::Missing;\n\npub struct Holder {\n    pub value: Missing,\n}\n");

    environment.assert_rejection("generate", "not exported by dependency");
}
