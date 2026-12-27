use std::{collections::BTreeMap, error::Error, fs};

use serde_json::{Map, Value, json};

use crate::{
    cargo_package::CargoPackage, crate_configuration::CrateConfiguration,
    typescript_runtime::TypeScriptRuntime,
};

pub(crate) struct TypeScriptPackage<'a> {
    package: &'a CargoPackage,
    configuration: &'a CrateConfiguration,
    runtime: TypeScriptRuntime,
    dependencies: &'a BTreeMap<String, String>,
    composite: bool,
}

impl<'a> TypeScriptPackage<'a> {
    pub(crate) fn new(
        package: &'a CargoPackage,
        configuration: &'a CrateConfiguration,
        runtime: TypeScriptRuntime,
        dependencies: &'a BTreeMap<String, String>,
        composite: bool,
    ) -> Self {
        Self {
            package,
            configuration,
            runtime,
            dependencies,
            composite,
        }
    }

    pub(crate) fn package_json(&self) -> Result<String, Box<dyn Error>> {
        let package = self.package;

        let generated_name = self
            .configuration
            .package_name()
            .map(str::to_owned)
            .unwrap_or_else(|| format!("@generated/{}", package.name()));

        let mut root = Map::new();

        root.insert("name".to_owned(), Value::String(generated_name));

        root.insert(
            "version".to_owned(),
            Value::String(self.existing_version()?),
        );

        root.insert(
            "private".to_owned(),
            Value::Bool(!self.configuration.publish()),
        );

        if package.kind().has_library() {
            root.insert(
                "exports".to_owned(),
                json!({
                    ".": {
                        "types": "./dist/index.d.ts",
                        "default": "./dist/index.js"
                    }
                }),
            );

            root.insert(
                "main".to_owned(),
                Value::String("./dist/index.js".to_owned()),
            );

            root.insert(
                "types".to_owned(),
                Value::String("./dist/index.d.ts".to_owned()),
            );

            root.insert("files".to_owned(), json!(["dist"]));
        }

        if package.kind().has_binary() {
            if package.binaries().len() != 1 {
                return Err("multiple executable targets are not supported yet".into());
            }

            let binary = &package.binaries()[0];

            root.insert(
                "bin".to_owned(),
                json!({
                    (binary): "./dist/main.js"
                }),
            );

            root.insert("files".to_owned(), json!(["dist"]));
        }

        root.insert(
            "scripts".to_owned(),
            json!({
                "build": if self.dependencies.is_empty() {
                    "tsc -p ."
                } else {
                    "tsc --build"
                },
                "check": "tsc -p . --noEmit"
            }),
        );

        root.insert(
            "devDependencies".to_owned(),
            json!({
                "typescript": "^7.0.2"
            }),
        );

        let mut package_dependencies = Map::new();

        if let Some((name, version)) = self.runtime.type_dependency() {
            package_dependencies.insert(name.to_owned(), json!(version));
        }

        for (name, dependency) in self.dependencies {
            package_dependencies.insert(name.clone(), json!(format!("link:{dependency}")));
        }

        if !package_dependencies.is_empty() {
            root.insert(
                "dependencies".to_owned(),
                Value::Object(package_dependencies),
            );
        }

        root.insert(
            "languageTranspiler".to_owned(),
            json!({
                "sourcePackage": package.name(),
                "cargoTargetKind": package.kind().as_str(),
                "cargoBinaries": package.binaries(),
                "runtime": self.runtime.as_str()
            }),
        );

        Ok(format!(
            "{}\n",
            serde_json::to_string_pretty(&Value::Object(root),)?,
        ))
    }

    /*
     * The TypeScript package owns its SemVer version independently
     * of the Cargo crate: regeneration keeps the version already
     * present in the output package.json.
     */
    fn existing_version(&self) -> Result<String, Box<dyn Error>> {
        let path = self.configuration.output().join("package.json");

        let content = match fs::read_to_string(&path) {
            Ok(content) => content,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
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

    pub(crate) fn tsconfig_json(&self) -> Result<String, Box<dyn Error>> {
        let mut configuration = json!({
            "compilerOptions": {
                "target": "ES2026",
                "module": "NodeNext",
                "moduleResolution": "NodeNext",
                "outDir": "dist",
                "rootDir": "src",
                "strict": true,
                "declaration": true,
                "sourceMap": true,
                "skipLibCheck": true,
                "types": self.runtime.compiler_types()
            },
            "include": ["src"]
        });

        if self.composite {
            configuration["compilerOptions"]["composite"] = json!(true);
            configuration["compilerOptions"]["tsBuildInfoFile"] = json!("./dist/.tsbuildinfo");
        }

        if !self.dependencies.is_empty() {
            let paths = self
                .dependencies
                .iter()
                .map(|(name, path)| (name.clone(), json!([format!("{path}/src/index.ts")])))
                .collect::<Map<String, Value>>();

            configuration["compilerOptions"]["paths"] = Value::Object(paths);

            configuration["references"] = json!(
                self.dependencies
                    .values()
                    .map(|path| { json!({ "path": path }) })
                    .collect::<Vec<_>>()
            );
        }

        Ok(format!(
            "{}\n",
            serde_json::to_string_pretty(&configuration)?,
        ))
    }
}
