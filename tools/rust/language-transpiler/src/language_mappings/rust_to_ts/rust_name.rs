use crate::ecosystem_rust::RustIdentifier;

/* How a name written in Rust source is read on the TypeScript side. */
pub(crate) trait RustName {
    fn method_name(&self) -> String;
}

impl RustName for str {
    fn method_name(&self) -> String {
        let mut output = String::new();
        let mut uppercase = false;

        for character in self.source_name().chars() {
            if character == '_' {
                uppercase = true;

                continue;
            }

            if uppercase {
                output.extend(character.to_uppercase());

                uppercase = false;
            } else {
                output.push(character);
            }
        }

        output
    }
}
