use crate::ecosystem_ecmascript::TypeScriptIdentifiers;

use std::{collections::BTreeSet, error::Error};

use quote::ToTokens;
use syn::{BinOp, Expr, ExprLit, Lit, Member, Pat, Stmt, UnOp, parse::Parser};

use crate::{
    ecosystem_rust::{RustExpressionTypes, RustIdentifier, RustInteger, SynTypeReading},
    language_mappings::{RustName, RustTypeTranspiledIntoTs, TypeScriptIntegerBounds},
    transpilation::{LiteralExpression, SemanticItems, TypeTranspiler},
};

pub(crate) struct TypeScriptExpressionEmitter<'a> {
    owner: Option<String>,
    temporary_index: usize,
    expression_types: RustExpressionTypes<'a>,
    type_transpiler: &'a TypeTranspiler<'a>,
    identifiers: TypeScriptIdentifiers,
    numeric_types: BTreeSet<RustTypeTranspiledIntoTs>,
}

impl<'a> TypeScriptExpressionEmitter<'a> {
    pub(crate) fn new(
        owner: String,
        items: &'a [syn::Item],
        signature: &syn::Signature,
        type_transpiler: &'a TypeTranspiler<'a>,
    ) -> Self {
        let mut identifiers = TypeScriptIdentifiers::default();

        for input in &signature.inputs {
            if let syn::FnArg::Typed(argument) = input
                && let Pat::Ident(identifier) = argument.pat.as_ref()
            {
                let source = identifier.ident.to_string();
                identifiers.declare(&source, str::source_name(&source), "__rust_");
            }
        }

        Self {
            expression_types: RustExpressionTypes::new(items, owner.clone(), signature),
            type_transpiler,
            identifiers,
            owner: Some(owner),
            temporary_index: 0,
            numeric_types: BTreeSet::new(),
        }
    }

    pub(crate) fn parameter_name(&self, source: &str) -> String {
        self.identifiers
            .binding(source)
            .unwrap_or_else(|| str::source_name(source))
            .to_owned()
    }

    pub(crate) fn numeric_types(&self) -> &BTreeSet<RustTypeTranspiledIntoTs> {
        &self.numeric_types
    }

    pub(crate) fn block(
        &mut self,
        block: &syn::Block,
        indent: usize,
    ) -> Result<String, Box<dyn Error>> {
        self.block_with_tail(block, indent, true)
    }

    /* `return_tail` is false for the body of a function that returns nothing. */
    pub(crate) fn block_with_tail(
        &mut self,
        block: &syn::Block,
        indent: usize,
        return_tail: bool,
    ) -> Result<String, Box<dyn Error>> {
        let mut output = String::new();

        let bindings = self.expression_types.bindings();
        let identifiers = self.identifiers.bindings();
        let statement_count = block.stmts.len();

        for (index, statement) in block.stmts.iter().enumerate() {
            let is_tail = return_tail
                && index + 1 == statement_count
                && matches!(statement, Stmt::Expr(_, None));

            output.push_str(&self.statement(statement, indent, is_tail)?);
        }

        self.expression_types.restore_bindings(bindings);
        self.identifiers.restore_bindings(identifiers);

        Ok(output)
    }

    fn statement(
        &mut self,
        statement: &Stmt,
        indent: usize,
        is_tail: bool,
    ) -> Result<String, Box<dyn Error>> {
        let pad = " ".repeat(indent);

        match statement {
            Stmt::Local(local) => {
                if let Some((_, diverge)) =
                    &local.init.as_ref().and_then(|init| init.diverge.as_ref())
                {
                    let _ = diverge;
                }

                let Some(init) = &local.init else {
                    let pattern = self.pattern(&local.pat)?;

                    self.expression_types.bind(&local.pat, None);

                    return Ok(format!("{pad}let {pattern};\n"));
                };

                if let Some((_, diverge)) = &init.diverge {
                    return self.let_else_statement(&local.pat, &init.expr, diverge, indent);
                }

                let inferred = self.expression_types.infer(&init.expr);

                let value = self.expression(&init.expr, indent)?;

                let pattern = self.pattern(&local.pat)?;

                self.expression_types.bind(&local.pat, inferred);

                Ok(format!("{pad}let {pattern} = {value};\n"))
            }

            Stmt::Expr(Expr::If(expression), _) => self.if_statement(expression, indent, is_tail),

            Stmt::Expr(Expr::Loop(expression), _) => self.loop_statement(expression, indent),

            Stmt::Expr(Expr::ForLoop(expression), _) => self.for_statement(expression, indent),

            Stmt::Expr(Expr::Match(expression), _) => {
                self.match_statement(expression, indent, is_tail)
            }

            Stmt::Expr(expression, semicolon) => {
                let value = self.expression(expression, indent)?;

                if semicolon.is_some()
                    || matches!(
                        expression,
                        Expr::Return(_) | Expr::Break(_) | Expr::Continue(_)
                    )
                {
                    Ok(format!("{pad}{value};\n"))
                } else if is_tail {
                    Ok(format!("{pad}return {value};\n"))
                } else {
                    Ok(format!("{pad}{value};\n"))
                }
            }

            Stmt::Item(_) => Err("reachable nested Rust item is not supported yet".into()),

            Stmt::Macro(statement) => {
                let value = self.macro_expression(&statement.mac)?;

                Ok(format!("{pad}{value};\n"))
            }
        }
    }

    pub(crate) fn expression(
        &mut self,
        expression: &Expr,
        indent: usize,
    ) -> Result<String, Box<dyn Error>> {
        match expression {
            Expr::Path(path) => {
                if matches!(
                    self.expression_types.variant_fields(&path.path),
                    Some(syn::Fields::Unit)
                ) {
                    let variant = path
                        .path
                        .segments
                        .last()
                        .ok_or("enum variant has no name")?
                        .ident
                        .to_string();

                    return Ok(format!("{variant:?}"));
                }

                self.path(path)
            }

            Expr::Lit(expression) => {
                if let Lit::Float(value) = &expression.lit
                    && value.suffix() == "f32"
                {
                    self.numeric_types.insert(RustTypeTranspiledIntoTs::F32);

                    return Ok(format!("f32.castFloat({})", value.base10_digits(),));
                }

                if let Lit::Int(value) = &expression.lit
                    && (RustInteger::names_integer_type(value.suffix()))
                {
                    return self.integer_constructor(
                        value.suffix(),
                        &format!("{}n", value.base10_digits()),
                    );
                }

                expression.typescript_literal()
            }

            Expr::Call(call) => {
                if let Expr::Path(path) = call.func.as_ref() {
                    let mut segments = path.path.segments.iter().rev();

                    let function = segments.next().map(|segment| segment.ident.to_string());

                    let owner = segments.next().map(|segment| segment.ident.to_string());

                    if call.args.is_empty() && function.as_deref() == Some("new") {
                        match owner.as_deref() {
                            Some("Vec") => return Ok("[]".to_owned()),

                            Some("BTreeMap" | "HashMap") => {
                                return Ok("new Map()".to_owned());
                            }

                            Some("BTreeSet" | "HashSet") => {
                                return Ok("new Set()".to_owned());
                            }

                            _ => {}
                        }
                    }

                    if call.args.is_empty()
                        && function.as_deref() == Some("args")
                        && owner.as_deref() == Some("env")
                    {
                        return Ok("process.argv.slice(1).values()".to_owned());
                    }

                    if let (Some(function), Some(owner)) = (&function, &owner)
                        && function == "from"
                        && RustInteger::parse(owner).is_some()
                    {
                        if call.args.len() != 1 {
                            return Err("integer conversion requires one argument".into());
                        }

                        let argument = &call.args[0];

                        let source = self
                            .expression_types
                            .infer(argument)
                            .as_ref()
                            .and_then(syn::Type::type_name)
                            .ok_or("cannot resolve integer conversion source type")?;

                        if !RustInteger::parse(&source)
                            .zip(RustInteger::parse(owner))
                            .is_some_and(|(source, owner)| source.converts_losslessly_to(owner))
                        {
                            return Err(format!(
                                "unsupported integer conversion: {source} to {owner}"
                            )
                            .into());
                        }

                        let value = self.expression(argument, indent)?;

                        return self.integer_constructor(owner, &value);
                    }

                    if let Some(syn::Fields::Unnamed(fields)) =
                        self.expression_types.variant_fields(&path.path)
                    {
                        let count = fields.unnamed.len();

                        if count != call.args.len() {
                            return Err("enum variant argument count mismatch".into());
                        }

                        let variant = function.ok_or("enum variant has no name")?;

                        let arguments = call
                            .args
                            .iter()
                            .map(|argument| self.expression(argument, indent))
                            .collect::<Result<Vec<_>, _>>()?;

                        let value = if count == 1 {
                            arguments[0].clone()
                        } else {
                            format!("[{}]", arguments.join(", "))
                        };

                        return Ok(format!("{{ {variant}: {value} }}"));
                    }
                }

                let callee = self.expression(&call.func, indent)?;

                let wraps_value = matches!(callee.as_str(), "Some" | "Ok" | "Err");

                let arguments = call
                    .args
                    .iter()
                    .map(|argument| {
                        if wraps_value {
                            self.expression(argument, indent)
                        } else {
                            self.argument(argument, indent)
                        }
                    })
                    .collect::<Result<Vec<_>, _>>()?;

                match callee.as_str() {
                    "Some" => {
                        if arguments.len() != 1 {
                            return Err("Some requires one argument".into());
                        }

                        if let Some(payload) = self.expression_types.infer(&call.args[0]) {
                            self.type_transpiler.validate_option_payload(&payload)?;
                        }

                        Ok(arguments[0].clone())
                    }

                    "Ok" => {
                        if arguments.len() != 1 {
                            return Err("Ok requires one argument".into());
                        }

                        Ok(format!("{{ Ok: {} }}", arguments[0],))
                    }

                    "Err" => {
                        if arguments.len() != 1 {
                            return Err("Err requires one argument".into());
                        }

                        Ok(format!("{{ Err: {} }}", arguments[0],))
                    }

                    _ => Ok(format!("{callee}({})", arguments.join(", "),)),
                }
            }

            Expr::MethodCall(call) => {
                let receiver_type = self.expression_types.infer(&call.receiver);

                let receiver_kind = receiver_type.as_ref().and_then(syn::Type::type_name);

                self.validate_collection_option(
                    receiver_type.as_ref(),
                    receiver_kind.as_deref(),
                    &call.method.to_string(),
                )?;

                let receiver = self.expression(&call.receiver, indent)?;

                let arguments = call
                    .args
                    .iter()
                    .map(|argument| self.argument(argument, indent))
                    .collect::<Result<Vec<_>, _>>()?;

                let method = call.method.to_string();

                match method.as_str() {
                    "as_str" if matches!(receiver_kind.as_deref(), Some("String" | "str")) => {
                        if !arguments.is_empty() {
                            return Err("as_str takes no arguments".into());
                        }

                        Ok(receiver)
                    }

                    "checked_add" | "checked_sub" | "checked_mul" | "checked_div"
                    | "checked_rem"
                        if receiver_kind
                            .as_deref()
                            .is_some_and(RustInteger::names_integer_type) =>
                    {
                        if arguments.len() != 1 {
                            return Err("checked arithmetic requires one argument".into());
                        }

                        let name = receiver_kind
                            .as_deref()
                            .ok_or("integer receiver has no type")?;

                        let numeric_type = RustTypeTranspiledIntoTs::from_rust_ident(name)
                            .ok_or("integer type has no canonical mapping")?;

                        self.numeric_types.insert(numeric_type);

                        let operation = match method.as_str() {
                            "checked_add" => "checkedAdd",
                            "checked_sub" => "checkedSub",
                            "checked_mul" => "checkedMul",
                            "checked_div" => "checkedDiv",
                            "checked_rem" => "checkedRem",
                            _ => unreachable!(),
                        };

                        let argument = self.integer_operand(&call.args[0], name, indent)?;

                        Ok(format!("{name}.{operation}({receiver}, {argument})"))
                    }

                    "unsigned_abs"
                        if receiver_kind.as_deref().is_some_and(|name| {
                            RustInteger::parse(name).is_some_and(RustInteger::is_signed)
                                || name == "isize"
                        }) =>
                    {
                        if !arguments.is_empty() {
                            return Err("unsigned_abs takes no arguments".into());
                        }

                        let name = receiver_kind
                            .as_deref()
                            .ok_or("integer receiver has no type")?;

                        let unsigned = format!("u{}", &name[1..]);

                        let numeric_type = RustTypeTranspiledIntoTs::from_rust_ident(&unsigned)
                            .ok_or("unsigned integer type has no canonical mapping")?;

                        self.numeric_types.insert(numeric_type);

                        Ok(format!("{unsigned}.fromUnsignedAbs({receiver})"))
                    }

                    "get" | "insert" | "remove"
                        if matches!(receiver_kind.as_deref(), Some("BTreeMap" | "HashMap")) =>
                    {
                        let expected = if method == "insert" { 2 } else { 1 };

                        if arguments.len() != expected {
                            return Err("invalid Rust map argument count".into());
                        }

                        let helper = match method.as_str() {
                            "get" => "rustMapGet",
                            "insert" => "rustMapInsert",
                            "remove" => "rustMapRemove",
                            _ => unreachable!(),
                        };

                        Ok(format!("{helper}({receiver}, {})", arguments.join(", "),))
                    }

                    "contains_key"
                        if matches!(receiver_kind.as_deref(), Some("BTreeMap" | "HashMap")) =>
                    {
                        if arguments.len() != 1 {
                            return Err("map contains_key requires one key".into());
                        }

                        Ok(format!("{receiver}.has({})", arguments[0]))
                    }

                    "contains" | "remove"
                        if matches!(receiver_kind.as_deref(), Some("BTreeSet" | "HashSet")) =>
                    {
                        if arguments.len() != 1 {
                            return Err("set operation requires one value".into());
                        }

                        let operation = if method == "contains" {
                            "has"
                        } else {
                            "delete"
                        };

                        Ok(format!("{receiver}.{operation}({})", arguments[0]))
                    }

                    "clear"
                        if matches!(
                            receiver_kind.as_deref(),
                            Some("BTreeMap" | "HashMap" | "BTreeSet" | "HashSet")
                        ) =>
                    {
                        if !arguments.is_empty() {
                            return Err("collection clear takes no arguments".into());
                        }

                        Ok(format!("({receiver}.clear(), null)"))
                    }

                    "contains" | "starts_with" | "ends_with"
                        if matches!(receiver_kind.as_deref(), Some("String" | "str")) =>
                    {
                        if arguments.len() != 1 {
                            return Err("string predicate requires one pattern".into());
                        }

                        let pattern_type = self.expression_types.infer(&call.args[0]);
                        let pattern_kind = pattern_type.as_ref().and_then(syn::Type::type_name);

                        if !matches!(pattern_kind.as_deref(), Some("String" | "str" | "char")) {
                            return Err("unsupported Rust string pattern".into());
                        }

                        let operation = match method.as_str() {
                            "contains" => "includes",
                            "starts_with" => "startsWith",
                            "ends_with" => "endsWith",
                            _ => unreachable!(),
                        };

                        Ok(format!("{receiver}.{operation}({})", arguments[0]))
                    }

                    "copied" if receiver_kind.as_deref() == Some("Option") => {
                        let element = receiver_type
                            .as_ref()
                            .and_then(|ty| syn::Type::type_argument(ty, 0))
                            .as_ref()
                            .and_then(syn::Type::type_name)
                            .ok_or("cannot resolve copied Option element")?;

                        if RustInteger::parse(&element).is_none()
                            && !matches!(element.as_str(), "bool" | "char" | "f64")
                        {
                            return Err(
                                "Option::copied requires a supported scalar Copy type".into()
                            );
                        }

                        Ok(receiver)
                    }

                    "unwrap_or_default" if receiver_kind.as_deref() == Some("Option") => {
                        let element = receiver_type
                            .as_ref()
                            .and_then(|ty| syn::Type::type_argument(ty, 0))
                            .as_ref()
                            .and_then(syn::Type::type_name)
                            .ok_or("cannot resolve Option default type")?;

                        let default = if RustInteger::parse(&element).is_some() {
                            self.integer_constructor(&element, "0n")?
                        } else {
                            match element.as_str() {
                                "String" => "\"\"".to_owned(),
                                "bool" => "false".to_owned(),
                                "Vec" => "[]".to_owned(),
                                _ => {
                                    return Err(format!(
                                        "unsupported Default implementation for {element}"
                                    )
                                    .into());
                                }
                            }
                        };

                        Ok(format!("({receiver} ?? {default})"))
                    }

                    "clone" if matches!(receiver_kind.as_deref(), Some("String" | "str")) => {
                        Ok(receiver)
                    }

                    "split_once" if matches!(receiver_kind.as_deref(), Some("String" | "str")) => {
                        if arguments.len() != 1 {
                            return Err("split_once requires one separator".into());
                        }

                        Ok(format!("rustSplitOnce({receiver}, {})", arguments[0]))
                    }

                    "parse" if matches!(receiver_kind.as_deref(), Some("String" | "str")) => {
                        let ty = call
                            .turbofish
                            .as_ref()
                            .and_then(|generics| generics.args.first())
                            .ok_or("parse requires a resolved destination type")?;

                        let syn::GenericArgument::Type(ty) = ty else {
                            return Err("unsupported parse destination".into());
                        };

                        let name =
                            syn::Type::type_name(ty).ok_or("parse destination has no type")?;

                        if RustInteger::parse(&name).is_none() {
                            return Err(format!("unsupported parse type: {name}").into());
                        }

                        let bounds = TypeScriptIntegerBounds::of(
                            RustInteger::parse(&name)
                                .ok_or_else(|| format!("unsupported integer bounds: {name}"))?,
                        );
                        let (minimum, maximum) = (bounds.minimum(), bounds.maximum());
                        let constructor = self.integer_constructor(&name, "value")?;

                        Ok(format!(
                            "rustParseInteger({receiver}, {minimum}, {maximum}, (value) => {constructor})"
                        ))
                    }

                    "skip" if receiver_kind.as_deref() == Some("RustIterator") => {
                        if arguments.len() != 1 {
                            return Err("iterator skip requires one count".into());
                        }

                        Ok(format!("rustSkip({receiver}, {})", arguments[0]))
                    }

                    "and_then" if receiver_kind.as_deref() == Some("Result") => {
                        if arguments.len() != 1 {
                            return Err("Result::and_then requires one mapper".into());
                        }

                        Ok(format!("rustAndThen({receiver}, {})", arguments[0]))
                    }

                    "get" | "truncate" | "push" if receiver_kind.as_deref() == Some("Vec") => {
                        if arguments.len() != 1 {
                            return Err("vector operation requires one argument".into());
                        }

                        let argument = &arguments[0];

                        Ok(match method.as_str() {
                            "get" => format!("rustVecGet({receiver}, {argument})"),
                            "truncate" => format!("rustVecTruncate({receiver}, {argument})"),
                            "push" => format!("({receiver}.push({argument}), null)"),
                            _ => unreachable!(),
                        })
                    }

                    "first" | "last" | "pop" | "clear" | "reverse"
                        if receiver_kind.as_deref() == Some("Vec") =>
                    {
                        if !arguments.is_empty() {
                            return Err("vector operation takes no arguments".into());
                        }

                        Ok(match method.as_str() {
                            "first" => format!("rustVecGet({receiver}, 0)"),
                            "last" => format!("({receiver}.at(-1) ?? null)"),
                            "pop" => format!("({receiver}.pop() ?? null)"),
                            "clear" => format!("rustVecTruncate({receiver}, 0)"),
                            "reverse" => format!("({receiver}.reverse(), null)"),
                            _ => unreachable!(),
                        })
                    }

                    "take" | "any" | "all" if receiver_kind.as_deref() == Some("RustIterator") => {
                        if arguments.len() != 1 {
                            return Err("iterator operation requires one argument".into());
                        }

                        let helper = match method.as_str() {
                            "take" => "rustTake",
                            "any" => "rustAny",
                            "all" => "rustAll",
                            _ => unreachable!(),
                        };

                        Ok(format!("{helper}({receiver}, {})", arguments[0]))
                    }

                    "count" | "next" if receiver_kind.as_deref() == Some("RustIterator") => {
                        if !arguments.is_empty() {
                            return Err("iterator operation takes no arguments".into());
                        }

                        let helper = if method == "count" {
                            "rustCount"
                        } else {
                            "rustNext"
                        };

                        Ok(format!("{helper}({receiver})"))
                    }

                    "iter" | "iter_mut" if receiver_kind.as_deref() == Some("Vec") => {
                        if !arguments.is_empty() {
                            return Err("Vec iteration takes no arguments".into());
                        }

                        if method == "iter_mut" {
                            let element = receiver_type
                                .as_ref()
                                .and_then(|ty| syn::Type::type_argument(ty, 0))
                                .ok_or("cannot resolve mutable iterator element")?;

                            if !self.expression_types.is_named_structure(&element) {
                                return Err(
                                    "mutable iteration requires object-backed Rust elements".into(),
                                );
                            }
                        }

                        Ok(format!("rustIter({receiver})"))
                    }

                    "find" | "filter" if receiver_kind.as_deref() == Some("RustIterator") => {
                        if arguments.len() != 1 {
                            return Err("iterator predicate requires one argument".into());
                        }

                        let helper = if method == "find" {
                            "rustFind"
                        } else {
                            "rustFilter"
                        };

                        Ok(format!("{helper}({receiver}, {})", arguments[0]))
                    }

                    "collect" if receiver_kind.as_deref() == Some("RustIterator") => {
                        if !arguments.is_empty() {
                            return Err("iterator collect takes no arguments".into());
                        }

                        if let Some(generics) = &call.turbofish {
                            let supported = generics.args.len() == 1
                                && matches!(
                                    generics.args.first(),
                                    Some(syn::GenericArgument::Type(ty))
                                        if syn::Type::type_name(ty)
                                            .as_deref() == Some("Vec")
                                );

                            if !supported {
                                return Err("only Vec collection is currently supported".into());
                            }
                        }

                        Ok(format!("rustCollect({receiver})"))
                    }

                    "ok_or_else" if receiver_kind.as_deref() == Some("Option") => {
                        if arguments.len() != 1 {
                            return Err("Option::ok_or_else requires one argument".into());
                        }

                        Ok(format!("rustOkOrElse({receiver}, {})", arguments[0]))
                    }

                    "unwrap_or_else" if receiver_kind.as_deref() == Some("Option") => {
                        if arguments.len() != 1 {
                            return Err("Option::unwrap_or_else requires one argument".into());
                        }

                        Ok(format!(
                            "rustOptionUnwrapOrElse({receiver}, {})",
                            arguments[0]
                        ))
                    }

                    "and_then" if receiver_kind.as_deref() == Some("Option") => {
                        if arguments.len() != 1 {
                            return Err("Option::and_then requires one argument".into());
                        }

                        Ok(format!("rustOptionAndThen({receiver}, {})", arguments[0]))
                    }

                    "or_else" if receiver_kind.as_deref() == Some("Option") => {
                        if arguments.len() != 1 {
                            return Err("Option::or_else requires one argument".into());
                        }

                        Ok(format!("rustOptionOrElse({receiver}, {})", arguments[0]))
                    }

                    "filter" if receiver_kind.as_deref() == Some("Option") => {
                        if arguments.len() != 1 {
                            return Err("Option::filter requires one argument".into());
                        }

                        Ok(format!("rustOptionFilter({receiver}, {})", arguments[0]))
                    }

                    "or" if receiver_kind.as_deref() == Some("Option") => {
                        if arguments.len() != 1 {
                            return Err("Option::or requires one argument".into());
                        }

                        Ok(format!("rustOptionOr({receiver}, {})", arguments[0]))
                    }

                    "unwrap_or_else" if receiver_kind.as_deref() == Some("Result") => {
                        if arguments.len() != 1 {
                            return Err("Result::unwrap_or_else requires one argument".into());
                        }

                        Ok(format!(
                            "rustResultUnwrapOrElse({receiver}, {})",
                            arguments[0]
                        ))
                    }

                    "or_else" if receiver_kind.as_deref() == Some("Result") => {
                        if arguments.len() != 1 {
                            return Err("Result::or_else requires one argument".into());
                        }

                        Ok(format!("rustResultOrElse({receiver}, {})", arguments[0]))
                    }

                    "is_ok" | "is_err" if receiver_kind.as_deref() == Some("Result") => {
                        if !arguments.is_empty() {
                            return Err("Result predicate takes no arguments".into());
                        }

                        let variant = if method == "is_ok" { "Ok" } else { "Err" };

                        Ok(format!("({variant:?} in {receiver})"))
                    }

                    "ok_or" if receiver_kind.as_deref() == Some("Option") => {
                        if arguments.len() != 1 {
                            return Err("Option::ok_or requires one error".into());
                        }

                        Ok(format!("rustOkOr({receiver}, {})", arguments[0]))
                    }

                    "map" if receiver_kind.as_deref() == Some("Option") => {
                        if arguments.len() != 1 {
                            return Err("Option::map requires one mapper".into());
                        }

                        Ok(format!("rustOptionMap({receiver}, {})", arguments[0]))
                    }

                    "unwrap" if receiver_kind.as_deref() == Some("Option") => {
                        Ok(format!("rustOptionUnwrap({receiver})"))
                    }

                    "unwrap_or" if receiver_kind.as_deref() == Some("Option") => {
                        if arguments.len() != 1 {
                            return Err("Option::unwrap_or requires one value".into());
                        }

                        Ok(format!("rustOptionUnwrapOr({receiver}, {})", arguments[0],))
                    }

                    "map_err" | "map" => {
                        if arguments.len() != 1 {
                            return Err(format!("Rust {method} requires exactly one mapper").into());
                        }

                        let helper = if method == "map_err" {
                            "rustMapErr"
                        } else {
                            "rustMap"
                        };

                        Ok(format!("{helper}({receiver}, {})", arguments[0],))
                    }

                    "unwrap" => Ok(format!("rustUnwrap({receiver})")),

                    "unwrap_or" => {
                        if arguments.len() != 1 {
                            return Err("Rust unwrap_or requires one fallback".into());
                        }

                        Ok(format!("rustUnwrapOr({receiver}, {})", arguments[0],))
                    }

                    "as_bytes" => Ok(format!("new TextEncoder().encode({receiver})")),

                    "to_vec" => Ok(format!("rustToVec({receiver})")),

                    "ip" => Ok(format!("rustSocketAddrIp({receiver})")),

                    "is_loopback" => Ok(format!("rustIpIsLoopback({receiver})")),

                    "len" => Ok(format!("rustLen({receiver})")),

                    "is_empty"
                        if matches!(
                            receiver_kind.as_deref(),
                            Some("BTreeMap" | "HashMap" | "BTreeSet" | "HashSet")
                        ) =>
                    {
                        Ok(format!("({receiver}.size === 0)"))
                    }

                    "is_empty" => Ok(format!("({receiver}.length === 0)")),

                    "is_some" => Ok(format!("({receiver} !== null)")),

                    "is_none" => Ok(format!("({receiver} === null)")),

                    "to_string" | "to_owned" => Ok(format!("String({receiver})")),

                    _ => Ok(format!(
                        "{receiver}.{}({})",
                        str::method_name(&method,),
                        arguments.join(", "),
                    )),
                }
            }

            Expr::Await(awaited) => Ok(format!(
                "await {}",
                self.expression(&awaited.base, indent,)?,
            )),

            Expr::Try(tried) => Ok(format!(
                "__rust_result.take({})",
                self.expression(&tried.expr, indent,)?,
            )),

            Expr::Field(field) => {
                let base = self.expression(&field.base, indent)?;

                match &field.member {
                    Member::Named(name) => {
                        /*
                         * Rust field names are part of the projected
                         * data shape. Do not silently camelCase them.
                         */
                        let name = self.member_name(&field.base, &name.to_string());

                        Ok(format!("{base}.{name}"))
                    }

                    Member::Unnamed(index) => Ok(format!("{base}[{}]", index.index,)),
                }
            }

            Expr::Binary(binary) => {
                if let Some(value) = self.integer_binary(binary, indent)? {
                    return Ok(value);
                }

                if let Some(value) = self.float_binary(binary, indent)? {
                    return Ok(value);
                }

                let operator = match binary.op {
                    BinOp::Add(_) => "+",
                    BinOp::Sub(_) => "-",
                    BinOp::Mul(_) => "*",
                    BinOp::Div(_) => "/",
                    BinOp::Rem(_) => "%",
                    BinOp::And(_) => "&&",
                    BinOp::Or(_) => "||",
                    BinOp::BitXor(_) => "^",
                    BinOp::BitAnd(_) => "&",
                    BinOp::BitOr(_) => "|",
                    BinOp::Shl(_) => "<<",
                    BinOp::Shr(_) => ">>",
                    BinOp::Eq(_) => "===",
                    BinOp::Ne(_) => "!==",
                    BinOp::Lt(_) => "<",
                    BinOp::Le(_) => "<=",
                    BinOp::Gt(_) => ">",
                    BinOp::Ge(_) => ">=",
                    BinOp::AddAssign(_) => "+=",
                    BinOp::SubAssign(_) => "-=",
                    BinOp::MulAssign(_) => "*=",
                    BinOp::DivAssign(_) => "/=",
                    BinOp::RemAssign(_) => "%=",
                    BinOp::BitXorAssign(_) => "^=",
                    BinOp::BitAndAssign(_) => "&=",
                    BinOp::BitOrAssign(_) => "|=",
                    BinOp::ShlAssign(_) => "<<=",
                    BinOp::ShrAssign(_) => ">>=",
                    _ => {
                        return Err(format!(
                            "unsupported reachable Rust binary operator: {}",
                            binary.op.to_token_stream(),
                        )
                        .into());
                    }
                };

                Ok(format!(
                    "({} {operator} {})",
                    self.expression(&binary.left, indent,)?,
                    self.expression(&binary.right, indent,)?,
                ))
            }

            Expr::Unary(unary) => {
                let name = self
                    .expression_types
                    .infer(&unary.expr)
                    .as_ref()
                    .and_then(syn::Type::type_name);

                if let Some(name) = name.as_deref() {
                    let integer = RustInteger::names_integer_type(name);

                    if integer && matches!(unary.op, UnOp::Neg(_) | UnOp::Not(_)) {
                        let numeric_type = RustTypeTranspiledIntoTs::from_rust_ident(name)
                            .ok_or("integer type has no canonical mapping")?;

                        self.numeric_types.insert(numeric_type);

                        // A signed minimum literal must be constructed
                        // directly, without constructing its positive magnitude.
                        if matches!(unary.op, UnOp::Neg(_))
                            && let Expr::Lit(literal) = unary.expr.as_ref()
                            && let Lit::Int(value) = &literal.lit
                        {
                            return self.integer_constructor(
                                name,
                                &format!("-{}n", value.base10_digits()),
                            );
                        }

                        let value = self.expression(&unary.expr, indent)?;

                        let operation = if matches!(unary.op, UnOp::Neg(_)) {
                            "negate"
                        } else {
                            "bitwiseNot"
                        };

                        return Ok(format!("{name}.{operation}({value})"));
                    }

                    if name == "f32" && matches!(unary.op, UnOp::Neg(_)) {
                        self.numeric_types.insert(RustTypeTranspiledIntoTs::F32);

                        let value = self.expression(&unary.expr, indent)?;

                        return Ok(format!("f32.negate({value})"));
                    }
                }

                let operator = match unary.op {
                    UnOp::Deref(_) => "",
                    UnOp::Not(_) => "!",
                    UnOp::Neg(_) => "-",
                    _ => {
                        return Err("unsupported reachable unary operator".into());
                    }
                };

                Ok(format!(
                    "{operator}{}",
                    self.expression(&unary.expr, indent,)?,
                ))
            }

            Expr::Paren(value) => Ok(format!("({})", self.expression(&value.expr, indent,)?,)),

            Expr::Group(value) => self.expression(&value.expr, indent),

            Expr::Reference(value) => self.expression(&value.expr, indent),

            Expr::Assign(value) => Ok(format!(
                "{} = {}",
                self.expression(&value.left, indent,)?,
                self.expression(&value.right, indent,)?,
            )),

            Expr::Return(value) => {
                if let Some(value) = &value.expr {
                    Ok(format!("return {}", self.expression(value, indent,)?,))
                } else {
                    Ok("return".to_owned())
                }
            }

            Expr::Break(value) => {
                if let Some(value) = &value.expr {
                    Ok(format!("break {}", self.expression(value, indent,)?,))
                } else {
                    Ok("break".to_owned())
                }
            }

            Expr::Continue(_) => Ok("continue".to_owned()),

            Expr::Tuple(tuple) => {
                if tuple.elems.is_empty() {
                    return Ok("null".to_owned());
                }

                let values = tuple
                    .elems
                    .iter()
                    .map(|value| self.expression(value, indent))
                    .collect::<Result<Vec<_>, _>>()?;

                Ok(format!("[{}]", values.join(", "),))
            }

            Expr::Array(array) => {
                let values = array
                    .elems
                    .iter()
                    .map(|value| self.expression(value, indent))
                    .collect::<Result<Vec<_>, _>>()?;

                Ok(format!("[{}]", values.join(", "),))
            }

            Expr::Index(index) => {
                let receiver = self.expression_types.infer(&index.expr);

                if receiver.as_ref().and_then(syn::Type::type_name).as_deref() == Some("Vec") {
                    return Ok(format!(
                        "rustIndex({}, {})",
                        self.expression(&index.expr, indent)?,
                        self.expression(&index.index, indent)?,
                    ));
                }

                Ok(format!(
                    "{}[{}]",
                    self.expression(&index.expr, indent)?,
                    self.expression(&index.index, indent)?,
                ))
            }

            Expr::Struct(structure) => {
                if structure.rest.is_some() {
                    return Err(
                        "reachable Rust struct update syntax requires dedicated transpilation"
                            .into(),
                    );
                }

                let segments = structure
                    .path
                    .segments
                    .iter()
                    .map(|segment| segment.ident.to_string())
                    .collect::<Vec<_>>();

                let last = segments
                    .last()
                    .ok_or("Rust struct expression has no type")?
                    .clone();

                let fields = structure
                    .fields
                    .iter()
                    .map(|field| {
                        let name = match &field.member {
                            Member::Named(name) => str::source_name(&name.to_string()).to_owned(),

                            Member::Unnamed(index) => index.index.to_string(),
                        };

                        let value = self.expression(&field.expr, indent)?;

                        Ok(format!("{name}: {value}"))
                    })
                    .collect::<Result<Vec<_>, Box<dyn Error>>>()?;

                /*
                 * TransportError::MessageTooLarge {
                 *     actual,
                 *     maximum,
                 * }
                 *
                 * =>
                 *
                 * {
                 *   MessageTooLarge: {
                 *     actual,
                 *     maximum,
                 *   },
                 * }
                 */
                if segments.len() >= 2
                    && segments
                        .first()
                        .map(|segment| segment != "Self")
                        .unwrap_or(false)
                {
                    return Ok(format!("{{ {last}: {{ {} }} }}", fields.join(", "),));
                }

                let typescript_type = if last == "Self" {
                    self.owner
                        .clone()
                        .ok_or("Self struct expression used outside impl")?
                } else {
                    last
                };

                Ok(format!(
                    "new {typescript_type}({{ {} }})",
                    fields.join(", "),
                ))
            }

            Expr::If(expression) => {
                if expression.else_branch.is_none() {
                    return Err("value-producing if requires an else branch".into());
                }

                let body = self.if_statement(expression, indent + 2, true)?;

                Ok(format!("(() => {{\n{}{}}})()", body, " ".repeat(indent)))
            }

            Expr::Match(expression) => {
                let body = self.match_statement(expression, indent + 2, true)?;

                Ok(format!("(() => {{\n{}{}}})()", body, " ".repeat(indent)))
            }

            Expr::Closure(closure) => {
                let bindings = self.expression_types.bindings();
                let identifiers = self.identifiers.bindings();

                let parameters = closure
                    .inputs
                    .iter()
                    .enumerate()
                    .map(|(index, pattern)| {
                        if matches!(pattern, Pat::Wild(_))
                            || matches!(
                                pattern,
                                Pat::Tuple(tuple) if tuple.elems.is_empty()
                            )
                        {
                            let source = format!("__rust_unused_{index}");
                            Ok(self.identifiers.declare(
                                &source,
                                str::source_name(&source),
                                "__rust_",
                            ))
                        } else {
                            self.expression_types.bind(pattern, None);

                            self.pattern(pattern)
                        }
                    })
                    .collect::<Result<Vec<_>, _>>()?;

                let body = self.expression(&closure.body, indent)?;

                self.expression_types.restore_bindings(bindings);
                self.identifiers.restore_bindings(identifiers);

                if body.contains("__rust_result.take(") {
                    return Err(
                        "question-mark propagation inside closures is not supported yet".into(),
                    );
                }

                Ok(format!("({}) => ({body})", parameters.join(", "),))
            }

            Expr::Cast(cast) => {
                let source = self
                    .expression_types
                    .infer(&cast.expr)
                    .as_ref()
                    .and_then(syn::Type::type_name)
                    .ok_or("cannot resolve Rust cast source type")?;

                let destination = syn::Type::type_name(&cast.ty)
                    .ok_or("cannot resolve Rust cast destination type")?;

                if matches!(destination.as_str(), "f32" | "f64") {
                    let integer = RustInteger::names_integer_type(&source);
                    let float = matches!(source.as_str(), "f32" | "f64");

                    if !integer && !float {
                        return Err(format!("unsupported Rust cast source: {source}").into());
                    }

                    let value = self.expression(&cast.expr, indent)?;

                    if destination == "f64" {
                        return Ok(if integer {
                            crate::language_mappings::F64Ts::cast_integer(&value)
                        } else {
                            crate::language_mappings::F64Ts::cast_float(&value)
                        });
                    }

                    self.numeric_types.insert(RustTypeTranspiledIntoTs::F32);

                    let operation = if integer { "castInteger" } else { "castFloat" };

                    return Ok(format!("f32.{operation}({value})"));
                }

                if !RustInteger::names_integer_type(&destination) {
                    return Err(format!("unsupported Rust cast destination: {destination}").into());
                }

                let operation = if RustInteger::names_integer_type(&source) {
                    "castInteger"
                } else {
                    match source.as_str() {
                        "f32" | "f64" => "castFloat",
                        "bool" => "castBoolean",
                        _ => {
                            return Err(format!("unsupported Rust cast source: {source}").into());
                        }
                    }
                };

                let numeric_type = RustTypeTranspiledIntoTs::from_rust_ident(&destination)
                    .ok_or("integer type has no canonical mapping")?;

                self.numeric_types.insert(numeric_type);

                let value = self.expression(&cast.expr, indent)?;

                Ok(format!("{destination}.{operation}({value})"))
            }

            Expr::Block(block) => {
                let body = self.block(&block.block, indent + 2)?;

                Ok(format!("(() => {{\n{}{}}})()", body, " ".repeat(indent),))
            }

            Expr::Macro(value) => self.macro_expression(&value.mac),

            other => Err(format!(
                "unsupported reachable Rust expression: {}",
                other.to_token_stream(),
            )
            .into()),
        }
    }
    fn if_statement(
        &mut self,
        expression: &syn::ExprIf,
        indent: usize,
        return_tail: bool,
    ) -> Result<String, Box<dyn Error>> {
        let pad = " ".repeat(indent);

        let bindings = self.expression_types.bindings();
        let identifiers = self.identifiers.bindings();

        let (prefix, condition, declarations) = if let Expr::Let(pattern) = expression.cond.as_ref()
        {
            let value = self.expression(&pattern.expr, indent)?;
            let inferred = self.expression_types.infer(&pattern.expr);
            let temporary = self.temporary("if_let");

            let (condition, declarations, _) =
                self.match_pattern(&pattern.pat, &temporary, indent)?;

            self.expression_types.bind(&pattern.pat, inferred);

            (
                format!("{pad}const {temporary} = {value};\n"),
                condition,
                declarations,
            )
        } else {
            (
                String::new(),
                self.expression(&expression.cond, indent)?,
                Vec::new(),
            )
        };

        let then_body = self.block_with_tail(&expression.then_branch, indent + 2, return_tail)?;

        self.expression_types.restore_bindings(bindings);
        self.identifiers.restore_bindings(identifiers);

        let mut output = format!("{prefix}{pad}if ({condition}) {{\n");

        for declaration in declarations {
            output.push_str(&format!("{}{declaration}\n", " ".repeat(indent + 2)));
        }

        output.push_str(&then_body);

        output.push_str(&format!("{pad}}}"));

        if let Some((_, alternate)) = &expression.else_branch {
            match alternate.as_ref() {
                Expr::If(alternate_if) => {
                    if matches!(alternate_if.cond.as_ref(), Expr::Let(_)) {
                        let nested = self.if_statement(alternate_if, indent + 2, return_tail)?;

                        output.push_str(" else {\n");
                        output.push_str(&nested);
                        output.push_str(&format!("{pad}}}"));
                    } else {
                        let nested = self.if_statement(alternate_if, indent, return_tail)?;

                        let nested = nested.strip_prefix(&pad).unwrap_or(&nested);

                        output.push_str(" else ");
                        output.push_str(nested);
                    }
                }

                Expr::Block(block) => {
                    let body = self.block_with_tail(&block.block, indent + 2, return_tail)?;

                    output.push_str(" else {\n");

                    output.push_str(&body);

                    output.push_str(&format!("{pad}}}"));
                }

                alternate => {
                    let value = self.expression(alternate, indent + 2)?;

                    output.push_str(" else {\n");

                    if return_tail {
                        output.push_str(&format!("{}return {value};\n", " ".repeat(indent + 2,),));
                    } else {
                        output.push_str(&format!("{}{value};\n", " ".repeat(indent + 2,),));
                    }

                    output.push_str(&format!("{pad}}}"));
                }
            }
        }

        output.push('\n');

        Ok(output)
    }
    fn let_else_statement(
        &mut self,
        pattern: &Pat,
        value: &Expr,
        diverge: &Expr,
        indent: usize,
    ) -> Result<String, Box<dyn Error>> {
        let pad = " ".repeat(indent);
        let inferred = self.expression_types.infer(value);
        let value_expression = self.expression(value, indent)?;
        let temporary = self.temporary("let_else");

        let diverge_expression = match diverge {
            Expr::Block(block) => self.block_with_tail(&block.block, indent + 2, false)?,

            expression => format!(
                "{}{};\n",
                " ".repeat(indent + 2),
                self.expression(expression, indent + 2)?,
            ),
        };

        let (condition, bindings, wildcard) = self.match_pattern(pattern, &temporary, indent)?;

        if wildcard {
            return Err("let-else requires a refutable pattern".into());
        }

        let mut output = format!(
            "{pad}const {temporary} = {value_expression};\n\
             {pad}if (!({condition})) {{\n\
             {diverge_expression}\
             {pad}}}\n"
        );

        for binding in bindings {
            output.push_str(&format!("{pad}{binding}\n"));
        }

        self.expression_types.bind(pattern, inferred);

        Ok(output)
    }

    fn for_statement(
        &mut self,
        expression: &syn::ExprForLoop,
        indent: usize,
    ) -> Result<String, Box<dyn Error>> {
        if expression.label.is_some() {
            return Err("labelled for loops are not supported yet".into());
        }

        let pad = " ".repeat(indent);
        let inferred = self.expression_types.iterator_element(&expression.expr);
        let receiver = self.expression_types.infer(&expression.expr);
        let value = self.expression(&expression.expr, indent)?;

        let iterable = match receiver.as_ref().and_then(syn::Type::type_name).as_deref() {
            Some("BTreeMap") => format!("rustBTreeEntries({value})"),

            Some("HashMap" | "Vec" | "RustIterator") => value,

            _ => return Err("unsupported Rust for-loop iterator type".into()),
        };

        let bindings = self.expression_types.bindings();
        let identifiers = self.identifiers.bindings();

        let pattern = self.pattern(&expression.pat)?;

        self.expression_types.bind(&expression.pat, inferred);

        let body = self.block_with_tail(&expression.body, indent + 2, false)?;

        self.expression_types.restore_bindings(bindings);
        self.identifiers.restore_bindings(identifiers);

        Ok(format!(
            "{pad}for (const {pattern} of {iterable}) {{\n{body}{pad}}}\n"
        ))
    }

    fn loop_statement(
        &mut self,
        expression: &syn::ExprLoop,
        indent: usize,
    ) -> Result<String, Box<dyn Error>> {
        let pad = " ".repeat(indent);

        let body = self.block_with_tail(&expression.body, indent + 2, false)?;

        Ok(format!("{pad}while (true) {{\n{body}{pad}}}\n"))
    }

    fn match_statement(
        &mut self,
        expression: &syn::ExprMatch,
        indent: usize,
        return_tail: bool,
    ) -> Result<String, Box<dyn Error>> {
        let pad = " ".repeat(indent);

        let value = self.expression(&expression.expr, indent)?;

        let temporary = self.temporary("match");

        let mut output = format!("{pad}const {temporary} = {value};\n");

        let guarded = expression
            .arms
            .iter()
            .any(|arm| matches!(&arm.pat, Pat::Guard(_)));
        let selected = if guarded {
            let selected = self.temporary("match_selected");
            output.push_str(&format!("{pad}let {selected} = false;\n"));
            Some(selected)
        } else {
            None
        };

        let mut first = true;

        let inferred = self.expression_types.infer(&expression.expr);
        let mut has_wildcard = false;

        for arm in &expression.arms {
            let saved = self.expression_types.bindings();
            let saved_identifiers = self.identifiers.bindings();

            let (pattern, guard) = match &arm.pat {
                Pat::Guard(guarded) => (guarded.pat.as_ref(), Some(guarded.guard.as_ref())),
                pattern => (pattern, None),
            };

            self.expression_types.bind(pattern, inferred.clone());

            let (condition, bindings, wildcard) =
                self.match_pattern(pattern, &temporary, indent)?;

            if let Some(selected) = &selected {
                output.push_str(&format!("{pad}if (!{selected} && ({condition})) {{\n"));
            } else if wildcard {
                has_wildcard = true;

                if first {
                    output.push_str(&format!("{pad}{{\n"));
                } else {
                    output.push_str(&format!("{pad}else {{\n"));
                }
            } else if first {
                output.push_str(&format!("{pad}if ({condition}) {{\n"));
            } else {
                output.push_str(&format!("{pad}else if ({condition}) {{\n"));
            }

            for binding in bindings {
                output.push_str(&format!("{}{binding}\n", " ".repeat(indent + 2,),));
            }

            let mut body_indent = indent + 2;

            if let Some(guard) = guard {
                let guard = self.expression(guard, body_indent)?;
                let body_pad = " ".repeat(body_indent);

                output.push_str(&format!("{body_pad}if ({guard}) {{\n"));
                body_indent += 2;
            }

            if let Some(selected) = &selected {
                let body_pad = " ".repeat(body_indent);
                output.push_str(&format!("{body_pad}{selected} = true;\n"));
            }

            match arm.body.as_ref() {
                Expr::Block(block) => {
                    output.push_str(&self.block_with_tail(
                        &block.block,
                        body_indent,
                        return_tail,
                    )?);
                }

                body => {
                    let value = self.expression(body, body_indent)?;
                    let body_pad = " ".repeat(body_indent);

                    if return_tail
                        && !matches!(body, Expr::Return(_) | Expr::Break(_) | Expr::Continue(_))
                    {
                        output.push_str(&format!("{body_pad}return {value};\n"));
                    } else {
                        output.push_str(&format!("{body_pad}{value};\n"));
                    }
                }
            }

            if guard.is_some() {
                let guard_pad = " ".repeat(indent + 2);
                output.push_str(&format!("{guard_pad}}}\n"));
            }

            output.push_str(&format!("{pad}}}\n"));

            self.expression_types.restore_bindings(saved);
            self.identifiers.restore_bindings(saved_identifiers);

            first = false;
        }

        if selected.is_some() {
            if return_tail {
                output.push_str(&format!(
                    "{pad}throw new Error(\"non-exhaustive Rust match\");\n"
                ));
            } else if let Some(selected) = &selected {
                output.push_str(&format!(
                    "{pad}if (!{selected}) {{ throw new Error(\"non-exhaustive Rust match\"); }}\n"
                ));
            }
        } else if !has_wildcard && !first {
            output.push_str(&format!(
                "{pad}else {{ throw new Error(\"non-exhaustive Rust match\"); }}\n"
            ));
        }

        Ok(output)
    }

    fn match_pattern(
        &mut self,
        pattern: &Pat,
        value: &str,
        _indent: usize,
    ) -> Result<(String, Vec<String>, bool), Box<dyn Error>> {
        match pattern {
            Pat::Wild(_) => Ok(("true".to_owned(), Vec::new(), true)),

            Pat::Ident(identifier)
                if identifier.ident == "None"
                    && identifier.subpat.is_none()
                    && identifier.by_ref.is_none()
                    && identifier.mutability.is_none() =>
            {
                Ok((format!("{value} === null"), Vec::new(), false))
            }

            Pat::Path(path) => {
                let variant = path
                    .path
                    .segments
                    .last()
                    .ok_or("match path has no variant")?
                    .ident
                    .to_string();

                Ok((format!("{value} === {variant:?}"), Vec::new(), false))
            }

            Pat::TupleStruct(tuple) => {
                let variant = tuple
                    .path
                    .segments
                    .last()
                    .ok_or("tuple-struct match pattern has no variant")?
                    .ident
                    .to_string();

                if tuple.elems.len() != 1 {
                    return Err(
                        "tuple enum match variants with more than one field require dedicated transpilation"
                            .into(),
                    );
                }

                let field = tuple.elems.first().expect("one tuple field");

                let condition = if variant == "Some" {
                    format!("{value} !== null")
                } else {
                    format!(
                        "typeof {value} === \"object\" && {value} !== null && {variant:?} in {value}"
                    )
                };

                let mut bindings = Vec::new();

                if !matches!(field, Pat::Wild(_)) {
                    let binding = self.pattern(field)?;

                    let source = if variant == "Some" {
                        value.to_owned()
                    } else {
                        format!("{value}.{variant}")
                    };

                    bindings.push(format!("const {binding} = {source};"));
                }

                Ok((condition, bindings, false))
            }

            other => Err(format!(
                "unsupported reachable Rust match pattern: {}",
                quote::ToTokens::to_token_stream(other,),
            )
            .into()),
        }
    }

    fn validate_collection_option(
        &self,
        receiver_type: Option<&syn::Type>,
        receiver_kind: Option<&str>,
        method: &str,
    ) -> Result<(), Box<dyn Error>> {
        let argument_index = match (receiver_kind, method) {
            (Some("Vec"), "get" | "first" | "last" | "pop")
            | (Some("RustIterator"), "next" | "find") => 0,

            (Some("HashMap" | "BTreeMap"), "get" | "insert" | "remove") => 1,

            _ => return Ok(()),
        };

        let payload = receiver_type
            .and_then(|ty| ty.type_argument(argument_index))
            .ok_or_else(|| {
                format!(
                    "cannot resolve Option payload for {}::{method}",
                    receiver_kind.unwrap_or("collection"),
                )
            })?;

        self.type_transpiler
            .validate_option_payload(&payload)
            .map_err(|error| {
                format!(
                    "{}::{method}: {error}",
                    receiver_kind.unwrap_or("collection"),
                )
                .into()
            })
    }

    fn temporary(&mut self, prefix: &str) -> String {
        let index = self.temporary_index;

        self.temporary_index += 1;

        format!("__rust_{prefix}_{index}")
    }

    fn argument(&mut self, expression: &Expr, indent: usize) -> Result<String, Box<dyn Error>> {
        if let Expr::Path(path) = expression
            && let Some(syn::Fields::Unnamed(fields)) =
                self.expression_types.variant_fields(&path.path)
        {
            if fields.unnamed.len() != 1 {
                return Err("unsupported enum constructor callback arity".into());
            }

            let variant = path
                .path
                .segments
                .last()
                .ok_or("enum constructor has no name")?
                .ident
                .to_string();

            return Ok(format!("(value) => ({{ {variant}: value }})"));
        }

        self.expression(expression, indent)
    }

    fn integer_constructor(&mut self, name: &str, value: &str) -> Result<String, Box<dyn Error>> {
        let numeric_type = RustTypeTranspiledIntoTs::from_rust_ident(name)
            .ok_or("integer type has no canonical mapping")?;

        self.numeric_types.insert(numeric_type);

        Ok(format!("{name}.fromInteger({value})"))
    }

    fn integer_operand(
        &mut self,
        expression: &Expr,
        name: &str,
        indent: usize,
    ) -> Result<String, Box<dyn Error>> {
        match expression {
            Expr::Paren(value) => self.integer_operand(&value.expr, name, indent),

            Expr::Group(value) => self.integer_operand(&value.expr, name, indent),

            Expr::Lit(literal) => {
                if let Lit::Int(value) = &literal.lit
                    && value.suffix().is_empty()
                {
                    return self.integer_constructor(name, &format!("{}n", value.base10_digits()));
                }

                self.expression(expression, indent)
            }

            Expr::Unary(unary) => {
                if matches!(unary.op, UnOp::Neg(_))
                    && let Expr::Lit(literal) = unary.expr.as_ref()
                    && let Lit::Int(value) = &literal.lit
                    && value.suffix().is_empty()
                {
                    return self.integer_constructor(name, &format!("-{}n", value.base10_digits()));
                }

                self.expression(expression, indent)
            }

            _ => self.expression(expression, indent),
        }
    }

    fn float_binary(
        &mut self,
        binary: &syn::ExprBinary,
        indent: usize,
    ) -> Result<Option<String>, Box<dyn Error>> {
        let left_type = self
            .expression_types
            .infer(&binary.left)
            .as_ref()
            .and_then(syn::Type::type_name);

        let right_type = self
            .expression_types
            .infer(&binary.right)
            .as_ref()
            .and_then(syn::Type::type_name);

        let Some(name) = left_type.as_ref().or(right_type.as_ref()) else {
            return Ok(None);
        };

        if name != "f32" {
            return Ok(None);
        }

        if let (Some(left), Some(right)) = (&left_type, &right_type)
            && left != right
        {
            return Err("floating-point expression requires matching operand types".into());
        }

        let (operator, assignment) = match binary.op {
            BinOp::Add(_) => ("+", false),
            BinOp::Sub(_) => ("-", false),
            BinOp::Mul(_) => ("*", false),
            BinOp::Div(_) => ("/", false),
            BinOp::Rem(_) => ("%", false),

            BinOp::AddAssign(_) => ("+", true),
            BinOp::SubAssign(_) => ("-", true),
            BinOp::MulAssign(_) => ("*", true),
            BinOp::DivAssign(_) => ("/", true),
            BinOp::RemAssign(_) => ("%", true),

            _ => return Ok(None),
        };

        self.numeric_types.insert(RustTypeTranspiledIntoTs::F32);

        let left = self.expression(&binary.left, indent)?;
        let right = self.expression(&binary.right, indent)?;

        let left = if left_type.is_none() {
            format!("f32.castFloat({left})")
        } else {
            left
        };

        let right = if right_type.is_none() {
            format!("f32.castFloat({right})")
        } else {
            right
        };

        let value = format!("f32.arithmetic({left}, {right}, {operator:?})");

        if assignment {
            let supported_target = match binary.left.as_ref() {
                Expr::Path(path) => path.path.segments.len() == 1,

                Expr::Field(field) => matches!(
                    field.base.as_ref(),
                    Expr::Path(path) if path.path.is_ident("self")
                ),

                _ => false,
            };

            if !supported_target {
                return Err("compound assignment requires a stable Rust assignment target".into());
            }

            let target = self.expression(&binary.left, indent)?;

            return Ok(Some(format!("({target} = {value}, null)")));
        }

        Ok(Some(value))
    }

    fn integer_binary(
        &mut self,
        binary: &syn::ExprBinary,
        indent: usize,
    ) -> Result<Option<String>, Box<dyn Error>> {
        let left_type = self
            .expression_types
            .infer(&binary.left)
            .as_ref()
            .and_then(syn::Type::type_name);

        let right_type = self
            .expression_types
            .infer(&binary.right)
            .as_ref()
            .and_then(syn::Type::type_name);

        let Some(name) = left_type.as_ref().or(right_type.as_ref()) else {
            return Ok(None);
        };

        if !RustInteger::names_integer_type(name) {
            return Ok(None);
        }

        let (operator, assignment, comparison) = match binary.op {
            BinOp::Add(_) => ("+", false, false),
            BinOp::Sub(_) => ("-", false, false),
            BinOp::Mul(_) => ("*", false, false),
            BinOp::Div(_) => ("/", false, false),
            BinOp::Rem(_) => ("%", false, false),

            BinOp::BitAnd(_) => ("&", false, false),
            BinOp::BitOr(_) => ("|", false, false),
            BinOp::BitXor(_) => ("^", false, false),
            BinOp::Shl(_) => ("<<", false, false),
            BinOp::Shr(_) => (">>", false, false),

            BinOp::AddAssign(_) => ("+", true, false),
            BinOp::SubAssign(_) => ("-", true, false),
            BinOp::MulAssign(_) => ("*", true, false),
            BinOp::DivAssign(_) => ("/", true, false),
            BinOp::RemAssign(_) => ("%", true, false),

            BinOp::BitAndAssign(_) => ("&", true, false),
            BinOp::BitOrAssign(_) => ("|", true, false),
            BinOp::BitXorAssign(_) => ("^", true, false),
            BinOp::ShlAssign(_) => ("<<", true, false),
            BinOp::ShrAssign(_) => (">>", true, false),

            BinOp::Eq(_) => ("===", false, true),
            BinOp::Ne(_) => ("!==", false, true),
            BinOp::Lt(_) => ("<", false, true),
            BinOp::Le(_) => ("<=", false, true),
            BinOp::Gt(_) => (">", false, true),
            BinOp::Ge(_) => (">=", false, true),

            _ => return Ok(None),
        };

        let shift = matches!(operator, "<<" | ">>");

        if shift {
            if left_type.is_none() {
                return Err("cannot resolve Rust shift result type".into());
            }

            if right_type
                .as_deref()
                .is_some_and(|name| !RustInteger::names_integer_type(name))
            {
                return Err("Rust shift requires an integer operand".into());
            }
        } else if let (Some(left), Some(right)) = (&left_type, &right_type)
            && left != right
        {
            return Err("integer expression requires matching operand types".into());
        }

        let left = self.integer_operand(&binary.left, name, indent)?;

        let right_name = if shift {
            right_type.as_deref().unwrap_or("i32")
        } else {
            name
        };

        let right = self.integer_operand(&binary.right, right_name, indent)?;

        let numeric_type = RustTypeTranspiledIntoTs::from_rust_ident(name)
            .ok_or("integer type has no canonical mapping")?;

        self.numeric_types.insert(numeric_type);

        if comparison {
            return Ok(Some(format!(
                "({name}.compare({left}, {right}) {operator} 0)"
            )));
        }

        let operation = match operator {
            "&" | "|" | "^" => "bitwise",
            "<<" | ">>" => "shift",
            _ => "arithmetic",
        };

        let value = format!("{name}.{operation}({left}, {right}, {operator:?})");

        if assignment {
            let supported_target = match binary.left.as_ref() {
                Expr::Path(path) => path.path.segments.len() == 1,

                Expr::Field(field) => matches!(
                    field.base.as_ref(),
                    Expr::Path(path) if path.path.is_ident("self")
                ),

                _ => false,
            };

            if !supported_target {
                return Err("compound assignment requires a stable Rust assignment target".into());
            }

            let target = self.expression(&binary.left, indent)?;

            return Ok(Some(format!("({target} = {value}, null)")));
        }

        Ok(Some(value))
    }

    fn path(&self, expression: &syn::ExprPath) -> Result<String, Box<dyn Error>> {
        let segments = expression
            .path
            .segments
            .iter()
            .map(|segment| segment.ident.to_string())
            .collect::<Vec<_>>();

        if segments.is_empty() {
            return Err("empty Rust path expression".into());
        }

        if segments.len() == 1 {
            if let Some(binding) = self.identifiers.binding(&segments[0]) {
                return Ok(binding.to_owned());
            }

            return Ok(match segments[0].as_str() {
                "self" => "this".to_owned(),

                "None" => "null".to_owned(),

                "timeout" => "rustTimeout".to_owned(),

                "accept_async_with_config" => "acceptWebSocketWithConfig".to_owned(),

                other => other.to_owned(),
            });
        }

        if segments[0] == "Self" {
            let owner = self.owner.as_deref().ok_or("Self used outside an impl")?;

            return Ok(format!("{owner}.{}", str::method_name(&segments[1],),));
        }

        match segments.join("::").as_str() {
            "ExitCode::SUCCESS" | "std::process::ExitCode::SUCCESS" => {
                return Ok("0".to_owned());
            }

            "ExitCode::FAILURE" | "std::process::ExitCode::FAILURE" => {
                return Ok("1".to_owned());
            }

            "Ipv4Addr::LOCALHOST" | "std::net::Ipv4Addr::LOCALHOST" => {
                return Ok("\"127.0.0.1\"".to_owned());
            }

            "Ipv6Addr::LOCALHOST" | "std::net::Ipv6Addr::LOCALHOST" => {
                return Ok("\"::1\"".to_owned());
            }

            "SocketAddr::new" | "std::net::SocketAddr::new" => {
                return Ok("rustSocketAddrNew".to_owned());
            }

            "TcpListener::bind" => {
                return Ok("NodeTcpListener.bind".to_owned());
            }

            "WebSocketConfig::default" => {
                return Ok("NodeWebSocketConfig.default".to_owned());
            }

            "Bytes::from" => {
                return Ok("bytesFrom".to_owned());
            }

            "Utf8Bytes::from" => {
                return Ok("utf8BytesFrom".to_owned());
            }

            _ => {}
        }

        Ok(segments
            .iter()
            .map(|segment| str::method_name(segment))
            .collect::<Vec<_>>()
            .join("."))
    }

    fn macro_expression(&mut self, mac: &syn::Macro) -> Result<String, Box<dyn Error>> {
        let name = mac
            .path
            .segments
            .last()
            .ok_or("macro path is empty")?
            .ident
            .to_string();

        match name.as_str() {
            "println" | "eprintln" => self.print_expression(mac, name == "eprintln"),

            "panic" | "todo" | "unreachable" => {
                Ok("(() => { throw new Error(\"Rust panic\"); })()".to_owned())
            }

            _ => Err(format!("unsupported reachable Rust macro: {name}!").into()),
        }
    }

    fn print_expression(
        &mut self,
        mac: &syn::Macro,
        stderr: bool,
    ) -> Result<String, Box<dyn Error>> {
        let arguments = syn::punctuated::Punctuated::<Expr, syn::Token![,]>::parse_terminated
            .parse2(mac.tokens.clone())?;

        let destination = if stderr {
            "console.error"
        } else {
            "console.log"
        };

        if arguments.is_empty() {
            return Ok(format!("{destination}()"));
        }

        let mut arguments = arguments.iter();

        let Some(Expr::Lit(ExprLit {
            lit: Lit::Str(format),
            ..
        })) = arguments.next()
        else {
            return Err("format macro requires a literal format string".into());
        };

        let text = format.value();

        let mut characters = text.chars().peekable();
        let mut literal = String::new();
        let mut fragments = Vec::new();

        while let Some(character) = characters.next() {
            match character {
                '{' if characters.peek() == Some(&'{') => {
                    characters.next();
                    literal.push('{');
                }

                '}' if characters.peek() == Some(&'}') => {
                    characters.next();
                    literal.push('}');
                }

                '{' => {
                    fragments.push(format!("{literal:?}"));
                    literal.clear();

                    let mut placeholder = String::new();

                    loop {
                        match characters.next() {
                            Some('}') => break,

                            Some(character) => placeholder.push(character),

                            None => return Err("unterminated format placeholder".into()),
                        }
                    }

                    let (name, specification) =
                        placeholder.split_once(':').unwrap_or((&placeholder, ""));

                    if !matches!(specification, "" | "?") {
                        return Err(
                            format!("unsupported format specification: {specification}").into()
                        );
                    }

                    let expression = if name.is_empty() {
                        arguments
                            .next()
                            .ok_or("missing positional format argument")?
                            .clone()
                    } else {
                        let identifier = syn::parse_str::<syn::Ident>(name)?;

                        syn::parse_quote!(#identifier)
                    };

                    let value = self.expression(&expression, 0)?;

                    fragments.push(format!("String({value})"));
                }

                '}' => return Err("unmatched format closing brace".into()),

                character => literal.push(character),
            }
        }

        if arguments.next().is_some() {
            return Err("unused positional format argument".into());
        }

        fragments.push(format!("{literal:?}"));

        Ok(format!("{destination}({})", fragments.join(" + ")))
    }

    fn pattern(&mut self, pattern: &Pat) -> Result<String, Box<dyn Error>> {
        match pattern {
            Pat::Ident(value) => {
                if value.subpat.is_some() {
                    return Err("binding with a subpattern requires dedicated transpilation".into());
                }

                let source = value.ident.to_string();
                Ok(self
                    .identifiers
                    .declare(&source, str::source_name(&source), "__rust_"))
            }

            Pat::Wild(_) => {
                let name = self.temporary("unused");

                Ok(name)
            }

            Pat::Reference(value) => self.pattern(&value.pat),

            Pat::Type(value) => self.pattern(&value.pat),

            Pat::Tuple(value) => {
                let members = value
                    .elems
                    .iter()
                    .map(|pattern| self.pattern(pattern))
                    .collect::<Result<Vec<_>, _>>()?;

                Ok(format!("[{}]", members.join(", ")))
            }

            other => Err(format!(
                "unsupported reachable Rust binding pattern: {}",
                other.to_token_stream(),
            )
            .into()),
        }
    }

    fn member_name(&self, receiver: &Expr, name: &str) -> String {
        match self.expression_types.type_name_of(receiver) {
            Some(owner) => self
                .expression_types
                .items()
                .typescript_field_name(&owner, name),

            None => str::source_name(name).to_owned(),
        }
    }
}
