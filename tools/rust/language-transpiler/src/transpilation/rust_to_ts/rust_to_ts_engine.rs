use std::{collections::BTreeSet, error::Error, path::PathBuf};

use crate::{
    ecosystem_ecmascript::{ExecutableGeneration, IndexFile, PackageLinking, TypeScriptConfig},
    ecosystem_rust::{CargoPackage, CrateParser, RustProgram, RustTargetInfo},
    generated_path::GeneratedPath,
    language_mappings::{
        RustResultTs, RustRuntimeTs, RustTypeTranspiledIntoTs, TypeScriptNodeRuntime,
    },
    projection::Projection,
    transpilation::{
        CargoPackageJson, Config, LinkedDependencies, TranspilationEngine, TranspiledPackage,
        TypeScriptBehaviorEmitter, TypeScriptEmitter,
    },
};

pub(crate) struct RustToTsEngine {
    config: Config,
    rust_target: RustTargetInfo,
}

impl RustToTsEngine {
    pub(crate) fn new(config: Config) -> Result<Self, Box<dyn Error>> {
        Ok(Self {
            config,
            rust_target: RustTargetInfo::detect()?,
        })
    }

    fn transpiled_package(
        &self,
        configuration: &crate::transpilation::CrateConfiguration,
    ) -> Result<TranspiledPackage, Box<dyn Error>> {
        self.transpile_package(configuration, &mut BTreeSet::new())
    }

    fn transpile_package(
        &self,
        configuration: &crate::transpilation::CrateConfiguration,
        active: &mut BTreeSet<PathBuf>,
    ) -> Result<TranspiledPackage, Box<dyn Error>> {
        let source = configuration.source().canonicalize()?;

        if !active.insert(source.clone()) {
            return Err(format!("cyclic Cargo dependency: {}", source.display()).into());
        }

        let package = CargoPackage::inspect(&source)?;
        let environment = configuration.environment();

        let executable = package.kind().has_binary();

        if executable {
            if !ExecutableGeneration::is_supported_by(environment) {
                return Err("executable generation currently requires Node".into());
            }

            if package.kind().has_library() || package.binaries().len() != 1 {
                return Err(
                    "mixed library and multiple executable targets require target-aware parsing"
                        .into(),
                );
            }
        }

        let mut linked = LinkedDependencies::default();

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

            if !PackageLinking::is_supported_by(environment)
                || dependency_configuration.environment() != environment
            {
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

            let relative = configuration
                .output()
                .relative_path_to(dependency_configuration.output())?;

            linked.add_package(&name, relative)?;

            self.transpile_package(dependency_configuration, active)?
                .link_into(&name, &mut linked)?;
        }

        let declarations = CrateParser::new(&source, executable).parse()?;

        let public_types = if executable {
            BTreeSet::new()
        } else {
            declarations
                .iter()
                .map(|declaration| declaration.name())
                .collect::<BTreeSet<_>>()
        };

        let mut known_types = linked.type_modules().clone();

        for declaration in &declarations {
            let name = declaration.name();
            let module = format!("./{}", declaration.output_stem()?);

            if known_types.insert(name.clone(), module).is_some() {
                return Err(format!("ambiguous local Rust type: {name}").into());
            }
        }

        let program = RustProgram::parse(&source)?;

        linked.set_own_items(source.clone(), program.items().to_vec());

        let all_items = linked.all_items();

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

        let composite = !linked.packages().is_empty()
            || self.config.crates().iter().any(|candidate| {
                CargoPackage::inspect(candidate.source())
                    .is_ok_and(|candidate| candidate.dependencies().contains(&source))
            });

        let modules = known_types.clone();

        let emitter = TypeScriptEmitter::new(known_types, environment);

        let mut files = declarations
            .iter()
            .map(|declaration| emitter.emit(declaration))
            .collect::<Result<Vec<_>, _>>()?;

        files.sort_by(|left, right| left.path().cmp(right.path()));

        let behavior = TypeScriptBehaviorEmitter::new(environment)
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
            .any(|file| file.content().contains(TypeScriptNodeRuntime::MODULE));

        let mut strict_types = files
            .iter()
            .flat_map(|file| file.declarations().iter().copied())
            .collect::<BTreeSet<_>>();

        if uses_node_runtime {
            // node_runtime.ts imports these canonical types.
            strict_types.insert(RustTypeTranspiledIntoTs::Duration);
            strict_types.insert(RustTypeTranspiledIntoTs::SocketAddr);
        }

        let uses_rust_runtime = uses_rust_runtime
            || uses_node_runtime
            || files
                .iter()
                .any(|file| file.content().contains(RustRuntimeTs::MODULE));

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
                self.strict_types_file(&strict_types, &linked)?,
            ));
        }

        if uses_rust_runtime {
            projections.push(Projection::new(
                RustRuntimeTs::PATH,
                RustRuntimeTs::content(),
            ));
        }

        if uses_node_runtime {
            projections.push(Projection::new(
                TypeScriptNodeRuntime::PATH,
                TypeScriptNodeRuntime::content(),
            ));
        }

        let mut index = IndexFile::new(&files, &behavior_value_exports, executable);

        if !strict_types.is_empty() {
            index.re_export_all("./rust_types");
        }

        if uses_rust_runtime {
            index.re_export_type(RustResultTs::NAME, RustRuntimeTs::MODULE);
        }

        projections.push(Projection::new("src/index.ts", index.render()));

        projections.push(Projection::new(
            "package.json",
            CargoPackageJson::new(
                &package,
                configuration.package_name(),
                configuration.publish(),
                configuration.output(),
                environment,
                linked.packages(),
            )
            .render()?,
        ));

        projections.push(Projection::new(
            "tsconfig.json",
            TypeScriptConfig::new(environment, linked.packages(), composite).render()?,
        ));

        projections.sort_by(|left, right| left.relative_path().cmp(right.relative_path()));

        active.remove(&source);

        Ok(linked.into_package(
            configuration.output(),
            projections,
            public_types,
            strict_types,
        ))
    }

    fn strict_types_file(
        &self,
        strict_types: &BTreeSet<RustTypeTranspiledIntoTs>,
        linked: &LinkedDependencies,
    ) -> Result<String, Box<dyn Error>> {
        let mut content = String::from("// Generated from canonical Rust types. Do not edit.\n\n");

        for strict_type in strict_types {
            let name = strict_type.typescript_name();
            let constructor = name.to_ascii_lowercase();

            if (crate::ecosystem_rust::RustInteger::parse(&constructor).is_some()
                || matches!(constructor.as_str(), "usize" | "isize"))
                && let Some(dependency) = linked.package_declaring(*strict_type)
            {
                content.push_str(&format!(
                    "export {{ type {name}, {constructor} }} from {dependency:?};\n\n"
                ));

                if *strict_type == RustTypeTranspiledIntoTs::Usize {
                    content.push_str(&format!(
                        "export {{ rustUsizeFromLength }} from {dependency:?};\n\n"
                    ));
                }

                continue;
            }

            let definition = strict_type.definition(self.rust_target.pointer_width())?;

            if (crate::ecosystem_rust::RustInteger::parse(&constructor).is_some()
                || matches!(constructor.as_str(), "usize" | "isize"))
                && !content.contains("function rustIntegerOperations<")
            {
                content.push_str(crate::language_mappings::RustIntegerTs::OPERATIONS.trim());
                content.push_str("\n\n");
            }

            content.push_str(definition.trim());

            content.push_str("\n\n");
        }

        Ok(format!("{}\n", content.trim_end()))
    }

    fn generate_crate(
        &self,
        configuration: &crate::transpilation::CrateConfiguration,
    ) -> Result<(), Box<dyn Error>> {
        let transpiled = self
            .transpiled_package(configuration)
            .map_err(|error| format!("transpilation failed: {error}"))?;

        transpiled
            .generate(configuration.environment())
            .map_err(|error| format!("generation failed: {error}").into())
    }

    fn check_crate(
        &self,
        configuration: &crate::transpilation::CrateConfiguration,
    ) -> Result<(), Box<dyn Error>> {
        let transpiled = self
            .transpiled_package(configuration)
            .map_err(|error| format!("transpilation failed: {error}"))?;

        transpiled
            .check()
            .map_err(|error| format!("generated output check failed: {error}").into())
    }
}

impl TranspilationEngine for RustToTsEngine {
    fn generate(&self) -> Result<(), Box<dyn Error>> {
        let mut failures = Vec::new();

        for configuration in self.config.crates() {
            if let Err(error) = self.generate_crate(configuration) {
                failures.push(format!("{}: {error}", configuration.source().display(),));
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

    fn check(&self) -> Result<(), Box<dyn Error>> {
        let mut failures = Vec::new();

        for configuration in self.config.crates() {
            if let Err(error) = self.check_crate(configuration) {
                failures.push(format!("{}: {error}", configuration.source().display(),));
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
}
