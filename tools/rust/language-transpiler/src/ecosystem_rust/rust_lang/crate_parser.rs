use std::{collections::BTreeSet, error::Error};

use syn::{Item, Visibility};

use crate::ecosystem_rust::{RustDeclaration, RustSourceContext, RustSyntax};

pub(crate) struct CrateParser {
    include_internal: bool,
}

impl CrateParser {
    pub(crate) fn new(include_internal: bool) -> Self {
        Self { include_internal }
    }

    pub(crate) fn parse(
        &self,
        syntax: &RustSyntax,
    ) -> Result<Vec<RustDeclaration>, Box<dyn Error>> {
        let mut declarations = Vec::new();

        for file in syntax.files() {
            let context = RustSourceContext::from_items(&file.items);

            self.collect_items(&file.items, &context, &mut declarations);
        }

        let mut names = BTreeSet::new();

        for declaration in &declarations {
            let name = declaration.name();

            if !names.insert(name.clone()) {
                return Err(
                    format!("duplicate public Rust type in transpilation package: {name}").into(),
                );
            }
        }

        Ok(declarations)
    }

    fn collect_items(
        &self,
        items: &[Item],
        context: &RustSourceContext,
        output: &mut Vec<RustDeclaration>,
    ) {
        for item in items {
            match item {
                Item::Struct(item)
                    if self.include_internal || matches!(item.vis, Visibility::Public(_)) =>
                {
                    output.push(RustDeclaration::Struct {
                        item: item.clone(),
                        context: context.clone(),
                    });
                }

                Item::Enum(item)
                    if self.include_internal || matches!(item.vis, Visibility::Public(_)) =>
                {
                    output.push(RustDeclaration::Enum {
                        item: item.clone(),
                        context: context.clone(),
                    });
                }

                Item::Type(item)
                    if self.include_internal || matches!(item.vis, Visibility::Public(_)) =>
                {
                    output.push(RustDeclaration::Alias {
                        item: item.clone(),
                        context: context.clone(),
                    });
                }

                Item::Mod(item) => {
                    if let Some((_, nested)) = &item.content {
                        let nested_context = RustSourceContext::from_items(nested);

                        self.collect_items(nested, &nested_context, output);
                    }
                }

                _ => {}
            }
        }
    }
}
