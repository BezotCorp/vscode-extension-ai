mod common;

use crate::common::TestEnvironment;

#[test]
fn preserves_generic_parameter_order() {
    let environment = TestEnvironment::prepare(&["rust", "cargo", "library"]);

    environment.write(
        "src/lib.rs",
        r#"
pub struct Pair<Z, A> {
    pub first: Z,
    pub second: A,
}

pub enum Choice<Z, A> {
    First(Z),
    Second(A),
}

pub type Ordered<Z, A> = Pair<Z, A>;
"#,
    );

    environment.configure(&[(".", "generated")]);
    environment.generate();
    environment.check();

    for (file, name) in [
        ("pair", "Pair"),
        ("choice", "Choice"),
        ("ordered", "Ordered"),
    ] {
        let generated = environment.read(&format!("generated/src/{file}.ts"));

        assert!(
            generated.contains(&format!("export type {name}<Z, A>")),
            "generic parameter order changed: {generated}",
        );
    }

    environment.build_typescript("generated");
}
