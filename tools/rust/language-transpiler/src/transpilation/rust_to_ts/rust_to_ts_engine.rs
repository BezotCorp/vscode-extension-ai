use std::{
    collections::BTreeSet,
    error::Error,
    path::{Path, PathBuf},
};

use crate::{
    ecosystem_ecmascript::{ExecutableGeneration, IndexFile, PackageLinking, TypeScriptConfig},
    ecosystem_rust::{CargoPackage, CrateParser, RustProgram, RustTargetInfo},
    generated_path::GeneratedPath,
    language_mappings::{RustIntegerTs, RustTypeTranspiledIntoTs},
    projection::Projection,
    transpilation::{
        CargoPackageJson, Config, CrateConfiguration, LinkedDependencies, RuntimeRequirements,
        TranspilationEngine, TranspiledPackage, TypeScriptBehaviorEmitter, TypeScriptEmitter,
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
        configuration: &CrateConfiguration,
    ) -> Result<TranspiledPackage, Box<dyn Error>> {
        self.transpile_package(configuration, &mut BTreeSet::new())
            .map_err(|error| format!("transpilation failed: {error}").into())
    }

    fn transpile_package(
        &self,
        configuration: &CrateConfiguration,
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

        let mut linked = self.link_dependencies(configuration, &package, active)?;

        let declarations = CrateParser::new(&source, executable).parse()?;

        let public_types = if executable {
            BTreeSet::new()
        } else {
            declarations
                .iter()
                .map(|declaration| declaration.name())
                .collect::<BTreeSet<_>>()
        };

        let known_types = linked.known_types(&declarations)?;

        let program = RustProgram::parse(&source)?;

        linked.set_own_items(source.clone(), program.items().to_vec());

        let all_items = linked.all_items()?;

        let composite = !linked.packages().is_empty() || self.is_dependency(&source);

        let modules = known_types.clone();

        let emitter = TypeScriptEmitter::new(known_types, environment);

        let mut files = declarations
            .iter()
            .map(|declaration| emitter.emit(declaration))
            .collect::<Result<Vec<_>, _>>()?;

        let behavior = TypeScriptBehaviorEmitter::new(environment)
            .emit(&program, &all_items, &modules, executable)?;

        let behavior_value_exports = behavior.value_exports().clone();

        let uses_rust_runtime = behavior.uses_rust_runtime();

        for behavior_file in behavior.files() {
            files.retain(|existing| existing.path() != behavior_file.path());

            files.push(behavior_file);
        }

        files.sort_by(|left, right| left.path().cmp(right.path()));

        let requirements = RuntimeRequirements::detect(&files, uses_rust_runtime);

        let mut projections = files
            .iter()
            .map(|file| Projection::new(Path::new("src").join(file.path()), file.content()))
            .collect::<Vec<_>>();

        if !requirements.strict_types().is_empty() {
            projections.push(Projection::new(
                "src/rust_types.ts",
                self.strict_types_file(requirements.strict_types(), &linked)?,
            ));
        }

        projections.extend(requirements.runtime_projections());

        let mut index = IndexFile::new(&files, &behavior_value_exports, executable);

        requirements.add_re_exports(&mut index);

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
            requirements.into_strict_types(),
        ))
    }

    /* Links the local Cargo dependencies, transpiling each of them first. */
    fn link_dependencies(
        &self,
        configuration: &CrateConfiguration,
        package: &CargoPackage,
        active: &mut BTreeSet<PathBuf>,
    ) -> Result<LinkedDependencies, Box<dyn Error>> {
        let environment = configuration.environment();
        let mut linked = LinkedDependencies::default();

        for dependency in package.dependencies() {
            let dependency_configuration = self.config.crate_at(dependency).ok_or_else(|| {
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

        Ok(linked)
    }

    /* Whether another configured crate depends on the crate at this source. */
    fn is_dependency(&self, source: &Path) -> bool {
        self.config.crates().iter().any(|candidate| {
            CargoPackage::inspect(candidate.source())
                .is_ok_and(|candidate| candidate.dependencies().iter().any(|path| path == source))
        })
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

            if strict_type.is_integer()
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

            if strict_type.is_integer() && !content.contains("function rustIntegerOperations<") {
                content.push_str(RustIntegerTs::OPERATIONS.trim());
                content.push_str("\n\n");
            }

            content.push_str(definition.trim());

            content.push_str("\n\n");
        }

        Ok(format!("{}\n", content.trim_end()))
    }

    fn generate_crate(&self, configuration: &CrateConfiguration) -> Result<(), Box<dyn Error>> {
        self.transpiled_package(configuration)?
            .generate(configuration.environment())
            .map_err(|error| format!("generation failed: {error}").into())
    }

    fn check_crate(&self, configuration: &CrateConfiguration) -> Result<(), Box<dyn Error>> {
        self.transpiled_package(configuration)?
            .check()
            .map_err(|error| format!("generated output check failed: {error}").into())
    }

    /* Runs the operation on every configured crate, then reports all failures together. */
    fn for_each_crate(
        &self,
        failure_heading: &str,
        operation: impl Fn(&Self, &CrateConfiguration) -> Result<(), Box<dyn Error>>,
    ) -> Result<(), Box<dyn Error>> {
        let failures = self
            .config
            .crates()
            .iter()
            .filter_map(|configuration| {
                operation(self, configuration)
                    .err()
                    .map(|error| format!("- {}: {error}", configuration.source().display()))
            })
            .collect::<Vec<_>>();

        if failures.is_empty() {
            return Ok(());
        }

        Err(format!(
            "{failure_heading} for {} crate(s):\n{}",
            failures.len(),
            failures.join("\n"),
        )
        .into())
    }
}

impl TranspilationEngine for RustToTsEngine {
    fn generate(&self) -> Result<(), Box<dyn Error>> {
        self.for_each_crate("language-transpiler failed", Self::generate_crate)
    }

    fn check(&self) -> Result<(), Box<dyn Error>> {
        self.for_each_crate("language-transpiler check failed", Self::check_crate)
    }
}
