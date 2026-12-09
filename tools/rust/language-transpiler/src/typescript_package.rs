use std::{error::Error, fs, path::Path};

use serde_json::{Map, Value, json};

use crate::{cargo_package::CargoPackage, typescript_runtime::TypeScriptRuntime};

pub(crate) struct TypeScriptPackage;

impl TypeScriptPackage {
    pub(crate) fn package_json(
        package: &CargoPackage,
        runtime: TypeScriptRuntime,
        output: &Path,
        publish: bool,
        package_name: Option<&str>,
    ) -> Result<String, Box<dyn Error>> {
        let generated_name = package_name
            .map(str::to_owned)
            .unwrap_or_else(|| format!("@generated/{}", package.name()));

        let mut root = Map::new();

        root.insert("name".to_owned(), Value::String(generated_name));

        root.insert(
            "version".to_owned(),
            Value::String(Self::existing_version(output)),
        );

        root.insert("private".to_owned(), Value::Bool(!publish));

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

        root.insert(
            "scripts".to_owned(),
            json!({
                "build": "tsc -p .",
                "check": "tsc -p . --noEmit"
            }),
        );

        root.insert(
            "devDependencies".to_owned(),
            json!({
                "typescript": "^7.0.2"
            }),
        );

        if let Some((name, version)) = runtime.type_dependency() {
            root.insert(
                "dependencies".to_owned(),
                json!({
                    name: version
                }),
            );
        }

        root.insert(
            "languageTranspiler".to_owned(),
            json!({
                "sourcePackage": package.name(),
                "cargoTargetKind": package.kind().as_str(),
                "cargoBinaries": package.binaries(),
                "runtime": runtime.as_str()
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
    fn existing_version(output: &Path) -> String {
        fs::read_to_string(output.join("package.json"))
            .ok()
            .and_then(|content| serde_json::from_str::<Value>(&content).ok())
            .and_then(|package| {
                package
                    .get("version")
                    .and_then(Value::as_str)
                    .map(str::to_owned)
            })
            .unwrap_or_else(|| "0.1.0".to_owned())
    }

    pub(crate) fn tsconfig_json(runtime: TypeScriptRuntime) -> Result<String, Box<dyn Error>> {
        let types: &[&str] = match runtime {
            TypeScriptRuntime::Node | TypeScriptRuntime::Bun => &["node"],
            _ => &[],
        };

        Ok(format!(
            "{}\n",
            serde_json::to_string_pretty(&json!({
                "compilerOptions": {
                    "target": "ES2022",
                    "module": "Node16",
                    "moduleResolution": "Node16",
                    "outDir": "dist",
                    "rootDir": "src",
                    "strict": true,
                    "declaration": true,
                    "sourceMap": true,
                    "skipLibCheck": true,
                    "types": types
                },
                "include": ["src"]
            }))?,
        ))
    }
}
