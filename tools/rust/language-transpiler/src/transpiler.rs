use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    path::PathBuf,
};

use crate::{
    cargo_package::CargoPackage, config::Config, crate_parser::CrateParser,
    generated_directory::GeneratedDirectory, projection::Projection, rust_program::RustProgram,
    rust_target_info::RustTargetInfo, rust_type_transpiled_into_ts::RustTypeTranspiledIntoTs,
    transpiled_package::TranspiledPackage, typescript_behavior_emitter::TypeScriptBehaviorEmitter,
    typescript_emitter::TypeScriptEmitter, typescript_node_runtime::TypeScriptNodeRuntime,
    typescript_package::TypeScriptPackage, typescript_runtime::TypeScriptRuntime,
    typescript_rust_runtime::TypeScriptRustRuntime,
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

            if let Err(error) = generated_directory
                .directory
                .generate(configuration.runtime())
            {
                failures.push(format!(
                    "{}: generation failed: {error}",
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
                    if let Err(error) = generated_directory.directory.check() {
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
    ) -> Result<TranspiledPackage, Box<dyn Error>> {
        self.transpile_package(configuration, &mut BTreeSet::new())
    }

    fn transpile_package(
        &self,
        configuration: &crate::crate_configuration::CrateConfiguration,
        active: &mut BTreeSet<PathBuf>,
    ) -> Result<TranspiledPackage, Box<dyn Error>> {
        let source = configuration.source().canonicalize()?;

        if !active.insert(source.clone()) {
            return Err(format!("cyclic Cargo dependency: {}", source.display()).into());
        }

        let package = CargoPackage::inspect(&source)?;
        let runtime = configuration.runtime();

        let executable = package.kind().has_binary();

        if executable {
            if runtime != TypeScriptRuntime::Node {
                return Err("executable generation currently requires Node".into());
            }

            if package.kind().has_library() || package.binaries().len() != 1 {
                return Err(
                    "mixed library and multiple executable targets require target-aware parsing"
                        .into(),
                );
            }
        }

        let mut dependencies = BTreeMap::new();
        let mut dependency_directories = Vec::new();
        let mut dependency_modules = BTreeMap::new();
        let mut dependency_strict_types = BTreeMap::new();
        let mut semantic_items = BTreeMap::new();

        for dependency in package.dependencies() {
            let dependency_configuration = self
                .config
                .crates()
                .iter()
                .find(|candidate| {
                    candidate.source().canonicalize().ok().as_ref() == Some(dependency)
                })
                .ok_or_else(|| {
                    format!(
                        "local Cargo dependency has no transpiler configuration: {}",
                        dependency.display(),
                    )
                })?;

            if runtime != TypeScriptRuntime::Node || dependency_configuration.runtime() != runtime {
                return Err(
                    "linked TypeScript packages currently require the same Node runtime".into(),
                );
            }

            if configuration.publish() {
                return Err(
                    "published packages require an explicit dependency version policy".into(),
                );
            }

            let dependency_package = CargoPackage::inspect(dependency)?;

            if !dependency_package.kind().has_library() {
                return Err("Cargo dependency does not expose a library".into());
            }

            let name = dependency_configuration
                .package_name()
                .map(str::to_owned)
                .unwrap_or_else(|| format!("@generated/{}", dependency_package.name()));

            let relative = GeneratedDirectory::relative_path(
                configuration.output(),
                dependency_configuration.output(),
            )?;

            if dependencies.insert(name.clone(), relative).is_some() {
                return Err(format!("duplicate generated package name: {name}").into());
            }

            let dependency = self.transpile_package(dependency_configuration, active)?;

            for symbol in dependency.public_types {
                if dependency_modules
                    .insert(symbol.clone(), name.clone())
                    .is_some()
                {
                    return Err(format!("ambiguous imported Rust type: {symbol}").into());
                }
            }

            for strict_type in dependency.strict_types {
                dependency_strict_types
                    .entry(strict_type)
                    .or_insert_with(|| name.clone());
            }

            for (source, items) in dependency.semantic_items {
                semantic_items.entry(source).or_insert(items);
            }

            dependency_directories.push(dependency.directory);
        }

        let declarations = CrateParser::parse(&source, executable)?;

        let public_types = if executable {
            BTreeSet::new()
        } else {
            declarations
                .iter()
                .map(|declaration| declaration.name())
                .collect::<BTreeSet<_>>()
        };

        let mut known_types = dependency_modules;

        for declaration in &declarations {
            let name = declaration.name();
            let module = format!("./{}", declaration.output_stem()?);

            if known_types.insert(name.clone(), module).is_some() {
                return Err(format!("ambiguous local Rust type: {name}").into());
            }
        }

        let program = RustProgram::parse(&source)?;

        semantic_items.insert(source.clone(), program.items().to_vec());

        let all_items = semantic_items
            .values()
            .flat_map(|items| items.iter().cloned())
            .collect::<Vec<_>>();

        let mut declared_names = BTreeSet::new();

        for item in &all_items {
            let name = match item {
                syn::Item::Struct(item) => item.ident.to_string(),
                syn::Item::Enum(item) => item.ident.to_string(),
                syn::Item::Type(item) => item.ident.to_string(),
                _ => continue,
            };

            if !declared_names.insert(name.clone()) {
                return Err(format!("ambiguous Rust type in package graph: {name}").into());
            }
        }

        let composite = !dependencies.is_empty()
            || self.config.crates().iter().any(|candidate| {
                CargoPackage::inspect(candidate.source())
                    .is_ok_and(|candidate| candidate.dependencies().contains(&source))
            });

        let modules = known_types.clone();

        let emitter = TypeScriptEmitter::new(known_types, runtime);

        let mut files = declarations
            .iter()
            .map(|declaration| emitter.emit(declaration))
            .collect::<Result<Vec<_>, _>>()?;

        files.sort_by(|left, right| left.path().cmp(right.path()));

        let behavior = TypeScriptBehaviorEmitter::new(runtime)
            .emit(&program, &all_items, &modules, executable)?;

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
                self.strict_types_file(&strict_types, &dependency_strict_types)?,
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
                executable,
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
                &dependencies,
            )?,
        ));

        projections.push(Projection::new(
            "tsconfig.json",
            TypeScriptPackage::tsconfig_json(runtime, &dependencies, composite)?,
        ));

        projections.sort_by(|left, right| left.relative_path().cmp(right.relative_path()));

        active.remove(&source);

        Ok(TranspiledPackage {
            directory: GeneratedDirectory::new(
                configuration.output(),
                projections,
                dependency_directories,
            ),
            semantic_items,
            public_types,
            strict_types,
        })
    }

    fn strict_types_file(
        &self,
        strict_types: &BTreeSet<RustTypeTranspiledIntoTs>,
        dependencies: &BTreeMap<RustTypeTranspiledIntoTs, String>,
    ) -> Result<String, Box<dyn Error>> {
        let mut content = String::from("// Generated from canonical Rust types. Do not edit.\n\n");

        for strict_type in strict_types {
            let name = strict_type.typescript_name();
            let constructor = name.to_ascii_lowercase();

            if (crate::rust_expression_types::RustExpressionTypes::integer(&constructor)
                || matches!(constructor.as_str(), "usize" | "isize"))
                && let Some(dependency) = dependencies.get(strict_type)
            {
                content.push_str(&format!(
                    "export {{ type {name}, {constructor} }} from {dependency:?};\n\n"
                ));

                continue;
            }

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
        executable: bool,
    ) -> String {
        if executable {
            return "export {};\n".to_owned();
        }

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
