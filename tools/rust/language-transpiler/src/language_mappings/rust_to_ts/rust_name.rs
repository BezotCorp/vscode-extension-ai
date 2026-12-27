/* How a name written in Rust source is read on the TypeScript side. */
pub(crate) trait RustName {
    fn source_name(&self) -> &str;

    fn method_name(&self) -> String;
}

impl RustName for str {
    fn source_name(&self) -> &str {
        self.strip_prefix("r#").unwrap_or(self)
    }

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
