use std::collections::{BTreeMap, BTreeSet};

use syn::{
    Expr, Fields, FnArg, GenericArgument, ImplItem, Item, Member, Pat, ReturnType, Signature, Type,
    parse_quote, visit_mut::VisitMut,
};

use crate::ecosystem_rust::{
    DerivedDefault, RustIdentifier, RustInteger, RustOperand, SerdeAttributes, SynTypeReading,
    TypeSubstitution,
};

pub(crate) struct RustExpressionTypes<'a> {
    items: &'a [Item],
    owner: String,
    bindings: BTreeMap<String, Type>,
}

impl<'a> RustExpressionTypes<'a> {
    pub(crate) fn new(items: &'a [Item], owner: String, signature: &Signature) -> Self {
        let mut bindings = BTreeMap::new();

        for input in &signature.inputs {
            if let FnArg::Typed(argument) = input
                && let Pat::Ident(identifier) = argument.pat.as_ref()
            {
                bindings.insert(identifier.ident.to_string(), argument.ty.as_ref().clone());
            }
        }

        Self {
            items,
            owner,
            bindings,
        }
    }

    pub(crate) fn bindings(&self) -> BTreeMap<String, Type> {
        self.bindings.clone()
    }

    pub(crate) fn restore_bindings(&mut self, bindings: BTreeMap<String, Type>) {
        self.bindings = bindings;
    }

    pub(crate) fn items(&self) -> &'a [Item] {
        self.items
    }

    pub(crate) fn type_name_of(&self, expression: &Expr) -> Option<String> {
        self.infer(expression)
            .as_ref()
            .and_then(syn::Type::type_name)
    }

    /* The crate's own struct or enum behind a type, whatever it is named. */
    pub(crate) fn declared_name(&self, ty: &Type) -> Option<String> {
        match ty {
            Type::Reference(reference) => self.declared_name(&reference.elem),
            Type::Paren(parenthesized) => self.declared_name(&parenthesized.elem),
            Type::Group(group) => self.declared_name(&group.elem),

            Type::Path(path) if path.path.segments.len() == 1 => {
                let name = path.path.segments[0].ident.to_string();

                self.items
                    .iter()
                    .any(|item| match item {
                        Item::Struct(item) => item.ident == name.as_str(),
                        Item::Enum(item) => item.ident == name.as_str(),
                        _ => false,
                    })
                    .then_some(name)
            }

            _ => None,
        }
    }

    /* The standard type behind a type, never a declaration sharing its name. */
    pub(crate) fn std_name(&self, ty: &Type) -> Option<String> {
        match ty {
            Type::Reference(reference) => self.std_name(&reference.elem),
            Type::Paren(parenthesized) => self.std_name(&parenthesized.elem),
            Type::Group(group) => self.std_name(&group.elem),
            Type::Slice(_) | Type::Array(_) => Some("Vec".to_owned()),

            Type::Path(path) => {
                if self.declared_name(ty).is_some() {
                    return None;
                }

                let name = path.path.segments.last()?.ident.to_string();

                if matches!(name.as_str(), "Box" | "Rc" | "Arc") {
                    return self.std_name(&ty.type_argument(0)?);
                }

                Some(name)
            }

            _ => None,
        }
    }

    pub(crate) fn operand(&self, expression: &Expr) -> RustOperand {
        match expression {
            Expr::Paren(value) => return self.operand(&value.expr),
            Expr::Group(value) => return self.operand(&value.expr),
            Expr::Lit(literal) => match &literal.lit {
                syn::Lit::Int(value) if value.suffix().is_empty() => {
                    return RustOperand::IntegerLiteral;
                }

                syn::Lit::Float(value) if value.suffix().is_empty() => return RustOperand::Double,
                _ => {}
            },
            Expr::Path(path) if path.path.is_ident("None") => return RustOperand::None,
            _ => {}
        }

        match self.infer(expression) {
            Some(ty) => self.operand_of(&ty),
            None => RustOperand::Unknown,
        }
    }

    pub(crate) fn operand_of(&self, ty: &Type) -> RustOperand {
        if let Some(name) = self.declared_name(ty) {
            return self.declared_operand(&name);
        }

        match self.std_name(ty).as_deref() {
            Some(name) if RustInteger::names_integer_type(name) => {
                RustOperand::Integer(name.to_owned())
            }
            Some("f32") => RustOperand::Single,
            Some("f64") => RustOperand::Double,
            Some("bool") => RustOperand::Boolean,
            Some("String" | "str" | "char") => RustOperand::Text,
            _ => RustOperand::Composite,
        }
    }

    /* Only a fieldless, externally tagged enum is represented by a string. */
    fn declared_operand(&self, name: &str) -> RustOperand {
        let Some(enumeration) = self.items.iter().find_map(|item| match item {
            Item::Enum(enumeration) if enumeration.ident == name => Some(enumeration),
            _ => None,
        }) else {
            return RustOperand::Composite;
        };

        let Ok(attributes) = SerdeAttributes::parse(&enumeration.attrs) else {
            return RustOperand::Composite;
        };

        let custom_equality = self.implements(name, &["PartialEq", "PartialOrd"]);

        if custom_equality
            || attributes.tag().is_some()
            || attributes.untagged()
            || enumeration
                .variants
                .iter()
                .any(|variant| !matches!(variant.fields, Fields::Unit))
            || Self::confuses_variants(enumeration, &attributes)
        {
            return RustOperand::Composite;
        }

        let renamed = enumeration.variants.iter().any(|variant| {
            let source = variant.ident.to_string();

            SerdeAttributes::parse(&variant.attrs)
                .and_then(|variant| {
                    variant.serialized_variant_name(&source, attributes.rename_all())
                })
                .is_ok_and(|serialized| serialized != source)
        });

        RustOperand::UnitEnum { renamed }
    }

    /* Two variants serialized alike cannot be compared by their values. */
    fn confuses_variants(enumeration: &syn::ItemEnum, attributes: &SerdeAttributes) -> bool {
        let mut names = BTreeSet::new();

        enumeration.variants.iter().any(|variant| {
            SerdeAttributes::parse(&variant.attrs)
                .and_then(|parsed| {
                    parsed.serialized_variant_name(
                        &variant.ident.to_string(),
                        attributes.rename_all(),
                    )
                })
                .map_or(true, |name| !names.insert(name))
        })
    }

    pub(crate) fn implements(&self, owner: &str, traits: &[&str]) -> bool {
        self.items.iter().any(|item| {
            let Item::Impl(implementation) = item else {
                return false;
            };

            implementation.trait_.as_ref().is_some_and(|(path, _)| {
                path.segments
                    .last()
                    .is_some_and(|segment| traits.iter().any(|name| segment.ident == name))
            }) && implementation.self_ty.type_name().as_deref() == Some(owner)
        })
    }

    pub(crate) fn has_inherent_method(&self, owner: &str, name: &str) -> bool {
        self.method_return_type(owner, name).is_some()
    }

    /* A value Rust copies implicitly although JavaScript would alias it. */
    pub(crate) fn is_copy_composite(&self, ty: &Type) -> bool {
        match ty {
            Type::Array(_) => true,
            Type::Tuple(tuple) => !tuple.elems.is_empty(),
            Type::Paren(parenthesized) => self.is_copy_composite(&parenthesized.elem),
            Type::Group(group) => self.is_copy_composite(&group.elem),
            Type::Reference(_) => false,

            _ => {
                if let Some(name) = self.declared_name(ty) {
                    if self.declared_operand(&name).has_value_identity() {
                        return false;
                    }

                    return self.implements(&name, &["Copy"])
                        || self.items.iter().any(|item| match item {
                            Item::Struct(structure) if structure.ident == name.as_str() => {
                                structure.derives("Copy").unwrap_or(true)
                            }

                            Item::Enum(enumeration) if enumeration.ident == name.as_str() => {
                                enumeration.attrs.iter().any(|attribute| {
                                    attribute.path().is_ident("derive")
                                        && attribute
                                            .parse_args_with(
                                                syn::punctuated::Punctuated::<
                                                    syn::Path,
                                                    syn::Token![,],
                                                >::parse_terminated,
                                            )
                                            .is_ok_and(|paths| {
                                                paths.iter().any(|path| {
                                                    path.segments.last().is_some_and(|segment| {
                                                        segment.ident == "Copy"
                                                    })
                                                })
                                            })
                                })
                            }

                            _ => false,
                        });
                }

                match ty.type_name().as_deref() {
                    Some("Option") => ty
                        .type_argument(0)
                        .is_some_and(|element| self.is_copy_composite(&element)),

                    Some("Result") => {
                        let arguments = [0, 1]
                            .into_iter()
                            .filter_map(|index| ty.type_argument(index))
                            .collect::<Vec<_>>();

                        arguments.len() == 2
                            && arguments
                                .iter()
                                .any(|element| self.is_copy_composite(element))
                            && arguments.iter().all(|element| {
                                self.is_copy_composite(element)
                                    || matches!(
                                        self.operand_of(element),
                                        RustOperand::Integer(_)
                                            | RustOperand::Single
                                            | RustOperand::Double
                                            | RustOperand::Boolean
                                    )
                                    || element.type_name().as_deref() == Some("char")
                            })
                    }

                    _ => false,
                }
            }
        }
    }

    /*
     * A structure emitted as a plain object type, holding only values that
     * JavaScript cannot mutate in place: copying its fields copies it whole.
     */
    pub(crate) fn is_flat_record(&self, ty: &Type) -> bool {
        let Some(name) = self.declared_name(ty) else {
            return false;
        };

        let Some(structure) = self.items.iter().find_map(|item| match item {
            Item::Struct(structure) if structure.ident == name.as_str() => Some(structure),
            _ => None,
        }) else {
            return false;
        };

        let is_class = structure.derives_default().unwrap_or(true)
            || self.items.iter().any(|item| {
                matches!(item, Item::Impl(implementation)
                    if implementation.trait_.is_none()
                        && implementation.self_ty.type_name().as_deref() == Some(name.as_str())
                        && implementation
                            .items
                            .iter()
                            .any(|member| matches!(member, syn::ImplItem::Fn(_))))
            });

        !is_class
            && matches!(structure.fields, Fields::Named(_))
            && structure.fields.iter().all(|field| {
                self.operand_of(&field.ty).has_value_identity()
                    || self.std_name(&field.ty).as_deref() == Some("Duration")
            })
    }

    /* Whether copying the elements one by one copies the whole value. */
    pub(crate) fn is_shallow_copyable(&self, ty: &Type) -> bool {
        match ty {
            Type::Paren(parenthesized) => self.is_shallow_copyable(&parenthesized.elem),
            Type::Group(group) => self.is_shallow_copyable(&group.elem),
            Type::Array(array) => self.operand_of(&array.elem).has_value_identity(),
            Type::Tuple(tuple) => tuple
                .elems
                .iter()
                .all(|element| self.operand_of(element).has_value_identity()),
            _ => false,
        }
    }

    /* Whether a declared type of `owner`'s code is a sorted collection. */
    pub(crate) fn is_ordered(items: &'a [Item], owner: &str, ty: &Type) -> bool {
        Self {
            items,
            owner: owner.to_owned(),
            bindings: BTreeMap::new(),
        }
        .is_ordered_collection(ty)
    }

    fn is_ordered_collection(&self, ty: &Type) -> bool {
        self.resolve_alias(ty, &mut BTreeSet::new())
            .and_then(|ty| self.std_name(&ty))
            .is_some_and(|name| matches!(name.as_str(), "BTreeMap" | "BTreeSet"))
    }

    /* One spelling for every way of writing the same type. */
    pub(crate) fn canonical(&self, ty: &Type) -> Option<Type> {
        let mut resolved = self.resolve_alias(ty, &mut BTreeSet::new())?;

        let Type::Path(path) = &mut resolved else {
            return Some(resolved);
        };

        let names = path
            .path
            .segments
            .iter()
            .map(|segment| segment.ident.to_string())
            .collect::<Vec<_>>();

        let names = names.iter().map(String::as_str).collect::<Vec<_>>();
        let mut arguments = path.path.segments.last()?.arguments.clone();

        if let syn::PathArguments::AngleBracketed(bracketed) = &mut arguments {
            for argument in &mut bracketed.args {
                if let GenericArgument::Type(argument) = argument {
                    *argument = self.canonical(argument)?;
                }
            }
        }

        let spelling: syn::Path = match names.as_slice() {
            [
                "std" | "core" | "alloc",
                ..,
                name @ ("String" | "Vec" | "Option" | "Box"),
            ] => syn::parse_str(name).ok()?,

            ["std" | "core", "result", "Result"] => parse_quote!(Result),

            ["std", "io", "Result"] => {
                let value = resolved.type_argument(0)?;
                let value = self.canonical(&value)?;

                return Some(parse_quote!(Result<#value, std::io::Error>));
            }

            ["tokio_tungstenite", "tungstenite", rest @ ..] => {
                syn::parse_str(&format!("tungstenite::{}", rest.join("::"))).ok()?
            }

            _ => {
                if let Some(segment) = path.path.segments.last_mut() {
                    segment.arguments = arguments;
                }

                path.path.leading_colon = None;

                return Some(resolved);
            }
        };

        path.path = spelling;
        path.path.segments.last_mut()?.arguments = arguments;

        Some(resolved)
    }

    pub(crate) fn bind(&mut self, pattern: &Pat, inferred: Option<Type>) {
        match pattern {
            Pat::Ident(identifier) => {
                let name = identifier.ident.to_string();

                if let Some(inferred) = inferred {
                    self.bindings.insert(name, inferred);
                } else {
                    self.bindings.remove(&name);
                }
            }

            Pat::Type(typed) => {
                self.bind(&typed.pat, Some(typed.ty.as_ref().clone()));
            }

            Pat::Reference(reference) => {
                self.bind(&reference.pat, inferred);
            }

            Pat::Tuple(tuple) => {
                if let Some(Type::Tuple(ty)) = inferred {
                    for (pattern, element) in tuple.elems.iter().zip(ty.elems) {
                        self.bind(pattern, Some(element));
                    }
                }
            }

            Pat::TupleStruct(tuple) => {
                let variant = tuple
                    .path
                    .segments
                    .last()
                    .map(|segment| segment.ident.to_string());

                let payload = match variant.as_deref() {
                    Some("Some" | "Ok") => inferred
                        .as_ref()
                        .and_then(|ty| syn::Type::type_argument(ty, 0)),

                    Some("Err") => inferred
                        .as_ref()
                        .and_then(|ty| syn::Type::type_argument(ty, 1)),

                    _ => match self.variant_fields(&tuple.path) {
                        Some(Fields::Unnamed(fields)) if fields.unnamed.len() == 1 => {
                            fields.unnamed.first().map(|field| field.ty.clone())
                        }

                        _ => self.web_socket_message(&tuple.path).map(|(_, ty)| ty),
                    },
                };

                if let Some(pattern) = tuple.elems.first() {
                    self.bind(pattern, payload);
                }
            }

            _ => {}
        }
    }

    /*
     * A variant of the tungstenite message, which the Node runtime represents
     * as an externally tagged value, with the type of its payload.
     */
    pub(crate) fn web_socket_message(&self, path: &syn::Path) -> Option<(String, Type)> {
        let segments: Vec<_> = path
            .segments
            .iter()
            .map(|segment| segment.ident.to_string())
            .collect();
        let names: Vec<_> = segments.iter().map(String::as_str).collect();

        let variant = match names.as_slice() {
            ["tokio_tungstenite", "tungstenite", "Message", variant]
            | [
                "tokio_tungstenite",
                "tungstenite",
                "protocol",
                "Message",
                variant,
            ]
            | ["tungstenite", "Message", variant]
            | ["tungstenite", "protocol", "Message", variant] => (*variant).to_owned(),
            _ => return None,
        };

        let payload = match variant.as_str() {
            "Text" => parse_quote!(String),
            "Binary" | "Ping" | "Pong" | "Close" | "Frame" => parse_quote!(Vec<u8>),
            _ => return None,
        };

        Some((variant, payload))
    }

    pub(crate) fn variant_fields(&self, path: &syn::Path) -> Option<&Fields> {
        let mut segments = path.segments.iter().rev();

        let variant = &segments.next()?.ident;

        let name = segments.next()?.ident.to_string();

        let name = if name == "Self" { &self.owner } else { &name };

        self.items.iter().find_map(|item| {
            let Item::Enum(enumeration) = item else {
                return None;
            };

            if enumeration.ident != name.as_str() {
                return None;
            }

            enumeration
                .variants
                .iter()
                .find(|candidate| candidate.ident == *variant)
                .map(|candidate| &candidate.fields)
        })
    }

    pub(crate) fn is_named_structure(&self, ty: &Type) -> bool {
        let Some(name) = syn::Type::type_name(ty) else {
            return false;
        };

        self.items.iter().any(|item| {
            matches!(
                item,
                Item::Struct(structure)
                    if structure.ident == name.as_str()
                        && matches!(&structure.fields, Fields::Named(_))
            )
        })
    }

    fn infer_closure(&self, expression: &Expr, input: Option<Type>) -> Option<Type> {
        /* A variant constructor passed by name yields its enumeration. */
        if let Expr::Path(path) = expression
            && self.variant_fields(&path.path).is_some()
        {
            let owner = path.path.segments.iter().rev().nth(1)?.ident.to_string();

            return syn::parse_str(&owner).ok();
        }

        let Expr::Closure(closure) = expression else {
            return None;
        };

        if let syn::ReturnType::Type(_, output) = &closure.output {
            return Some(output.as_ref().clone());
        }

        let mut scope = Self {
            items: self.items,
            owner: self.owner.clone(),
            bindings: self.bindings.clone(),
        };

        for (index, pattern) in closure.inputs.iter().enumerate() {
            scope.bind(pattern, if index == 0 { input.clone() } else { None });
        }

        scope.infer(&closure.body)
    }

    pub(crate) fn infer(&self, expression: &Expr) -> Option<Type> {
        let inferred = self.infer_expression(expression)?;

        self.resolve_alias(&inferred, &mut BTreeSet::new())
    }

    fn resolve_alias(&self, ty: &Type, active: &mut BTreeSet<String>) -> Option<Type> {
        match ty {
            Type::Paren(parenthesized) => self.resolve_alias(&parenthesized.elem, active),

            Type::Group(group) => self.resolve_alias(&group.elem, active),

            Type::Reference(reference) => {
                let mut reference = reference.clone();

                reference.elem = Box::new(self.resolve_alias(&reference.elem, active)?);

                Some(Type::Reference(reference))
            }

            Type::Path(path) if path.qself.is_none() && path.path.segments.len() == 1 => {
                let name = path.path.segments.last()?.ident.to_string();

                let alias = self.items.iter().find_map(|item| match item {
                    Item::Type(alias) if alias.ident == name.as_str() => Some(alias),

                    _ => None,
                });

                let Some(alias) = alias else {
                    return Some(ty.clone());
                };

                let mut target = alias.ty.as_ref().clone();

                if !alias.generics.params.is_empty() {
                    let arguments = alias
                        .generics
                        .type_params()
                        .enumerate()
                        .map(|(index, parameter)| {
                            Some((parameter.ident.to_string(), ty.type_argument(index)?))
                        })
                        .collect::<Option<BTreeMap<_, _>>>();

                    let Some(arguments) = arguments else {
                        return Some(ty.clone());
                    };

                    TypeSubstitution::new(arguments).visit_type_mut(&mut target);
                }

                if !active.insert(name.clone()) {
                    return None;
                }

                let resolved = self.resolve_alias(&target, active);

                active.remove(&name);

                resolved
            }

            _ => Some(ty.clone()),
        }
    }

    fn infer_expression(&self, expression: &Expr) -> Option<Type> {
        match expression {
            Expr::Path(path) => {
                let segment = path.path.segments.last()?;

                let name = segment.ident.to_string();

                if path.path.segments.len() == 1 {
                    if name == "self" {
                        return syn::parse_str(&self.owner).ok();
                    }

                    if let Some(ty) = self.bindings.get(&name) {
                        return Some(ty.clone());
                    }

                    if self.items.iter().any(|item| {
                        matches!(item, Item::Struct(structure)
                            if structure.ident == name.as_str()
                                && matches!(structure.fields, Fields::Unit))
                    }) {
                        return syn::parse_str(&name).ok();
                    }

                    return None;
                }

                if self.variant_fields(&path.path).is_some() {
                    let owner = path.path.segments.iter().rev().nth(1)?.ident.to_string();

                    return syn::parse_str(&owner).ok();
                }

                None
            }

            Expr::Field(field) => {
                let owner = syn::Type::type_name(&self.infer(&field.base)?)?;

                let Member::Named(name) = &field.member else {
                    return None;
                };

                self.items.iter().find_map(|item| {
                    let Item::Struct(structure) = item else {
                        return None;
                    };

                    if structure.ident != owner.as_str() {
                        return None;
                    }

                    structure.fields.iter().find_map(|candidate| {
                        if candidate.ident.as_ref() == Some(name) {
                            Some(candidate.ty.clone())
                        } else {
                            None
                        }
                    })
                })
            }

            Expr::Reference(reference) => {
                let element = self.infer(&reference.expr)?;

                if reference.mutability.is_some() {
                    Some(parse_quote!(&mut #element))
                } else {
                    Some(parse_quote!(&#element))
                }
            }

            Expr::Array(array) => {
                let element = array
                    .elems
                    .first()
                    .and_then(|element| self.infer(element))
                    .unwrap_or_else(|| parse_quote!(_));

                let length = syn::LitInt::new(
                    &array.elems.len().to_string(),
                    array.bracket_token.span.open(),
                );

                Some(parse_quote!([#element; #length]))
            }

            Expr::Tuple(tuple) => {
                let elements = tuple
                    .elems
                    .iter()
                    .map(|element| self.infer(element).unwrap_or_else(|| parse_quote!(_)))
                    .collect::<Vec<_>>();

                Some(parse_quote!((#(#elements,)*)))
            }

            Expr::Paren(parenthesized) => self.infer(&parenthesized.expr),

            Expr::Group(group) => self.infer(&group.expr),

            Expr::Await(awaited) => self.infer(&awaited.base),

            Expr::Lit(literal) => match &literal.lit {
                syn::Lit::Float(value) if !value.suffix().is_empty() => {
                    syn::parse_str::<syn::Type>(value.suffix()).ok()
                }
                syn::Lit::Int(value) if !value.suffix().is_empty() => {
                    syn::parse_str(value.suffix()).ok()
                }

                syn::Lit::Bool(_) => Some(parse_quote!(bool)),

                syn::Lit::Str(_) => Some(parse_quote!(str)),

                syn::Lit::Char(_) => Some(parse_quote!(char)),

                _ => None,
            },

            Expr::Index(index) => {
                let receiver = self.infer(&index.expr)?;

                syn::Type::type_argument(&receiver, 0)
            }

            Expr::Struct(structure) => {
                let name = structure.path.segments.last()?.ident.to_string();

                syn::parse_str(&name).ok()
            }

            Expr::Block(block) => {
                let mut scope = Self {
                    items: self.items,
                    owner: self.owner.clone(),
                    bindings: self.bindings.clone(),
                };

                for statement in &block.block.stmts {
                    match statement {
                        syn::Stmt::Local(local) => {
                            let inferred =
                                local.init.as_ref().and_then(|init| scope.infer(&init.expr));

                            scope.bind(&local.pat, inferred);
                        }

                        syn::Stmt::Expr(expression, None) => {
                            return scope.infer(expression);
                        }

                        _ => {}
                    }
                }

                Some(parse_quote!(()))
            }

            Expr::Call(call) => {
                let Expr::Path(path) = call.func.as_ref() else {
                    return None;
                };

                let mut segments = path.path.segments.iter().rev();

                let method = segments.next()?.ident.to_string();

                if method == "Some" {
                    let value = self.infer(call.args.first()?)?;

                    return Some(parse_quote!(Option<#value>));
                }

                let owner = segments.next().map(|segment| segment.ident.to_string());

                /* These two runtime functions may be called through a `use` item. */
                if method == "accept_async_with_config"
                    && matches!(owner.as_deref(), None | Some("tokio_tungstenite"))
                {
                    return Some(parse_quote!(
                        Result<tokio_tungstenite::WebSocketStream, tokio_tungstenite::tungstenite::Error>
                    ));
                }

                if method == "timeout" && matches!(owner.as_deref(), None | Some("time")) {
                    let output = self.infer(call.args.iter().nth(1)?)?;

                    return Some(parse_quote!(Result<#output, tokio::time::error::Elapsed>));
                }

                let owner = owner?;

                if owner == "WebSocketConfig" && method == "default" {
                    return Some(parse_quote!(WebSocketConfig));
                }

                if owner == "TcpListener" && method == "bind" {
                    return Some(parse_quote!(Result<std::net::TcpListener, std::io::Error>));
                }

                if owner == "env" && method == "args" {
                    return Some(parse_quote!(RustIterator<String>));
                }

                if method == "default"
                    && self.items.iter().any(|item| {
                        matches!(
                            item,
                            Item::Struct(structure)
                                if structure.ident == owner.as_str()
                        )
                    })
                {
                    return syn::parse_str(&owner).ok();
                }

                if method == "from" && (RustInteger::names_integer_type(&owner)) {
                    return syn::parse_str(&owner).ok();
                }

                self.method_return_type(&owner, &method)
            }

            Expr::MethodCall(call) => {
                let receiver = self.infer(&call.receiver)?;
                let method = call.method.to_string();

                if let Some(owner) = self.declared_name(&receiver) {
                    return self
                        .method_return_type(&owner, &method)
                        .or_else(|| (method == "clone").then_some(receiver));
                }

                let name = self.std_name(&receiver)?;

                match (name.as_str(), method.as_str()) {
                    (
                        "Vec" | "String" | "str" | "BTreeMap" | "HashMap" | "BTreeSet" | "HashSet",
                        "len",
                    )
                    | ("RustIterator", "count") => Some(parse_quote!(usize)),

                    (
                        "Vec" | "String" | "str" | "BTreeMap" | "HashMap" | "BTreeSet" | "HashSet",
                        "is_empty",
                    )
                    | ("RustIterator", "any" | "all") => Some(parse_quote!(bool)),

                    ("Vec", "get" | "first" | "last" | "pop") | ("RustIterator", "next") => {
                        let value = syn::Type::type_argument(&receiver, 0)?;

                        Some(parse_quote!(Option<#value>))
                    }

                    ("Vec", "push" | "clear" | "truncate" | "reverse") => Some(parse_quote!(())),

                    ("RustIterator", "skip" | "take") => Some(receiver),

                    ("BTreeMap" | "HashMap", "get") => {
                        let value = syn::Type::type_argument(&receiver, 1)?;

                        Some(parse_quote!(Option<#value>))
                    }

                    ("BTreeMap" | "HashMap", "insert") => {
                        let value = syn::Type::type_argument(&receiver, 1)?;

                        Some(parse_quote!(Option<#value>))
                    }

                    ("BTreeMap" | "HashMap" | "BTreeSet" | "HashSet", "clear") => {
                        Some(parse_quote!(()))
                    }

                    ("Option", "copied") => Some(receiver),

                    (_, "clone") => Some(receiver),

                    ("String" | "str", "as_bytes") => Some(parse_quote!(&[u8])),

                    ("Vec", "to_vec") => {
                        let value = receiver.type_argument(0)?;

                        Some(parse_quote!(Vec<#value>))
                    }

                    ("WebSocketConfig", "max_message_size" | "max_frame_size") => {
                        Some(parse_quote!(WebSocketConfig))
                    }

                    ("SocketAddr", "ip") => Some(parse_quote!(std::net::IpAddr)),

                    ("IpAddr" | "Ipv4Addr" | "Ipv6Addr", "is_loopback") => Some(parse_quote!(bool)),

                    ("TcpListener", "local_addr") => {
                        Some(parse_quote!(Result<std::net::SocketAddr, std::io::Error>))
                    }

                    ("TcpListener", "accept") => Some(parse_quote!(
                        Result<(std::net::TcpStream, std::net::SocketAddr), std::io::Error>
                    )),

                    ("WebSocketStream", "send" | "close") => Some(parse_quote!(
                        Result<(), tokio_tungstenite::tungstenite::Error>
                    )),

                    ("WebSocketStream", "next") => Some(parse_quote!(
                        Option<
                            Result<
                                tokio_tungstenite::tungstenite::Message,
                                tokio_tungstenite::tungstenite::Error,
                            >,
                        >
                    )),

                    ("Option", "unwrap_or_default") => syn::Type::type_argument(&receiver, 0),

                    ("String" | "str", "to_owned") | (_, "to_string") => Some(parse_quote!(String)),

                    ("String" | "str", "as_str") => Some(parse_quote!(&str)),

                    ("String" | "str", "split_once") => Some(parse_quote!(Option<(&str, &str)>)),

                    ("String" | "str", "parse") => {
                        let argument = call.turbofish.as_ref()?.args.first()?;

                        let GenericArgument::Type(value) = argument else {
                            return None;
                        };

                        Some(parse_quote!(Result<#value, RustParseIntError>))
                    }

                    ("Option", "map") => {
                        let input = syn::Type::type_argument(&receiver, 0)?;
                        let output = self.infer_closure(call.args.first()?, Some(input))?;

                        Some(parse_quote!(Option<#output>))
                    }

                    ("Option", "and_then") => {
                        let input = syn::Type::type_argument(&receiver, 0)?;

                        self.infer_closure(call.args.first()?, Some(input))
                    }

                    ("Result", "map" | "map_err") => {
                        let value = syn::Type::type_argument(&receiver, 0)?;
                        let error = syn::Type::type_argument(&receiver, 1)?;

                        if method == "map" {
                            let output = self.infer_closure(call.args.first()?, Some(value))?;

                            Some(parse_quote!(Result<#output, #error>))
                        } else {
                            let output = self.infer_closure(call.args.first()?, Some(error))?;

                            Some(parse_quote!(Result<#value, #output>))
                        }
                    }

                    ("Result", "and_then" | "or_else") => {
                        let argument = usize::from(method == "or_else");
                        let input = syn::Type::type_argument(&receiver, argument)?;

                        let expression = call.args.first()?;

                        if let Some(output) = self.infer_closure(expression, Some(input.clone())) {
                            return Some(output);
                        }

                        let Expr::Closure(closure) = expression else {
                            return None;
                        };

                        let Expr::Call(constructor) = closure.body.as_ref() else {
                            return None;
                        };

                        let Expr::Path(path) = constructor.func.as_ref() else {
                            return None;
                        };

                        let variant = path.path.segments.last()?.ident.to_string();

                        let mut scope = Self {
                            items: self.items,
                            owner: self.owner.clone(),
                            bindings: self.bindings.clone(),
                        };

                        if let Some(pattern) = closure.inputs.first() {
                            scope.bind(pattern, Some(input));
                        }

                        let output = scope.infer(constructor.args.first()?)?;

                        match (method.as_str(), variant.as_str()) {
                            ("and_then", "Ok") => {
                                let error = syn::Type::type_argument(&receiver, 1)?;

                                Some(parse_quote!(Result<#output, #error>))
                            }

                            ("or_else", "Err") => {
                                let value = syn::Type::type_argument(&receiver, 0)?;

                                Some(parse_quote!(Result<#value, #output>))
                            }

                            _ => None,
                        }
                    }

                    ("String" | "str", "contains" | "starts_with" | "ends_with")
                    | ("BTreeMap" | "HashMap", "contains_key")
                    | ("BTreeSet" | "HashSet", "contains" | "remove") => Some(parse_quote!(bool)),

                    ("BTreeMap" | "HashMap", "remove") => {
                        let value = syn::Type::type_argument(&receiver, 1)?;

                        Some(parse_quote!(Option<#value>))
                    }

                    (
                        name,
                        "checked_add" | "checked_sub" | "checked_mul" | "checked_div"
                        | "checked_rem",
                    ) if RustInteger::names_integer_type(name) => {
                        Some(parse_quote!(Option<#receiver>))
                    }

                    (name, "unsigned_abs")
                        if RustInteger::parse(name).is_some_and(RustInteger::is_signed)
                            || name == "isize" =>
                    {
                        syn::parse_str(&format!("u{}", &name[1..])).ok()
                    }

                    ("Vec", "iter" | "iter_mut") => {
                        let value = syn::Type::type_argument(&receiver, 0)?;

                        Some(parse_quote!(RustIterator<#value>))
                    }

                    ("RustIterator", "find") => {
                        let value = syn::Type::type_argument(&receiver, 0)?;

                        Some(parse_quote!(Option<#value>))
                    }

                    ("RustIterator", "filter") => Some(receiver),

                    ("RustIterator", "collect") => {
                        let value = syn::Type::type_argument(&receiver, 0)?;

                        Some(parse_quote!(Vec<#value>))
                    }

                    ("Option", "ok_or") => {
                        let value = syn::Type::type_argument(&receiver, 0)?;
                        let error = self.infer(call.args.first()?)?;

                        Some(parse_quote!(Result<#value, #error>))
                    }

                    ("Option", "filter" | "or" | "or_else") => Some(receiver),

                    ("Option", "is_some" | "is_none") | ("Result", "is_ok" | "is_err") => {
                        Some(parse_quote!(bool))
                    }

                    ("Option", "ok_or_else") => {
                        let value = syn::Type::type_argument(&receiver, 0)?;

                        let error = self.infer_closure(call.args.first()?, None)?;

                        Some(parse_quote!(Result<#value, #error>))
                    }

                    ("Option" | "Result", "unwrap" | "unwrap_or" | "unwrap_or_else") => {
                        syn::Type::type_argument(&receiver, 0)
                    }

                    _ => None,
                }
            }

            Expr::Unary(value) => {
                let ty = self.infer(&value.expr)?;

                match ty {
                    Type::Reference(reference) if matches!(value.op, syn::UnOp::Deref(_)) => {
                        Some(*reference.elem)
                    }

                    ty => Some(ty),
                }
            }

            Expr::Cast(cast) => Some(cast.ty.as_ref().clone()),

            Expr::Try(tried) => {
                let ty = self.infer(&tried.expr)?;

                syn::Type::type_argument(&ty, 0)
            }

            Expr::Binary(binary) => match binary.op {
                syn::BinOp::Eq(_)
                | syn::BinOp::Ne(_)
                | syn::BinOp::Lt(_)
                | syn::BinOp::Le(_)
                | syn::BinOp::Gt(_)
                | syn::BinOp::Ge(_)
                | syn::BinOp::And(_)
                | syn::BinOp::Or(_) => Some(parse_quote!(bool)),

                syn::BinOp::AddAssign(_)
                | syn::BinOp::SubAssign(_)
                | syn::BinOp::MulAssign(_)
                | syn::BinOp::DivAssign(_)
                | syn::BinOp::RemAssign(_)
                | syn::BinOp::BitAndAssign(_)
                | syn::BinOp::BitOrAssign(_)
                | syn::BinOp::BitXorAssign(_)
                | syn::BinOp::ShlAssign(_)
                | syn::BinOp::ShrAssign(_) => Some(parse_quote!(())),

                syn::BinOp::Shl(_) | syn::BinOp::Shr(_) => self.infer(&binary.left),

                syn::BinOp::Add(_)
                | syn::BinOp::Sub(_)
                | syn::BinOp::Mul(_)
                | syn::BinOp::Div(_)
                | syn::BinOp::Rem(_)
                | syn::BinOp::BitAnd(_)
                | syn::BinOp::BitOr(_)
                | syn::BinOp::BitXor(_) => self
                    .infer(&binary.left)
                    .or_else(|| self.infer(&binary.right)),

                _ => None,
            },

            _ => None,
        }
    }

    fn method_return_type(&self, owner: &str, name: &str) -> Option<Type> {
        let owner = if owner == "Self" {
            self.owner.as_str()
        } else {
            owner
        };

        self.items.iter().find_map(|item| {
            let Item::Impl(implementation) = item else {
                return None;
            };

            if implementation.trait_.is_some()
                || syn::Type::type_name(&implementation.self_ty).as_deref() != Some(owner)
            {
                return None;
            }

            implementation.items.iter().find_map(|item| {
                let ImplItem::Fn(method) = item else {
                    return None;
                };

                if str::source_name(&method.sig.ident.to_string()) != str::source_name(name) {
                    return None;
                }

                match &method.sig.output {
                    ReturnType::Type(_, ty) => {
                        if syn::Type::type_name(ty).as_deref() == Some("Self") {
                            syn::parse_str(owner).ok()
                        } else {
                            Some(ty.as_ref().clone())
                        }
                    }

                    ReturnType::Default => Some(parse_quote!(())),
                }
            })
        })
    }

    pub(crate) fn iterator_element(&self, expression: &Expr) -> Option<Type> {
        let ty = self.infer(expression)?;
        let name = syn::Type::type_name(&ty)?;

        match name.as_str() {
            "Vec" | "RustIterator" => syn::Type::type_argument(&ty, 0),

            "BTreeMap" | "HashMap" => {
                let key = syn::Type::type_argument(&ty, 0)?;
                let value = syn::Type::type_argument(&ty, 1)?;

                Some(parse_quote!((#key, #value)))
            }

            _ => None,
        }
    }
}
