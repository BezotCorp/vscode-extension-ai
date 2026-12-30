use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    path::{Path as FilePath, PathBuf},
};

use quote::ToTokens;

use crate::ecosystem_rust::rust_lang::bound_names::BoundNames;
use syn::{
    Expr, Generics, Ident, Item, Macro, Pat, Path, PathArguments, PathSegment, Token,
    parse::Parser,
    punctuated::Punctuated,
    visit_mut::{self, VisitMut},
};

use crate::ecosystem_rust::{
    NormalizedCrate, RustDeclarationId, RustModule, RustResolution, RustResolver,
    RustSourceContext, RustSymbols,
};

/*
 * Rewrites every path of a crate to what it designates where it is written: a
 * declaration becomes its package symbol, an external item its full path.
 */
pub(crate) struct RustPathNormalizer<'a> {
    resolver: &'a RustResolver<'a>,
    symbols: &'a RustSymbols,
    krate: PathBuf,
    module: Vec<String>,
    bindings: Vec<BTreeSet<String>>,
    generics: Vec<BTreeSet<String>>,
    self_type: Option<String>,
    referenced_dependencies: BTreeMap<String, String>,
    failure: Option<String>,
}

impl<'a> RustPathNormalizer<'a> {
    pub(crate) fn new(
        resolver: &'a RustResolver<'a>,
        symbols: &'a RustSymbols,
        krate: &FilePath,
    ) -> Self {
        Self {
            resolver,
            symbols,
            krate: krate.to_path_buf(),
            module: Vec::new(),
            bindings: Vec::new(),
            generics: Vec::new(),
            self_type: None,
            referenced_dependencies: BTreeMap::new(),
            failure: None,
        }
    }

    pub(crate) fn normalize(mut self) -> Result<NormalizedCrate, Box<dyn Error>> {
        let mut items = Vec::new();
        let root = self.resolver.krate(&self.krate)?.root();

        self.module_items(root, &mut items)?;

        Ok(NormalizedCrate::new(items, self.referenced_dependencies))
    }

    /* A dependency type is importable only through a direct dependency. */
    fn reference_dependency(&mut self, symbol: &str, id: &RustDeclarationId) {
        let alias = self.resolver.krate(&self.krate).ok().and_then(|krate| {
            krate
                .dependencies()
                .find(|(_, path)| *path == id.krate())
                .map(|(alias, _)| alias.clone())
        });

        match alias {
            Some(alias) => {
                self.referenced_dependencies
                    .insert(symbol.to_owned(), alias);
            }

            None => {
                self.failure = Some(format!(
                    "{} belongs to a crate that is not a direct dependency",
                    id.name()
                ));
            }
        }
    }

    fn module_items(
        &mut self,
        module: &RustModule,
        output: &mut Vec<Item>,
    ) -> Result<(), Box<dyn Error>> {
        self.validate_imports(module)?;

        for item in module.items() {
            if matches!(item, Item::Use(_)) {
                continue;
            }

            let mut item = item.clone();

            self.self_type = None;
            self.rename_declaration(&mut item);

            let generics = match &item {
                Item::Struct(item) => Some(&item.generics),
                Item::Enum(item) => Some(&item.generics),
                Item::Type(item) => Some(&item.generics),
                Item::Trait(item) => Some(&item.generics),
                Item::Impl(item) => Some(&item.generics),
                _ => None,
            };

            self.generics = generics.map(Self::type_parameters).into_iter().collect();

            if let Item::Impl(implementation) = &mut item {
                self.visit_type_mut(&mut implementation.self_ty);

                if let syn::Type::Path(path) = implementation.self_ty.as_ref() {
                    self.self_type = path
                        .path
                        .segments
                        .last()
                        .map(|segment| segment.ident.to_string());
                }

                if let Some((path, _)) = &mut implementation.trait_ {
                    self.visit_path_mut(path);
                }

                for member in &mut implementation.items {
                    self.visit_impl_item_mut(member);
                }
            } else {
                self.visit_item_mut(&mut item);
            }

            if let Some(failure) = self.failure.take() {
                return Err(failure.into());
            }

            output.push(item);
        }

        for (name, _, child) in module.named_children() {
            self.module.push(name.to_owned());
            self.module_items(child, output)?;
            self.module.pop();
        }

        Ok(())
    }

    /* An imported variant would be indistinguishable from a binding pattern. */
    fn validate_imports(&self, module: &RustModule) -> Result<(), Box<dyn Error>> {
        let context = RustSourceContext::from_items(module.items());

        let targets = context.imports().map(|target| (target, false)).chain(
            context
                .globs()
                .iter()
                .map(|(glob, _)| (glob.as_slice(), true)),
        );

        for (target, glob) in targets {
            let resolved = self
                .resolver
                .resolve(&self.krate, &self.module, target, false)?;

            if let RustResolution::Declaration { id, rest } = resolved
                && self.resolver.is_enum(&id)
                && (glob || !rest.is_empty())
            {
                return Err("importing enum variants is not supported".into());
            }
        }

        Ok(())
    }

    fn rename_declaration(&self, item: &mut Item) {
        let (identifier, function) = match item {
            Item::Struct(item) => (&mut item.ident, false),
            Item::Enum(item) => (&mut item.ident, false),
            Item::Type(item) => (&mut item.ident, false),
            Item::Trait(item) => (&mut item.ident, false),
            Item::Fn(item) => (&mut item.sig.ident, true),
            _ => return,
        };

        let id = RustDeclarationId::new(
            self.krate.clone(),
            self.module.clone(),
            identifier.to_string(),
            function,
        );

        if let Some(symbol) = self.symbols.symbol(&id)
            && *identifier != symbol
        {
            *identifier = Ident::new(symbol, identifier.span());
        }
    }

    fn type_parameters(generics: &Generics) -> BTreeSet<String> {
        generics
            .type_params()
            .map(|parameter| parameter.ident.to_string())
            .collect()
    }

    fn bind(&mut self, pattern: &Pat) {
        if let Some(scope) = self.bindings.last_mut() {
            scope.extend(BoundNames::collect(pattern));
        }
    }

    fn scoped(&mut self, visit: impl FnOnce(&mut Self)) {
        self.bindings.push(BTreeSet::new());
        visit(self);
        self.bindings.pop();
    }

    fn function(&mut self, signature: &mut syn::Signature, block: &mut syn::Block) {
        self.generics
            .push(Self::type_parameters(&signature.generics));

        self.scoped(|normalizer| {
            normalizer.visit_signature_mut(signature);

            for input in &signature.inputs {
                if let syn::FnArg::Typed(argument) = input {
                    normalizer.bind(&argument.pat);
                }
            }

            normalizer.visit_block_mut(block);
        });

        self.generics.pop();
    }

    /* The segments that replace the leading ones of a written path. */
    fn rewrite(&mut self, segments: &[String], leading_colon: bool) -> Option<Vec<String>> {
        let generic = |name: &String| self.generics.iter().any(|scope| scope.contains(name));

        if segments.first().is_some_and(generic) {
            return None;
        }

        if segments.first().is_some_and(|first| first == "Self") {
            let mut replaced = segments.to_vec();
            replaced[0] = self.self_type.clone()?;

            return Some(replaced);
        }

        let resolved = self
            .resolver
            .resolve(&self.krate, &self.module, segments, leading_colon);

        match resolved {
            Ok(RustResolution::Declaration { id, rest }) => {
                let symbol = self.symbols.symbol(&id)?.to_owned();

                if id.krate() != &self.krate && !id.is_function() {
                    self.reference_dependency(&symbol, &id);
                }

                let mut replaced = vec![symbol];
                replaced.extend(rest);

                Some(replaced)
            }

            Ok(RustResolution::External(external)) => Some(external),

            Ok(RustResolution::Module { .. }) => None,

            Err(error) => {
                self.failure.get_or_insert(error.to_string());
                None
            }
        }
    }
}

impl VisitMut for RustPathNormalizer<'_> {
    fn visit_path_mut(&mut self, path: &mut Path) {
        visit_mut::visit_path_mut(self, path);

        let segments = path
            .segments
            .iter()
            .map(|segment| segment.ident.to_string())
            .collect::<Vec<_>>();

        let Some(replaced) = self.rewrite(&segments, path.leading_colon.is_some()) else {
            return;
        };

        if replaced == segments {
            return;
        }

        let Some(span) = path.segments.first().map(|segment| segment.ident.span()) else {
            return;
        };

        /* Generic arguments stay attached to the trailing segments. */
        let mut arguments = path
            .segments
            .iter()
            .rev()
            .map(|segment| segment.arguments.clone());

        let mut rebuilt = replaced
            .iter()
            .rev()
            .map(|name| PathSegment {
                ident: match name.strip_prefix("r#") {
                    Some(raw) => Ident::new_raw(raw, span),
                    None => Ident::new(name, span),
                },
                arguments: arguments.next().unwrap_or(PathArguments::None),
            })
            .collect::<Vec<_>>();

        rebuilt.reverse();

        path.leading_colon = None;
        path.segments = rebuilt.into_iter().collect::<Punctuated<_, _>>();
    }

    /* A local binding hides any declaration sharing its name. */
    fn visit_expr_mut(&mut self, expression: &mut Expr) {
        if let Expr::Path(path) = expression
            && path.qself.is_none()
            && let Some(name) = path.path.get_ident().map(ToString::to_string)
            && self.bindings.iter().any(|scope| scope.contains(&name))
        {
            return;
        }

        visit_mut::visit_expr_mut(self, expression);
    }

    fn visit_block_mut(&mut self, block: &mut syn::Block) {
        self.scoped(|normalizer| visit_mut::visit_block_mut(normalizer, block));
    }

    /* A `let` does not see the names it introduces. */
    fn visit_local_mut(&mut self, local: &mut syn::Local) {
        if let Some(init) = &mut local.init {
            self.visit_expr_mut(&mut init.expr);

            if let Some((_, diverge)) = &mut init.diverge {
                self.visit_expr_mut(diverge);
            }
        }

        self.visit_pat_mut(&mut local.pat);
        self.bind(&local.pat);
    }

    fn visit_expr_let_mut(&mut self, expression: &mut syn::ExprLet) {
        self.visit_expr_mut(&mut expression.expr);
        self.visit_pat_mut(&mut expression.pat);
        self.bind(&expression.pat);
    }

    fn visit_expr_if_mut(&mut self, expression: &mut syn::ExprIf) {
        self.scoped(|normalizer| {
            normalizer.visit_expr_mut(&mut expression.cond);
            normalizer.visit_block_mut(&mut expression.then_branch);
        });

        if let Some((_, alternate)) = &mut expression.else_branch {
            self.visit_expr_mut(alternate);
        }
    }

    fn visit_expr_while_mut(&mut self, expression: &mut syn::ExprWhile) {
        self.scoped(|normalizer| visit_mut::visit_expr_while_mut(normalizer, expression));
    }

    fn visit_expr_for_loop_mut(&mut self, expression: &mut syn::ExprForLoop) {
        self.visit_expr_mut(&mut expression.expr);

        self.scoped(|normalizer| {
            normalizer.visit_pat_mut(&mut expression.pat);
            normalizer.bind(&expression.pat);
            normalizer.visit_block_mut(&mut expression.body);
        });
    }

    fn visit_expr_closure_mut(&mut self, closure: &mut syn::ExprClosure) {
        self.scoped(|normalizer| {
            for pattern in &closure.inputs {
                normalizer.bind(pattern);
            }

            visit_mut::visit_expr_closure_mut(normalizer, closure);
        });
    }

    fn visit_arm_mut(&mut self, arm: &mut syn::Arm) {
        self.scoped(|normalizer| {
            normalizer.bind(&arm.pat);
            visit_mut::visit_arm_mut(normalizer, arm);
        });
    }

    fn visit_impl_item_fn_mut(&mut self, method: &mut syn::ImplItemFn) {
        self.function(&mut method.sig, &mut method.block);
    }

    fn visit_item_fn_mut(&mut self, function: &mut syn::ItemFn) {
        self.function(&mut function.sig, &mut function.block);
    }

    /* Format arguments are Rust expressions too. */
    fn visit_macro_mut(&mut self, invocation: &mut Macro) {
        let Ok(mut arguments) =
            Punctuated::<Expr, Token![,]>::parse_terminated.parse2(invocation.tokens.clone())
        else {
            return;
        };

        for argument in &mut arguments {
            self.visit_expr_mut(argument);
        }

        invocation.tokens = arguments.to_token_stream();
    }

    fn visit_attribute_mut(&mut self, _: &mut syn::Attribute) {}

    fn visit_visibility_mut(&mut self, _: &mut syn::Visibility) {}
}
