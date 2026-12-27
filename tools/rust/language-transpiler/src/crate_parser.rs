use std::{
    collections::BTreeSet,
    error::Error,
    fs,
    path::{Path, PathBuf},
};

use syn::{Item, Visibility};

use crate::{rust_declaration::RustDeclaration, rust_source_context::RustSourceContext};

pub(crate) struct CrateParser;

impl CrateParser {
    pub(crate) fn parse(
        crate_root: &Path,
        include_internal: bool,
    ) -> Result<Vec<RustDeclaration>, Box<dyn Error>> {
        let source_root = crate_root.join("src");

        if !source_root.is_dir() {
            return Err(format!(
                "crate source directory not found: {}",
                source_root.display()
            )
            .into());
        }

        let mut source_files = Vec::new();

        Self::collect_rust_files(&source_root, &mut source_files)?;

        source_files.sort();

        let mut declarations = Vec::new();

        for source_path in source_files {
            let source = fs::read_to_string(&source_path)?;

            let syntax = syn::parse_file(&source)
                .map_err(|error| format!("cannot parse {}: {error}", source_path.display()))?;

            let context = RustSourceContext::from_items(&syntax.items);

            Self::collect_items(
                syntax.items,
                &source_path,
                &context,
                &mut declarations,
                include_internal,
            );
        }

        let mut names = BTreeSet::new();
        let mut stems = BTreeSet::new();

        for declaration in &declarations {
            let name = declaration.name();

            if !names.insert(name.clone()) {
                return Err(
                    format!("duplicate public Rust type in transpilation package: {name}").into(),
                );
            }

            let stem = declaration.output_stem()?;

            if !stems.insert(stem.clone()) {
                return Err(format!("multiple public Rust types would generate {stem}.ts").into());
            }
        }

        Ok(declarations)
    }

    fn collect_rust_files(
        directory: &Path,
        output: &mut Vec<PathBuf>,
    ) -> Result<(), Box<dyn Error>> {
        for entry in fs::read_dir(directory)? {
            let entry = entry?;
            let path = entry.path();

            if entry.file_type()?.is_dir() {
                Self::collect_rust_files(&path, output)?;

                continue;
            }

            if path.extension().and_then(|value| value.to_str()) == Some("rs") {
                output.push(path);
            }
        }

        Ok(())
    }

    fn collect_items(
        items: Vec<Item>,
        source: &Path,
        context: &RustSourceContext,
        output: &mut Vec<RustDeclaration>,
        include_internal: bool,
    ) {
        for item in items {
            match item {
                Item::Struct(item)
                    if include_internal || matches!(item.vis, Visibility::Public(_)) =>
                {
                    output.push(RustDeclaration::Struct {
                        item,
                        source: source.to_path_buf(),
                        context: context.clone(),
                    });
                }

                Item::Enum(item)
                    if include_internal || matches!(item.vis, Visibility::Public(_)) =>
                {
                    output.push(RustDeclaration::Enum {
                        item,
                        source: source.to_path_buf(),
                        context: context.clone(),
                    });
                }

                Item::Type(item)
                    if include_internal || matches!(item.vis, Visibility::Public(_)) =>
                {
                    output.push(RustDeclaration::Alias {
                        item,
                        source: source.to_path_buf(),
                        context: context.clone(),
                    });
                }

                Item::Mod(item) => {
                    if let Some((_, nested)) = item.content {
                        Self::collect_items(nested, source, context, output, include_internal);
                    }
                }

                _ => {}
            }
        }
    }
}
