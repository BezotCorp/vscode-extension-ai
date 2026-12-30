use std::error::Error;

use serde::ser::SerializeMap;
use serde::{Serialize, Serializer};
use serde_json::{Map, Value, json};

/* The package.json of a generated ECMAScript package. */
pub(crate) struct PackageJson {
    root: Map<String, Value>,
    dependencies: Map<String, Value>,
    exports: Vec<(String, ExportTarget)>,
}

impl PackageJson {
    pub(crate) fn new(name: String, version: String, private: bool) -> Self {
        let mut package = Self {
            root: Map::new(),
            dependencies: Map::new(),
            exports: Vec::new(),
        };

        package.set("name", Value::String(name));
        package.set("version", Value::String(version));

        if private {
            package.set("private", Value::Bool(true));
        }

        package
    }

    pub(crate) fn set(&mut self, key: &str, value: Value) {
        self.root.insert(key.to_owned(), value);
    }

    pub(crate) fn set_library_entry(&mut self, path: &str) {
        self.add_export_condition("default", path);
        self.set("main", Value::String(path.to_owned()));
    }

    pub(crate) fn add_export_condition(&mut self, condition: &str, path: &str) {
        if let Some((_, existing)) = self.exports.iter_mut().find(|(name, _)| name == condition) {
            *existing = ExportTarget::Path(path.to_owned());

            return;
        }

        let position = if condition == "default" {
            self.exports.len()
        } else {
            self.exports
                .iter()
                .position(|(name, _)| name == "default")
                .unwrap_or(self.exports.len())
        };

        self.exports.insert(
            position,
            (condition.to_owned(), ExportTarget::Path(path.to_owned())),
        );
    }

    pub(crate) fn add_runtime_export(
        &mut self,
        condition: &str,
        types: String,
        javascript: String,
    ) {
        let target = ExportTarget::Conditions(vec![
            ("types".to_owned(), ExportTarget::Path(types)),
            ("default".to_owned(), ExportTarget::Path(javascript)),
        ]);

        if let Some((_, existing)) = self.exports.iter_mut().find(|(name, _)| name == condition) {
            *existing = target;
            return;
        }

        let position = if condition == "default" {
            self.exports.len()
        } else {
            self.exports
                .iter()
                .position(|(name, _)| name == "default")
                .unwrap_or(self.exports.len())
        };

        self.exports
            .insert(position, (condition.to_owned(), target));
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

        Ok(format!("{}\n", serde_json::to_string_pretty(&self)?,))
    }
}

impl Serialize for PackageJson {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut map = serializer.serialize_map(None)?;

        for (key, value) in &self.root {
            if key == "exports" && !self.exports.is_empty() {
                continue;
            }

            map.serialize_entry(key, value)?;
        }

        if !self.exports.is_empty() {
            map.serialize_entry("exports", &PackageExports(&self.exports))?;
        }

        map.end()
    }
}

enum ExportTarget {
    Path(String),
    Conditions(Vec<(String, ExportTarget)>),
}

impl Serialize for ExportTarget {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        match self {
            Self::Path(path) => serializer.serialize_str(path),
            Self::Conditions(conditions) => ExportConditions(conditions).serialize(serializer),
        }
    }
}

struct PackageExports<'a>(&'a [(String, ExportTarget)]);

impl Serialize for PackageExports<'_> {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut map = serializer.serialize_map(Some(1))?;

        map.serialize_entry(".", &ExportConditions(self.0))?;

        map.end()
    }
}

struct ExportConditions<'a>(&'a [(String, ExportTarget)]);

impl Serialize for ExportConditions<'_> {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut map = serializer.serialize_map(Some(self.0.len()))?;

        for (condition, path) in self.0 {
            map.serialize_entry(condition, path)?;
        }

        map.end()
    }
}
