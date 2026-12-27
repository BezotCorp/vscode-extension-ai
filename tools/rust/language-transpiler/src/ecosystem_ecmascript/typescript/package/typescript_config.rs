use std::{collections::BTreeMap, error::Error};

use serde_json::{Map, Value, json};

use crate::ecosystem_ecmascript::{CompilerTypes, JsEnvironment};

/* The tsconfig.json of a generated package. */
pub(crate) struct TypeScriptConfig<'a> {
    environment: Option<JsEnvironment>,
    dependencies: &'a BTreeMap<String, String>,
    composite: bool,
}

impl<'a> TypeScriptConfig<'a> {
    pub(crate) fn new(
        environment: Option<JsEnvironment>,
        dependencies: &'a BTreeMap<String, String>,
        composite: bool,
    ) -> Self {
        Self {
            environment,
            dependencies,
            composite,
        }
    }

    pub(crate) fn render(&self) -> Result<String, Box<dyn Error>> {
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
                "types": CompilerTypes::for_environment(self.environment).names()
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
