use std::{error::Error, fs, io::ErrorKind, path::Path};

use serde_json::{Map, Value, json};

/*
 * The package.json of a generated package, whatever its language.
 * The package owns its SemVer version: regeneration keeps the one
 * already present in the output directory.
 */
pub(crate) struct PackageJson {
    root: Map<String, Value>,
    dependencies: Map<String, Value>,
}

impl PackageJson {
    pub(crate) fn new(name: String, private: bool, output: &Path) -> Result<Self, Box<dyn Error>> {
        let mut package = Self {
            root: Map::new(),
            dependencies: Map::new(),
        };

        package.set("name", Value::String(name));
        package.set("version", Value::String(Self::existing_version(output)?));
        package.set("private", Value::Bool(private));

        Ok(package)
    }

    pub(crate) fn set(&mut self, key: &str, value: Value) {
        self.root.insert(key.to_owned(), value);
    }

    pub(crate) fn set_library_entry(&mut self, path: &str) {
        self.set("exports", json!({ ".": { "default": path } }));
        self.set("main", Value::String(path.to_owned()));
    }

    pub(crate) fn add_export_condition(&mut self, condition: &str, path: &str) {
        if let Some(exports) = self.root.get_mut("exports") {
            exports["."][condition] = Value::String(path.to_owned());
        }
    }

    pub(crate) fn set_executable(&mut self, name: &str, path: &str) {
        self.set("bin", json!({ (name): path }));
    }

    pub(crate) fn add_dependency(&mut self, name: &str, specifier: String) {
        self.dependencies
            .insert(name.to_owned(), Value::String(specifier));
    }

    pub(crate) fn render(mut self) -> Result<String, Box<dyn Error>> {
        if !self.dependencies.is_empty() {
            let dependencies = std::mem::take(&mut self.dependencies);

            self.set("dependencies", Value::Object(dependencies));
        }

        Ok(format!(
            "{}\n",
            serde_json::to_string_pretty(&Value::Object(self.root))?,
        ))
    }

    fn existing_version(output: &Path) -> Result<String, Box<dyn Error>> {
        let path = output.join("package.json");

        let content = match fs::read_to_string(&path) {
            Ok(content) => content,
            Err(error) if error.kind() == ErrorKind::NotFound => {
                return Ok("0.1.0".to_owned());
            }
            Err(error) => return Err(error.into()),
        };

        let package: Value = serde_json::from_str(&content)?;

        package
            .get("version")
            .and_then(Value::as_str)
            .filter(|version| !version.trim().is_empty())
            .map(str::to_owned)
            .ok_or_else(|| format!("missing package version in {}", path.display()).into())
    }
}
