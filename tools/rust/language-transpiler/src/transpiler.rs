use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
};

use crate::{
    cargo_package::CargoPackage, config::Config, crate_parser::CrateParser,
    generated_directory::GeneratedDirectory, projection::Projection, rust_program::RustProgram,
    rust_target_info::RustTargetInfo, rust_type_transpiled_into_ts::RustTypeTranspiledIntoTs,
    typescript_behavior_emitter::TypeScriptBehaviorEmitter, typescript_emitter::TypeScriptEmitter,
    typescript_node_runtime::TypeScriptNodeRuntime, typescript_package::TypeScriptPackage,
    typescript_rust_runtime::TypeScriptRustRuntime, typescript_validator::TypeScriptValidator,
};

pub(crate) struct Transpiler {
    config: Config,
    rust_target: RustTargetInfo,
}

impl Transpiler {
    pub(crate) fn new(config: Config) -> Result<Self, Box<dyn Error>> {
        Ok(Self {
            config,
            rust_target: RustTargetInfo::detect()?,
        })
    }

    pub(crate) fn generate(&self) -> Result<(), Box<dyn Error>> {
        let mut failures = Vec::new();

        for configuration in self.config.crates() {
            let generated_directory = match self.generated_directory(configuration) {
                Ok(generated_directory) => generated_directory,

                Err(error) => {
                    failures.push(format!(
                        "{}: transpilation failed: {error}",
                        configuration.source().display(),
                    ));

                    continue;
                }
            };

            if let Err(error) = generated_directory.generate() {
                failures.push(format!(
                    "{}: generation failed: {error}",
                    configuration.source().display(),
                ));

                continue;
            }

            let runtime = configuration.runtime();

            if let Err(error) = TypeScriptValidator::validate(configuration.output(), runtime) {
                failures.push(format!(
                    "{}: TypeScript validation failed: {error}",
                    configuration.source().display(),
                ));
            }
        }

        if failures.is_empty() {
            return Ok(());
        }

        Err(format!(
            "language-transpiler failed for {} crate(s):\n{}",
            failures.len(),
            failures
                .into_iter()
                .map(|failure| { format!("- {failure}") })
                .collect::<Vec<_>>()
                .join("\n"),
        )
        .into())
    }

    pub(crate) fn check(&self) -> Result<(), Box<dyn Error>> {
        let mut failures = Vec::new();

        for configuration in self.config.crates() {
            match self.generated_directory(configuration) {
                Ok(generated_directory) => {
                    if let Err(error) = generated_directory.check() {
                        failures.push(format!(
                            "{}: generated output check failed: {error}",
                            configuration.source().display(),
                        ));
                    }
                }

                Err(error) => {
                    failures.push(format!(
                        "{}: transpilation failed: {error}",
                        configuration.source().display(),
                    ));
                }
            }
        }

        if failures.is_empty() {
            return Ok(());
        }

        Err(format!(
            "language-transpiler check failed for {} crate(s):\n{}",
            failures.len(),
            failures
                .into_iter()
                .map(|failure| { format!("- {failure}") })
                .collect::<Vec<_>>()
                .join("\n"),
        )
        .into())
    }

    fn generated_directory(
        &self,
        configuration: &crate::crate_configuration::CrateConfiguration,
    ) -> Result<GeneratedDirectory, Box<dyn Error>> {
        let package = CargoPackage::inspect(configuration.source())?;

        /*
         * We already detect binary targets correctly.
         *
         * Do not pretend we can generate an executable until
         * Rust statement/body transpilation exists.
         */
        if package.kind().has_binary() && !package.kind().has_library() {
            return Err(format!(
                "Cargo package {} is an executable; executable-body transpilation is not implemented yet",
                package.name(),
            )
            .into());
        }

        let runtime = configuration.runtime();

        let declarations = CrateParser::parse(configuration.source())?;

        let known_types = declarations
            .iter()
            .map(|declaration| Ok((declaration.name(), declaration.output_stem()?)))
            .collect::<Result<BTreeMap<_, _>, Box<dyn Error>>>()?;

        let emitter = TypeScriptEmitter::new(known_types, runtime);

        let mut files = declarations
            .iter()
            .map(|declaration| emitter.emit(declaration))
            .collect::<Result<Vec<_>, _>>()?;

        files.sort_by(|left, right| left.path().cmp(right.path()));

        let program = RustProgram::parse(configuration.source())?;

        let behavior = TypeScriptBehaviorEmitter::new(runtime).emit(&program)?;

        let behavior_value_exports = behavior.value_exports().clone();

        let uses_rust_runtime = behavior.uses_rust_runtime();

        for behavior_file in behavior.files() {
            files.retain(|existing| existing.path() != behavior_file.path());

            files.push(behavior_file);
        }

        files.sort_by(|left, right| left.path().cmp(right.path()));

        let uses_node_runtime = files
            .iter()
            .any(|file| file.content().contains("./node_runtime"));

        let mut strict_types = files
            .iter()
            .flat_map(|file| file.strict_types().iter().copied())
            .collect::<BTreeSet<_>>();

        if uses_node_runtime {
            // node_runtime.ts imports these canonical types.
            strict_types.insert(RustTypeTranspiledIntoTs::Duration);
            strict_types.insert(RustTypeTranspiledIntoTs::SocketAddr);
        }

        let uses_rust_runtime = uses_rust_runtime || uses_node_runtime;

        if uses_rust_runtime {
            // rust_runtime.ts imports these canonical types.
            strict_types.insert(RustTypeTranspiledIntoTs::U8);
            strict_types.insert(RustTypeTranspiledIntoTs::Usize);
        }

        let mut projections = files
            .iter()
            .map(|file| {
                Projection::new(
                    std::path::Path::new("src").join(file.path()),
                    file.content(),
                )
            })
            .collect::<Vec<_>>();

        if !strict_types.is_empty() {
            projections.push(Projection::new(
                "src/rust_types.ts",
                self.strict_types_file(&strict_types)?,
            ));
        }

        if uses_rust_runtime {
            projections.push(Projection::new(
                "src/rust_runtime.ts",
                TypeScriptRustRuntime::CONTENT,
            ));
        }

        if uses_node_runtime {
            projections.push(Projection::new(
                "src/node_runtime.ts",
                TypeScriptNodeRuntime::CONTENT,
            ));
        }

        projections.push(Projection::new(
            "src/index.ts",
            Self::index_file(
                &files,
                !strict_types.is_empty(),
                &behavior_value_exports,
                uses_rust_runtime,
            ),
        ));

        projections.push(Projection::new(
            "package.json",
            TypeScriptPackage::package_json(
                &package,
                runtime,
                configuration.output(),
                configuration.publish(),
                configuration.package_name(),
            )?,
        ));

        projections.push(Projection::new(
            "tsconfig.json",
            TypeScriptPackage::tsconfig_json(runtime)?,
        ));

        projections.sort_by(|left, right| left.relative_path().cmp(right.relative_path()));

        Ok(GeneratedDirectory::new(configuration.output(), projections))
    }

    fn strict_types_file(
        &self,
        strict_types: &BTreeSet<RustTypeTranspiledIntoTs>,
    ) -> Result<String, Box<dyn Error>> {
        let mut content = String::from("// Generated from canonical Rust types. Do not edit.\n\n");

        for strict_type in strict_types {
            let definition = strict_type.definition(self.rust_target.pointer_width())?;

            content.push_str(definition.trim());

            content.push_str("\n\n");
        }

        Ok(format!("{}\n", content.trim_end()))
    }

    fn index_file(
        files: &[crate::typescript_file::TypeScriptFile],
        has_strict_types: bool,
        value_exports: &BTreeSet<String>,
        uses_rust_runtime: bool,
    ) -> String {
        let mut lines = files
            .iter()
            .map(|file| {
                let stem = file
                    .path()
                    .file_stem()
                    .and_then(|value| value.to_str())
                    .expect("generated TypeScript filename");

                if value_exports.contains(file.type_name()) {
                    format!("export {{ {} }} from \"./{}\";", file.type_name(), stem,)
                } else {
                    format!(
                        "export type {{ {} }} from \"./{}\";",
                        file.type_name(),
                        stem,
                    )
                }
            })
            .collect::<Vec<_>>();

        if has_strict_types {
            lines.push("export * from \"./rust_types\";".to_owned());
        }

        if uses_rust_runtime {
            lines.push("export type { RustResult } from \"./rust_runtime\";".to_owned());
        }

        if lines.is_empty() {
            String::new()
        } else {
            format!("{}\n", lines.join("\n"),)
        }
    }
}
