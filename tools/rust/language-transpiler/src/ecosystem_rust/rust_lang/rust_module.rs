use std::{
    collections::BTreeMap,
    error::Error,
    fs,
    path::{Path, PathBuf},
};

use syn::{Item, Visibility, punctuated::Punctuated};

use crate::ecosystem_rust::{ItemAttributes, RustCfg, RustIdentifier};

/* One module of a crate, holding only what is compiled. */
pub(crate) struct RustModule {
    items: Vec<Item>,
    children: BTreeMap<String, (bool, RustModule)>,
}

impl RustModule {
    pub(crate) fn load(file: &Path, cfg: &RustCfg) -> Result<Self, Box<dyn Error>> {
        let directory = file.parent().ok_or("Rust source file has no parent")?;

        Self::load_file(file, directory.to_path_buf(), cfg)
    }

    fn load_file(file: &Path, directory: PathBuf, cfg: &RustCfg) -> Result<Self, Box<dyn Error>> {
        let source = fs::read_to_string(file)
            .map_err(|error| format!("cannot read {}: {error}", file.display()))?;

        let mut syntax = syn::parse_file(&source)
            .map_err(|error| format!("cannot parse {}: {error}", file.display()))?;

        if !cfg.retains(&mut syntax.attrs)? {
            return Ok(Self {
                items: Vec::new(),
                children: BTreeMap::new(),
            });
        }

        Self::from_items(syntax.items, directory, cfg)
    }

    fn from_items(
        source: Vec<Item>,
        directory: PathBuf,
        cfg: &RustCfg,
    ) -> Result<Self, Box<dyn Error>> {
        let mut items = Vec::new();
        let mut children = BTreeMap::new();

        for mut item in source {
            if let Some(attributes) = item.attributes_mut()
                && !cfg.retains(attributes)?
            {
                continue;
            }

            match item {
                Item::Mod(module) => {
                    if module
                        .attrs
                        .iter()
                        .any(|attribute| attribute.path().is_ident("path"))
                    {
                        return Err("#[path] module declarations are not supported".into());
                    }

                    let name = module.ident.to_string();
                    let name = name.as_str().source_name().to_owned();
                    let public = matches!(module.vis, Visibility::Public(_));
                    let nested = directory.join(&name);

                    let child = match module.content {
                        Some((_, content)) => Self::from_items(content, nested, cfg)?,

                        None => {
                            let flat = directory.join(format!("{name}.rs"));
                            let tree = nested.join("mod.rs");

                            match (flat.is_file(), tree.is_file()) {
                                (true, false) => Self::load_file(&flat, nested, cfg)?,
                                (false, true) => Self::load_file(&tree, nested, cfg)?,
                                _ => {
                                    return Err(format!(
                                        "cannot resolve the source file of module {name}"
                                    )
                                    .into());
                                }
                            }
                        }
                    };

                    children.insert(name, (public, child));
                }

                Item::Macro(invocation) if !invocation.mac.path.is_ident("macro_rules") => {
                    return Err("item macro invocations are not supported".into());
                }

                Item::ExternCrate(declaration) if declaration.rename.is_some() => {
                    return Err("renamed extern crate declarations are not supported".into());
                }

                mut item => {
                    match &mut item {
                        Item::Struct(structure) => {
                            if let syn::Fields::Named(fields) = &mut structure.fields {
                                let mut kept = Punctuated::new();

                                for mut field in std::mem::take(&mut fields.named) {
                                    if cfg.retains(&mut field.attrs)? {
                                        kept.push(field);
                                    }
                                }

                                fields.named = kept;
                            }
                        }

                        Item::Enum(enumeration) => {
                            let mut kept = Punctuated::new();

                            for mut variant in std::mem::take(&mut enumeration.variants) {
                                if cfg.retains(&mut variant.attrs)? {
                                    kept.push(variant);
                                }
                            }

                            enumeration.variants = kept;
                        }

                        Item::Impl(implementation) => {
                            let mut kept = Vec::new();

                            for mut member in std::mem::take(&mut implementation.items) {
                                let active = match &mut member {
                                    syn::ImplItem::Fn(method) => cfg.retains(&mut method.attrs)?,
                                    syn::ImplItem::Const(value) => cfg.retains(&mut value.attrs)?,
                                    syn::ImplItem::Type(alias) => cfg.retains(&mut alias.attrs)?,
                                    _ => true,
                                };

                                if active {
                                    kept.push(member);
                                }
                            }

                            implementation.items = kept;
                        }

                        _ => {}
                    }

                    cfg.reject_nested(&item)?;
                    items.push(item);
                }
            }
        }

        Ok(Self { items, children })
    }

    pub(crate) fn items(&self) -> &[Item] {
        &self.items
    }

    pub(crate) fn child(&self, name: &str) -> Option<(bool, &RustModule)> {
        self.children
            .get(name.source_name())
            .map(|(public, child)| (*public, child))
    }

    /* Each child module with its name and whether it is public. */
    pub(crate) fn named_children(&self) -> impl Iterator<Item = (&str, bool, &RustModule)> {
        self.children
            .iter()
            .map(|(name, (public, child))| (name.as_str(), *public, child))
    }
}
