pub(crate) trait TypeScriptText {
    fn is_typescript_identifier(&self) -> bool;

    fn is_reserved_typescript_identifier(&self) -> bool;

    fn snake_case(&self) -> String;

    fn typescript_property_name(&self) -> String;

    fn typescript_string_literal(&self) -> String;

    fn replace_identifier(&self, from: &str, to: &str) -> String;
}

impl TypeScriptText for str {
    fn is_typescript_identifier(&self) -> bool {
        let mut characters = self.chars();

        let Some(first) = characters.next() else {
            return false;
        };

        (first == '_' || first == '$' || first.is_ascii_alphabetic())
            && characters.all(|character| {
                character == '_' || character == '$' || character.is_ascii_alphanumeric()
            })
    }

    fn is_reserved_typescript_identifier(&self) -> bool {
        matches!(
            self,
            "arguments"
                | "eval"
                | "await"
                | "yield"
                | "break"
                | "case"
                | "catch"
                | "class"
                | "const"
                | "continue"
                | "debugger"
                | "default"
                | "delete"
                | "do"
                | "else"
                | "enum"
                | "export"
                | "extends"
                | "false"
                | "finally"
                | "for"
                | "function"
                | "if"
                | "implements"
                | "import"
                | "in"
                | "instanceof"
                | "interface"
                | "let"
                | "new"
                | "null"
                | "package"
                | "private"
                | "protected"
                | "public"
                | "return"
                | "static"
                | "super"
                | "switch"
                | "this"
                | "throw"
                | "true"
                | "try"
                | "typeof"
                | "var"
                | "void"
                | "while"
                | "with"
                | "undefined"
                | "process"
                | "console"
                | "BigInt"
                | "Number"
                | "String"
                | "Array"
                | "Map"
                | "Set"
                | "Error"
                | "TextEncoder"
        )
    }

    fn snake_case(&self) -> String {
        let mut output = String::new();

        for (index, character) in self.chars().enumerate() {
            if character.is_uppercase() {
                if index != 0 {
                    output.push('_');
                }

                output.extend(character.to_lowercase());
            } else {
                output.push(character);
            }
        }

        output
    }

    fn typescript_property_name(&self) -> String {
        let mut characters = self.chars();

        let valid = match characters.next() {
            Some(first) if first == '_' || first == '$' || first.is_ascii_alphabetic() => {
                characters.all(|character| {
                    character == '_' || character == '$' || character.is_ascii_alphanumeric()
                })
            }

            _ => false,
        };

        if valid {
            self.to_owned()
        } else {
            self.typescript_string_literal()
        }
    }

    fn typescript_string_literal(&self) -> String {
        serde_json::to_string(self).expect("string serialization cannot fail")
    }

    fn replace_identifier(&self, from: &str, to: &str) -> String {
        let mut output = String::new();
        let mut identifier = String::new();

        let flush = |identifier: &mut String, output: &mut String| {
            if identifier == from {
                output.push_str(to);
            } else {
                output.push_str(identifier);
            }

            identifier.clear();
        };

        for character in self.chars() {
            if character == '_' || character == '$' || character.is_alphanumeric() {
                identifier.push(character);
            } else {
                flush(&mut identifier, &mut output);
                output.push(character);
            }
        }

        flush(&mut identifier, &mut output);

        output
    }
}
