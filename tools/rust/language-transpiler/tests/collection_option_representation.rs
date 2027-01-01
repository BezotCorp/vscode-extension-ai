mod common;

use crate::common::TestEnvironment;

fn reject_operation(parameter: &str, expression: &str, operation: &str) {
    let environment = TestEnvironment::prepare(&["rust", "cargo", "library"]);

    environment.write(
        "src/lib.rs",
        &format!(
            r#"
use std::collections::{{HashMap, BTreeMap}};

pub type OptionalValue = Option<bool>;

pub struct Collections;

impl Collections {{
    pub fn inspect(mut values: {parameter}) -> bool {{
        let _result = {expression};
        true
    }}
}}
"#,
        ),
    );

    environment.configure(&[(".", "generated")]);

    let output = environment.execute("generate");

    TestEnvironment::assert_failure(&output);

    let diagnostics = format!(
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );

    assert!(
        diagnostics.contains(operation)
            && diagnostics.contains("Option payload cannot share the null representation of None"),
        "{diagnostics}",
    );
}

#[test]
fn rejects_ambiguous_vector_operations() {
    for (expression, operation) in [
        ("values.get(0usize)", "Vec::get"),
        ("values.first()", "Vec::first"),
        ("values.last()", "Vec::last"),
        ("values.pop()", "Vec::pop"),
    ] {
        reject_operation("Vec<OptionalValue>", expression, operation);
    }
}

#[test]
fn rejects_ambiguous_map_operations() {
    for map in ["HashMap", "BTreeMap"] {
        let parameter = format!("{map}<String, OptionalValue>");

        for (expression, method) in [
            ("values.get(\"key\")", "get"),
            ("values.insert(String::from(\"key\"), None)", "insert"),
            ("values.remove(\"key\")", "remove"),
        ] {
            reject_operation(&parameter, expression, &format!("{map}::{method}"));
        }
    }
}

#[test]
fn rejects_ambiguous_iterator_operations() {
    for (expression, operation) in [
        ("values.iter().next()", "RustIterator::next"),
        ("values.iter().find(|_| true)", "RustIterator::find"),
    ] {
        reject_operation("Vec<OptionalValue>", expression, operation);
    }
}

#[test]
fn preserves_collections_with_nullable_elements() {
    let environment = TestEnvironment::prepare(&["rust", "cargo", "library"]);

    environment.write(
        "src/lib.rs",
        r#"
use std::collections::{HashMap, BTreeMap};

pub type OptionalValue = Option<bool>;

pub struct Collections;

impl Collections {
    pub fn vector(values: Vec<OptionalValue>) -> Vec<OptionalValue> {
        values
    }

    pub fn hash_map(
        values: HashMap<String, OptionalValue>,
    ) -> HashMap<String, OptionalValue> {
        values
    }

    pub fn tree_map(
        values: BTreeMap<String, OptionalValue>,
    ) -> BTreeMap<String, OptionalValue> {
        values
    }

    pub fn count(values: Vec<OptionalValue>) -> usize {
        values.iter().count()
    }

    pub fn contains(
        values: HashMap<String, OptionalValue>,
        key: String,
    ) -> bool {
        values.contains_key(&key)
    }
}
"#,
    );

    environment.configure(&[(".", "generated")]);
    environment.generate();
    environment.check();
}
