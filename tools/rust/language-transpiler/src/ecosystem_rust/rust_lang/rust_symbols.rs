use std::collections::{BTreeMap, BTreeSet};

use crate::{
    ecosystem_ecmascript::TypeScriptText,
    ecosystem_rust::{RustDeclarationId, RustIdentifier},
    language_mappings::{RustRuntimeTs, TypeScriptNodeRuntime},
};

/*
 * The one name each declaration goes by in a generated package. A declaration
 * keeps its Rust name unless another meaning already holds it.
 */
pub(crate) struct RustSymbols {
    symbols: BTreeMap<RustDeclarationId, String>,
    types: BTreeSet<String>,
    stems: BTreeSet<String>,
    functions: BTreeSet<String>,
}

impl RustSymbols {
    /* Names the generated code or the standard library already give a meaning. */
    const RESERVED: &'static [&'static str] = &[
        "Arc",
        "Array",
        "BTreeMap",
        "BTreeSet",
        "BigInt",
        "Box",
        "Bytes",
        "Cow",
        "Default",
        "Duration",
        "Err",
        "Error",
        "ExitCode",
        "F32",
        "HashMap",
        "HashSet",
        "I128",
        "I16",
        "I32",
        "I64",
        "I8",
        "IpAddr",
        "Ipv4Addr",
        "Ipv6Addr",
        "Isize",
        "Map",
        "Message",
        "NodeTcpListener",
        "NodeWebSocketConfig",
        "NodeWebSocketStream",
        "None",
        "Number",
        "Object",
        "Ok",
        "Option",
        "Promise",
        "Rc",
        "Result",
        "RustChar",
        "RustDuration",
        "RustIterator",
        "RustOptionBoundary",
        "RustParseIntError",
        "RustResult",
        "RustResultBoundary",
        "RustSocketAddr",
        "Self",
        "Set",
        "SocketAddr",
        "Some",
        "String",
        "TcpListener",
        "TcpStream",
        "TextEncoder",
        "U128",
        "U16",
        "U32",
        "U64",
        "U8",
        "Uint8Array",
        "Usize",
        "Utf8Bytes",
        "Value",
        "Vec",
        "WebSocketConfig",
        "WebSocketStream",
        "any",
        "bool",
        "boolean",
        "char",
        "class",
        "enum",
        "f32",
        "f64",
        "i128",
        "i16",
        "i32",
        "i64",
        "i8",
        "interface",
        "isize",
        "never",
        "number",
        "object",
        "str",
        "string",
        "symbol",
        "u128",
        "u16",
        "u32",
        "u64",
        "u8",
        "undefined",
        "unknown",
        "usize",
    ];

    pub(crate) fn new(executable: bool) -> Self {
        let mut stems = ["index", "rust_types", "rust_runtime", "node_runtime"]
            .into_iter()
            .map(str::to_owned)
            .collect::<BTreeSet<_>>();

        if executable {
            stems.insert("main".to_owned());
        }

        Self {
            symbols: BTreeMap::new(),
            types: BTreeSet::new(),
            stems,
            functions: BTreeSet::new(),
        }
    }

    /*
     * The package's own declarations come first, so their names do not depend
     * on its dependencies. `alias` names a dependency's declarations.
     */
    pub(crate) fn allocate(&mut self, declarations: &[RustDeclarationId], alias: Option<&str>) {
        let mut occurrences = BTreeMap::<(&str, bool), usize>::new();

        for id in declarations {
            *occurrences
                .entry((id.name(), id.is_function()))
                .or_default() += 1;
        }

        for id in declarations {
            let name = id.name().source_name().to_owned();

            let qualified = id
                .module()
                .iter()
                .map(String::as_str)
                .chain([name.as_str()])
                .map(Self::pascal_case)
                .collect::<String>();

            let prefix = Self::pascal_case(alias.unwrap_or("crate"));
            let unique = occurrences[&(id.name(), id.is_function())] == 1;

            let symbol = if id.is_function() {
                let base = if unique || id.module().is_empty() {
                    name.clone()
                } else {
                    format!("{}_{name}", id.module().join("_"))
                };

                Self::first_free(&[base], |candidate| !self.functions.contains(candidate))
            } else {
                let preferred = if unique || (alias.is_none() && id.module().is_empty()) {
                    name.clone()
                } else if alias.is_none() {
                    qualified.clone()
                } else {
                    format!("{prefix}{qualified}")
                };

                Self::first_free(&[preferred, format!("{prefix}{qualified}")], |candidate| {
                    self.is_free(candidate)
                })
            };

            if id.is_function() {
                self.functions.insert(symbol.clone());
            } else {
                self.stems.insert(symbol.snake_case().to_lowercase());
                self.types.insert(symbol.clone());
            }

            self.symbols.insert(id.clone(), symbol);
        }
    }

    pub(crate) fn symbol(&self, id: &RustDeclarationId) -> Option<&str> {
        self.symbols.get(id).map(String::as_str)
    }

    /* The type a symbol stands for: type symbols are unique in a package. */
    pub(crate) fn declaration(&self, symbol: &str) -> Option<&RustDeclarationId> {
        self.symbols
            .iter()
            .find(|(id, name)| !id.is_function() && name.as_str() == symbol)
            .map(|(id, _)| id)
    }

    fn is_free(&self, candidate: &str) -> bool {
        !Self::RESERVED.contains(&candidate)
            && !RustRuntimeTs::HELPERS.contains(&candidate)
            && !TypeScriptNodeRuntime::HELPERS.contains(&candidate)
            && !matches!(candidate, "Math" | "Symbol" | "globalThis")
            && !candidate.is_reserved_typescript_identifier()
            && syn::parse_str::<syn::Ident>(candidate).is_ok()
            && !self.types.contains(candidate)
            && !self.stems.contains(&candidate.snake_case().to_lowercase())
    }

    fn first_free(candidates: &[String], free: impl Fn(&str) -> bool) -> String {
        if let Some(candidate) = candidates.iter().find(|candidate| free(candidate)) {
            return candidate.clone();
        }

        let base = candidates
            .last()
            .map(String::as_str)
            .unwrap_or("Declaration");
        let mut index = 2usize;

        loop {
            let candidate = format!("{base}{index}");

            if free(&candidate) {
                break candidate;
            }

            index += 1;
        }
    }

    fn pascal_case(name: &str) -> String {
        name.source_name()
            .split('_')
            .flat_map(|word| {
                let mut characters = word.chars();

                characters
                    .next()
                    .map(|first| first.to_uppercase().chain(characters))
            })
            .flatten()
            .collect()
    }
}
