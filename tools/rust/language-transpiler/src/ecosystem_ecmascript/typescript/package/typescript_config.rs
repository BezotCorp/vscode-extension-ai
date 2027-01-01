use std::{collections::BTreeMap, error::Error};

use serde_json::{Map, Value, json};

use crate::ecosystem_ecmascript::{CompilerTypes, JsEnvironment};

/* The tsconfig.json of a generated package. */
pub(crate) struct TypeScriptConfig<'a> {
    environment: Option<JsEnvironment>,
    dependencies: &'a BTreeMap<String, String>,
    composite: bool,
    variant: Option<&'a str>,
    dependency_variants: Option<&'a BTreeMap<String, String>>,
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
            variant: None,
            dependency_variants: None,
        }
    }

    pub(crate) fn for_variant(mut self, variant: &'a str) -> Self {
        self.variant = Some(variant);
        self
    }

    pub(crate) fn with_dependency_variants(
        mut self,
        variants: &'a BTreeMap<String, String>,
    ) -> Self {
        self.dependency_variants = Some(variants);
        self
    }

    fn dependency_variant(&self, name: &str) -> Option<&str> {
        self.dependency_variants?.get(name).map(String::as_str)
    }

    pub(crate) fn render_distribution(variants: &[&str]) -> Result<String, Box<dyn Error>> {
        let configuration = json!({
            "files": [],
            "references": variants
                .iter()
                .map(|variant| {
                    json!({
                        "path": format!("./tsconfig.{variant}.json")
                    })
                })
                .collect::<Vec<_>>()
        });

        Ok(format!(
            "{}\n",
            serde_json::to_string_pretty(&configuration)?,
        ))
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
                "stripInternal": true,
                "sourceMap": true,
                "skipLibCheck": true,
                "types": CompilerTypes::for_environment(self.environment).names()
            },
            "include": ["src"]
        });

        configuration["compilerOptions"]["customConditions"] =
            json!([self.environment.map_or("generic", JsEnvironment::as_str,)]);

        if let Some(variant) = self.variant {
            configuration["compilerOptions"]["rootDir"] = json!(format!("src/{variant}"));

            configuration["compilerOptions"]["outDir"] = json!(format!("dist/{variant}"));

            configuration["include"] = json!([format!("src/{variant}")]);

            configuration["compilerOptions"]["composite"] = json!(true);

            configuration["compilerOptions"]["tsBuildInfoFile"] =
                json!(format!("./dist/{variant}/.tsbuildinfo"));
        } else if self.composite {
            configuration["compilerOptions"]["composite"] = json!(true);
            configuration["compilerOptions"]["tsBuildInfoFile"] = json!("./dist/.tsbuildinfo");
        }

        if !self.dependencies.is_empty() {
            let paths = self
                .dependencies
                .iter()
                .map(|(name, path)| {
                    let entry = match self.dependency_variant(name) {
                        Some(variant) => {
                            format!("{path}/src/{variant}/index.ts")
                        }
                        None => format!("{path}/src/index.ts"),
                    };

                    (name.clone(), json!([entry]))
                })
                .collect::<Map<String, Value>>();

            configuration["compilerOptions"]["paths"] = Value::Object(paths);

            configuration["references"] = json!(
                self.dependencies
                    .iter()
                    .map(|(name, path)| {
                        let reference = match self.dependency_variant(name) {
                            Some(variant) => {
                                format!("{path}/tsconfig.{variant}.json")
                            }
                            None => path.clone(),
                        };

                        json!({ "path": reference })
                    })
                    .collect::<Vec<_>>()
            );
        }

        Ok(format!(
            "{}\n",
            serde_json::to_string_pretty(&configuration)?,
        ))
    }
}
