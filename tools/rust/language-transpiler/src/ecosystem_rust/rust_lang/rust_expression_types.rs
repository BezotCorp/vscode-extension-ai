use std::collections::{BTreeMap, BTreeSet};

use syn::{
    Expr, Fields, FnArg, GenericArgument, ImplItem, Item, Member, Pat, ReturnType, Signature, Type,
    parse_quote,
};

use crate::ecosystem_rust::{RustInteger, SynTypeReading};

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

                        _ => None,
                    },
                };

                if let Some(pattern) = tuple.elems.first() {
                    self.bind(pattern, payload);
                }
            }

            _ => {}
        }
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

            Type::Path(path) if path.qself.is_none() => {
                let name = path.path.segments.last()?.ident.to_string();

                let alias = self.items.iter().find_map(|item| match item {
                    Item::Type(alias) if alias.ident == name.as_str() => Some(alias),

                    _ => None,
                });

                let Some(alias) = alias else {
                    return Some(ty.clone());
                };

                if !alias.generics.params.is_empty() {
                    return Some(ty.clone());
                }

                if !active.insert(name.clone()) {
                    return None;
                }

                let resolved = self.resolve_alias(&alias.ty, active);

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

                    return self.bindings.get(&name).cloned();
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

            Expr::Reference(reference) => self.infer(&reference.expr),

            Expr::Paren(parenthesized) => self.infer(&parenthesized.expr),

            Expr::Group(group) => self.infer(&group.expr),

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

                let owner = segments.next()?.ident.to_string();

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
                let name = syn::Type::type_name(&receiver)?;
                let method = call.method.to_string();

                if let Some(result) = self.method_return_type(&name, &method) {
                    return Some(result);
                }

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

                    ("Option", "unwrap_or_default") => syn::Type::type_argument(&receiver, 0),

                    ("String" | "str", "clone" | "to_owned" | "to_string") => {
                        Some(parse_quote!(String))
                    }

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

            Expr::Unary(value) => self.infer(&value.expr),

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

                if method.sig.ident != name {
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
