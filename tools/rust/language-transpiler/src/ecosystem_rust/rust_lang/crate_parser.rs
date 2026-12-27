use std::{collections::BTreeSet, error::Error, fs, path::Path};

use syn::{Item, Visibility};

use crate::ecosystem_rust::{RustDeclaration, RustSourceContext, RustSourceDirectory};

pub(crate) struct CrateParser<'a> {
    crate_root: &'a Path,
    include_internal: bool,
}

impl<'a> CrateParser<'a> {
    pub(crate) fn new(crate_root: &'a Path, include_internal: bool) -> Self {
        Self {
            crate_root,
            include_internal,
        }
    }

    pub(crate) fn parse(&self) -> Result<Vec<RustDeclaration>, Box<dyn Error>> {
        let source_root = self.crate_root.join("src");

        if !source_root.is_dir() {
            return Err(format!(
                "crate source directory not found: {}",
                source_root.display()
            )
            .into());
        }

        let source_files = RustSourceDirectory::new(source_root).rust_files()?;

        let mut declarations = Vec::new();

        for source_path in source_files {
            let source = fs::read_to_string(&source_path)?;

            let syntax = syn::parse_file(&source)
                .map_err(|error| format!("cannot parse {}: {error}", source_path.display()))?;

            let context = RustSourceContext::from_items(&syntax.items);

            self.collect_items(syntax.items, &source_path, &context, &mut declarations);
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

    fn collect_items(
        &self,
        items: Vec<Item>,
        source: &Path,
        context: &RustSourceContext,
        output: &mut Vec<RustDeclaration>,
    ) {
        for item in items {
            match item {
                Item::Struct(item)
                    if self.include_internal || matches!(item.vis, Visibility::Public(_)) =>
                {
                    output.push(RustDeclaration::Struct {
                        item,
                        source: source.to_path_buf(),
                        context: context.clone(),
                    });
                }

                Item::Enum(item)
                    if self.include_internal || matches!(item.vis, Visibility::Public(_)) =>
                {
                    output.push(RustDeclaration::Enum {
                        item,
                        source: source.to_path_buf(),
                        context: context.clone(),
                    });
                }

                Item::Type(item)
                    if self.include_internal || matches!(item.vis, Visibility::Public(_)) =>
                {
                    output.push(RustDeclaration::Alias {
                        item,
                        source: source.to_path_buf(),
                        context: context.clone(),
                    });
                }

                Item::Mod(item) => {
                    if let Some((_, nested)) = item.content {
                        self.collect_items(nested, source, context, output);
                    }
                }

                _ => {}
            }
        }
    }
}
