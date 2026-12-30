use std::{
    collections::BTreeSet,
    env,
    error::Error,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use quote::ToTokens;

use crate::ecosystem_rust::rust_lang::nested_condition::NestedCondition;
use syn::{Attribute, Expr, ExprLit, Lit, Meta, Token, punctuated::Punctuated};

/* The conditional compilation Cargo would apply when building one project. */
pub(crate) struct RustCfg {
    values: BTreeSet<(String, Option<String>)>,
    /* Why the target predicates cannot be known. */
    unknown_target: Option<String>,
}

impl RustCfg {
    const RUSTFLAGS: &'static [&'static str] = &[
        "RUSTFLAGS",
        "CARGO_ENCODED_RUSTFLAGS",
        "CARGO_BUILD_RUSTFLAGS",
    ];

    pub(crate) fn detect(project: &Path) -> Result<Self, Box<dyn Error>> {
        let compiler = env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());

        let mut command = Command::new(compiler);

        command.args(["--print", "cfg"]).current_dir(project);

        if let Some(target) = env::var_os("CARGO_BUILD_TARGET") {
            command.arg("--target").arg(target);
        }

        let output = command.output()?;

        if !output.status.success() {
            return Err("cannot read the Rust compilation configuration".into());
        }

        let values = String::from_utf8(output.stdout)?
            .lines()
            .map(|line| match line.split_once('=') {
                Some((name, value)) => (name.to_owned(), Some(value.trim_matches('"').to_owned())),
                None => (line.to_owned(), None),
            })
            .collect();

        Ok(Self {
            values,
            unknown_target: Self::unknown_target(project)?,
        })
    }

    /* Flags and configured targets change the branches Cargo compiles. */
    fn unknown_target(project: &Path) -> Result<Option<String>, Box<dyn Error>> {
        if let Some(variable) = Self::RUSTFLAGS
            .iter()
            .find(|variable| env::var_os(variable).is_some_and(|value| !value.is_empty()))
        {
            return Ok(Some(format!("{variable} is set")));
        }

        let home = env::var_os("CARGO_HOME")
            .map(PathBuf::from)
            .or_else(|| env::var_os("HOME").map(|home| Path::new(&home).join(".cargo")));

        let directories = project
            .ancestors()
            .map(|directory| directory.join(".cargo"))
            .chain(home);

        for directory in directories {
            for name in ["config.toml", "config"] {
                let file = directory.join(name);

                if !file.is_file() {
                    continue;
                }

                let configures_target = fs::read_to_string(&file)?.lines().any(|line| {
                    let line = line.trim();

                    let target = line
                        .strip_prefix("build.")
                        .unwrap_or(line)
                        .strip_prefix("target")
                        .is_some_and(|rest| rest.trim_start().starts_with('='));

                    !line.starts_with('#') && (target || line.contains("rustflags"))
                });

                if configures_target {
                    return Ok(Some(format!("{} configures the build", file.display())));
                }
            }
        }

        Ok(None)
    }

    /* Returns whether the attributed node is compiled, dropping inactive cfg_attr. */
    pub(crate) fn retains(&self, attributes: &mut Vec<Attribute>) -> Result<bool, Box<dyn Error>> {
        let mut kept = Vec::with_capacity(attributes.len());
        let mut active = true;

        for attribute in attributes.drain(..) {
            if attribute.path().is_ident("cfg") {
                active &= self.evaluate(&attribute.parse_args::<Meta>()?)?;
                continue;
            }

            if attribute.path().is_ident("cfg_attr") {
                let arguments =
                    attribute.parse_args_with(Punctuated::<Meta, Token![,]>::parse_terminated)?;

                let predicate = arguments.first().ok_or("cfg_attr requires a predicate")?;

                if self.evaluate(predicate)? {
                    return Err("active cfg_attr attributes are not supported".into());
                }

                continue;
            }

            kept.push(attribute);
        }

        *attributes = kept;

        Ok(active)
    }

    /* Conditions below the item level cannot be applied, so they are rejected. */
    pub(crate) fn reject_nested(&self, item: &syn::Item) -> Result<(), Box<dyn Error>> {
        if NestedCondition::contains(item) {
            return Err("conditional compilation inside an item body is not supported".into());
        }

        Ok(())
    }

    fn evaluate(&self, predicate: &Meta) -> Result<bool, Box<dyn Error>> {
        match predicate {
            Meta::Path(path) => {
                let name = path.get_ident().ok_or("unsupported cfg predicate")?;

                self.holds(&name.to_string(), None)
            }

            Meta::NameValue(pair) => {
                let name = pair.path.get_ident().ok_or("unsupported cfg predicate")?;

                let Expr::Lit(ExprLit {
                    lit: Lit::Str(value),
                    ..
                }) = &pair.value
                else {
                    return Err("unsupported cfg value".into());
                };

                self.holds(&name.to_string(), Some(value.value()))
            }

            Meta::List(list) => {
                let nested =
                    list.parse_args_with(Punctuated::<Meta, Token![,]>::parse_terminated)?;

                let values = nested
                    .iter()
                    .map(|predicate| self.evaluate(predicate))
                    .collect::<Result<Vec<_>, _>>()?;

                if list.path.is_ident("all") {
                    Ok(values.iter().all(|value| *value))
                } else if list.path.is_ident("any") {
                    Ok(values.iter().any(|value| *value))
                } else if list.path.is_ident("not") && values.len() == 1 {
                    Ok(!values[0])
                } else {
                    Err(format!("unsupported cfg predicate: {}", list.to_token_stream()).into())
                }
            }
        }
    }

    fn holds(&self, name: &str, value: Option<String>) -> Result<bool, Box<dyn Error>> {
        let targeted = matches!(name, "unix" | "windows") || name.starts_with("target_");
        let builtin = targeted || matches!(name, "test" | "doc" | "doctest" | "miri");

        if !builtin {
            return Err(format!(
                "unsupported conditional compilation: cfg({name}) depends on the build configuration"
            )
            .into());
        }

        if targeted && let Some(reason) = &self.unknown_target {
            return Err(
                format!("unsupported conditional compilation: cfg({name}) while {reason}").into(),
            );
        }

        Ok(self.values.contains(&(name.to_owned(), value)))
    }
}
