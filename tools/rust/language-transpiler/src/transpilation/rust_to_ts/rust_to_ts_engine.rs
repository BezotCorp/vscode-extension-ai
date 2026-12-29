use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    path::{Path, PathBuf},
};

use crate::transpilation::rust_to_ts::PublicationPlan;

use crate::{
    ecosystem_ecmascript::{ExecutableGeneration, IndexFile, JsEnvironment, TypeScriptConfig},
    ecosystem_rust::{CargoPackage, RustProjects, RustTargetInfo},
    generated_directory::GeneratedDirectory,
    generated_path::GeneratedPath,
    language_mappings::{RustIntegerTs, RustTypeTranspiledIntoTs},
    projection::Projection,
    transpilation::{
        CargoPackageJson, Config, CrateConfiguration, LinkedDependencies, RuntimeRequirements,
        TranspilationEngine, TranspiledPackage, TypeScriptBehaviorEmitter, TypeScriptEmitter,
    },
};

type TranspilationResult<'a> = (
    Vec<(&'a CrateConfiguration, TranspiledPackage)>,
    PublicationPlan,
);

pub(crate) struct RustToTsEngine {
    config: Config,
    projects: RustProjects,
    rust_target: RustTargetInfo,
}

impl RustToTsEngine {
    pub(crate) fn new(config: Config) -> Result<Self, Box<dyn Error>> {
        let projects =
            RustProjects::analyse(config.crates().iter().map(CrateConfiguration::source))?;

        Ok(Self {
            config,
            projects,
            rust_target: RustTargetInfo::detect()?,
        })
    }

    fn transpile_distribution(
        &self,
        configuration: &CrateConfiguration,
        completed: &BTreeMap<PathBuf, TranspiledPackage>,
    ) -> Result<TranspiledPackage, Box<dyn Error>> {
        let environments = configuration.environments();

        let source = configuration.source().canonicalize()?;
        let project = self.projects.project(&source)?;
        let package = project.package();

        if environments.len() == 1 {
            let linked = self.link_dependencies(configuration, package, completed)?;

            return self.transpile_package(configuration, linked);
        }

        if !package.kind().has_library() || package.kind().has_binary() {
            return Err("multiple runtime distribution currently requires a library".into());
        }

        let empty_dependencies = BTreeMap::new();
        let mut published_dependencies = BTreeMap::new();

        let mut projections = Vec::new();
        let mut validation_projections = Vec::new();
        let mut dependency_directories = Vec::new();
        let mut variants = Vec::new();
        let mut packages = Vec::new();

        for environment in environments.iter().copied() {
            let variant = environment.map_or("generic", JsEnvironment::as_str);

            let variant_configuration = configuration.for_environment(environment);

            let linked = self.link_dependencies(&variant_configuration, package, completed)?;

            for (name, version) in linked.versions() {
                if let Some(previous) = published_dependencies.insert(name.clone(), version.clone())
                    && previous != *version
                {
                    return Err(format!(
                        "inconsistent dependency version for {name} across runtime variants"
                    )
                    .into());
                }
            }

            projections.push(Projection::new(
                format!("tsconfig.{variant}.json"),
                TypeScriptConfig::new(environment, &empty_dependencies, true)
                    .for_variant(variant)
                    .render()?,
            ));

            validation_projections.push(Projection::new(
                format!("tsconfig.{variant}.json"),
                TypeScriptConfig::new(environment, linked.packages(), true)
                    .for_variant(variant)
                    .with_dependency_variants(linked.variants())
                    .render()?,
            ));

            let transpiled = self.transpile_package(&variant_configuration, linked)?;

            projections.extend(transpiled.source_projections(variant));

            for dependency in transpiled.directory().dependencies() {
                if !dependency_directories
                    .iter()
                    .any(|existing| std::rc::Rc::ptr_eq(existing, dependency))
                {
                    dependency_directories.push(std::rc::Rc::clone(dependency));
                }
            }

            variants.push(variant);
            packages.push((environment, transpiled));
        }

        projections.push(Projection::new(
            "tsconfig.json",
            TypeScriptConfig::render_distribution(&variants)?,
        ));

        projections.push(Projection::new(
            "package.json",
            CargoPackageJson::new(package, None, &published_dependencies)
                .render_distribution(&environments)?,
        ));

        projections.sort_by(|left, right| left.relative_path().cmp(right.relative_path()));

        let directory = GeneratedDirectory::new(
            configuration.output(),
            projections,
            validation_projections,
            dependency_directories,
            TranspiledPackage::allows_generated_path,
        );

        let representative =
            TranspiledPackage::new(directory, BTreeMap::new(), BTreeSet::new(), BTreeSet::new());

        Ok(representative.with_distribution(environments, packages))
    }

    fn transpile_package(
        &self,
        configuration: &CrateConfiguration,
        mut linked: LinkedDependencies,
    ) -> Result<TranspiledPackage, Box<dyn Error>> {
        let source = configuration.source().canonicalize()?;

        let project = self.projects.project(&source)?;
        let package = project.package();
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

        let declarations = project.declarations();

        let public_types = if executable {
            BTreeSet::new()
        } else {
            declarations
                .iter()
                .map(|declaration| declaration.name())
                .collect::<BTreeSet<_>>()
        };

        let known_types = linked.known_types(declarations)?;

        let program = project.program();

        linked.set_own_items(source.clone(), program.items().to_vec());

        let all_items = linked.all_items()?;

        let composite = !linked.packages().is_empty() || self.projects.is_dependency(&source);

        let modules = known_types.clone();

        let emitter = TypeScriptEmitter::new(&all_items, known_types, environment);

        let mut files = declarations
            .iter()
            .map(|declaration| emitter.emit(declaration))
            .collect::<Result<Vec<_>, _>>()?;

        let behavior = TypeScriptBehaviorEmitter::new(&all_items, environment)
            .emit(program, &all_items, &modules, executable)?;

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
            CargoPackageJson::new(package, environment, linked.versions()).render()?,
        ));

        projections.push(Projection::new(
            "tsconfig.json",
            TypeScriptConfig::new(environment, &BTreeMap::new(), false).render()?,
        ));

        let validation_projections = vec![Projection::new(
            "tsconfig.json",
            TypeScriptConfig::new(environment, linked.packages(), composite)
                .with_dependency_variants(linked.variants())
                .render()?,
        )];

        projections.sort_by(|left, right| left.relative_path().cmp(right.relative_path()));

        Ok(linked.into_package(
            configuration.output(),
            projections,
            validation_projections,
            public_types,
            requirements.into_strict_types(),
        ))
    }

    /* Links the local Cargo dependencies, transpiling each of them first. */
    fn link_dependencies(
        &self,
        configuration: &CrateConfiguration,
        package: &CargoPackage,
        completed: &BTreeMap<PathBuf, TranspiledPackage>,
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

            if !dependency_configuration
                .environments()
                .contains(&environment)
            {
                let runtime = environment.map_or("generic", JsEnvironment::as_str);

                return Err(format!(
                    "dependency {} has no compatible runtime variant for {runtime}",
                    dependency.display(),
                )
                .into());
            }

            let dependency_package = self.projects.project(dependency)?.package();

            if !CargoPackageJson::is_private(package)
                && CargoPackageJson::is_private(dependency_package)
            {
                return Err(format!(
                    "publishable package {} depends on private package {}",
                    package.name(),
                    dependency_package.name(),
                )
                .into());
            }

            if !dependency_package.kind().has_library() {
                return Err("Cargo dependency does not expose a library".into());
            }

            let name = CargoPackageJson::package_name(dependency_package);

            let relative = configuration
                .output()
                .relative_path_to(dependency_configuration.output())?;

            linked.add_package(&name, relative, dependency_package.version().to_owned())?;

            let transpiled = completed.get(dependency).ok_or_else(|| {
                format!(
                    "dependency has not been transpiled: {}",
                    dependency.display(),
                )
            })?;

            transpiled.link_into(&name, environment, &mut linked)?;
        }

        Ok(linked)
    }

    fn strict_types_file(
        &self,
        strict_types: &BTreeSet<RustTypeTranspiledIntoTs>,
        linked: &LinkedDependencies,
    ) -> Result<String, Box<dyn Error>> {
        let mut content = String::from("// Generated from canonical Rust types. Do not edit.\n\n");

        for strict_type in strict_types {
            let name = strict_type.typescript_name();
            let constructor = strict_type.typescript_constructor_name();

            if let Some(dependency) = linked.package_declaring(*strict_type) {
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

    fn transpile_all(&self) -> Result<TranspilationResult<'_>, Box<dyn Error>> {
        let batches = self.projects.dependency_graph()?.batches()?;

        let mut completed = BTreeMap::new();
        let mut order = Vec::new();
        let mut publication = PublicationPlan::default();

        for (batch_index, batch) in batches.into_iter().enumerate() {
            for source in batch {
                let configuration = self.config.crate_at(&source).ok_or_else(|| {
                    format!("missing project configuration: {}", source.display(),)
                })?;

                let package = self
                    .transpile_distribution(configuration, &completed)
                    .map_err(|error| {
                        format!("transpilation failed for {}: {error}", source.display(),)
                    })?;

                publication.add_package(
                    batch_index,
                    self.projects.project(&source)?.package(),
                    configuration.output(),
                )?;

                completed.insert(source.clone(), package);
                order.push(source);
            }
        }

        let mut packages = Vec::with_capacity(order.len());

        for source in order {
            let configuration = self
                .config
                .crate_at(&source)
                .ok_or_else(|| format!("missing project configuration: {}", source.display(),))?;

            let package = completed
                .remove(&source)
                .ok_or_else(|| format!("missing transpiled project: {}", source.display(),))?;

            packages.push((configuration, package));
        }

        Ok((packages, publication))
    }
}

impl RustToTsEngine {
    fn validate_package_names(&self) -> Result<(), Box<dyn Error>> {
        let mut names = BTreeSet::new();

        for configuration in self.config.crates() {
            let package = self
                .projects
                .project(&configuration.source().canonicalize()?)?
                .package();

            let name = CargoPackageJson::package_name(package);

            if !names.insert(name.clone()) {
                return Err(format!("duplicate generated package name: {name}").into());
            }
        }

        Ok(())
    }
}

impl TranspilationEngine for RustToTsEngine {
    fn generate(&self) -> Result<(), Box<dyn Error>> {
        self.validate_package_names()?;

        let (packages, publication) = self.transpile_all()?;
        let publication = publication.render()?;

        for (_, package) in &packages {
            package.validate_destination()?;
        }

        let prepared = packages
            .iter()
            .map(|(configuration, package)| {
                package
                    .prepare(configuration.environment())
                    .map_err(|error| {
                        format!(
                            "validation failed for {}: {error}",
                            configuration.source().display(),
                        )
                        .into()
                    })
            })
            .collect::<Result<Vec<_>, Box<dyn Error>>>()?;

        for ((_, package), projections) in packages.into_iter().zip(prepared) {
            package.generate(projections)?;
        }

        println!("{publication}");

        Ok(())
    }

    fn check(&self) -> Result<(), Box<dyn Error>> {
        self.validate_package_names()?;

        let (packages, _) = self.transpile_all()?;
        let mut failures = Vec::new();

        for (configuration, package) in packages {
            if let Err(error) = package.check(configuration.environment()) {
                failures.push(format!("- {}: {error}", configuration.source().display(),));
            }
        }

        if failures.is_empty() {
            return Ok(());
        }

        Err(format!(
            "language-transpiler check failed for {} crate(s):\n{}",
            failures.len(),
            failures.join("\n"),
        )
        .into())
    }
}
