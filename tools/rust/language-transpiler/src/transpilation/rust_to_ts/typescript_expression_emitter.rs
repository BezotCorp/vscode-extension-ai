use std::{collections::BTreeSet, error::Error};

use quote::ToTokens;

use crate::transpilation::rust_to_ts::{escaping_flow::EscapingFlow, source_names::SourceNames};
use syn::{
    BinOp, Expr, ExprLit, Item, Lit, Member, Pat, ReceiverKind, Stmt, Type, UnOp, parse::Parser,
};

use crate::{
    ecosystem_ecmascript::TypeScriptIdentifiers,
    ecosystem_rust::{
        DerivedDefault, RustExpressionTypes, RustIdentifier, RustInteger, RustOperand,
        RustReachability, RustTypeMembers, SerdeAttributes, SynTypeReading,
    },
    language_mappings::{RustTypeTranspiledIntoTs, TypeScriptIntegerBounds},
    transpilation::{EnumRepresentation, LiteralExpression, SemanticItems, TypeTranspiler},
};

pub(crate) struct TypeScriptExpressionEmitter<'a> {
    owner: Option<String>,
    expression_types: RustExpressionTypes<'a>,
    type_transpiler: &'a TypeTranspiler<'a>,
    identifiers: TypeScriptIdentifiers,
    numeric_types: BTreeSet<RustTypeTranspiledIntoTs>,
    return_type: Option<Type>,
    closure_input: Option<Type>,
    boundary: Option<String>,
    propagations: usize,
    source_names: BTreeSet<String>,
    owns_receiver: bool,
}

impl<'a> TypeScriptExpressionEmitter<'a> {
    pub(crate) fn new(
        owner: String,
        items: &'a [syn::Item],
        block: &syn::Block,
        signature: &syn::Signature,
        type_transpiler: &'a TypeTranspiler<'a>,
    ) -> Self {
        let source_names = SourceNames::collect(signature, block);
        let mut identifiers =
            TypeScriptIdentifiers::new(Self::global_names(items), source_names.clone());

        for input in &signature.inputs {
            if let syn::FnArg::Typed(argument) = input
                && let Pat::Ident(identifier) = argument.pat.as_ref()
            {
                let source = identifier.ident.to_string();
                identifiers.declare(&source, str::source_name(&source));
            }
        }

        let return_type = match &signature.output {
            syn::ReturnType::Type(_, ty) => Some(ty.as_ref().clone()),
            syn::ReturnType::Default => None,
        };

        Self {
            expression_types: RustExpressionTypes::new(items, owner.clone(), signature),
            type_transpiler,
            identifiers,
            owner: Some(owner),
            numeric_types: BTreeSet::new(),
            return_type,
            closure_input: None,
            boundary: None,
            propagations: 0,
            source_names,
            owns_receiver: signature
                .receiver()
                .is_some_and(|receiver| matches!(receiver.kind, ReceiverKind::Value)),
        }
    }

    /* Names a local of the generated code must not shadow. */
    fn global_names(items: &[Item]) -> BTreeSet<String> {
        let mut names = [
            "Math",
            "Object",
            "Promise",
            "Symbol",
            "Uint8Array",
            "globalThis",
        ]
        .into_iter()
        .map(str::to_owned)
        .collect::<BTreeSet<_>>();

        names.extend(items.iter().filter_map(|item| match item {
            Item::Struct(item) => Some(item.ident.to_string()),
            Item::Enum(item) => Some(item.ident.to_string()),
            Item::Type(item) => Some(item.ident.to_string()),
            _ => None,
        }));

        names
    }

    /* The names the function's source binds. */
    pub(crate) fn taken_names(&self) -> BTreeSet<String> {
        self.source_names
            .union(self.identifiers.used())
            .cloned()
            .collect()
    }

    /* The local that carries `?` out of the function, when the body uses it. */
    pub(crate) fn boundary(&self) -> Option<&str> {
        self.boundary.as_deref()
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

                let value = self.value(&init.expr, indent)?;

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

            Stmt::Expr(Expr::Block(block), _) => {
                let body = self.block_with_tail(&block.block, indent + 2, is_tail)?;

                Ok(format!("{pad}{{\n{body}{pad}}}\n"))
            }

            Stmt::Expr(expression, semicolon) => {
                let value = if semicolon.is_none() && is_tail {
                    self.value(expression, indent)?
                } else {
                    self.expression(expression, indent)?
                };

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
                if let Some((enumeration, variant)) = self.variant_of(&path.path) {
                    let representation = EnumRepresentation::new(enumeration)?;
                    let variant = representation.variant(&variant)?;

                    if matches!(variant.fields, syn::Fields::Unit) {
                        return representation.unit(variant);
                    }
                }

                self.path(path)
            }

            Expr::Lit(expression) => {
                if let Lit::Float(value) = &expression.lit
                    && value.suffix() == "f32"
                {
                    self.numeric_types.insert(RustTypeTranspiledIntoTs::F32);

                    return Ok(format!(
                        "\u{1}f32\u{1}.castFloat({})",
                        value.base10_digits(),
                    ));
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

                    let standard_owner =
                        owner.as_deref().is_some_and(|owner| !self.declares(owner));

                    if standard_owner && call.args.is_empty() && function.as_deref() == Some("new")
                    {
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
                        && standard_owner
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

                    if let Some((enumeration, variant)) = self.variant_of(&path.path) {
                        let representation = EnumRepresentation::new(enumeration)?;
                        let variant = representation.variant(&variant)?;

                        if variant.fields.len() != call.args.len() {
                            return Err("enum variant argument count mismatch".into());
                        }

                        let arguments = call
                            .args
                            .iter()
                            .map(|argument| self.expression(argument, indent))
                            .collect::<Result<Vec<_>, _>>()?;

                        return representation.tuple(variant, &arguments);
                    }

                    if let Some((variant, _)) = self.expression_types.web_socket_message(&path.path)
                    {
                        let [argument] = call.args.iter().collect::<Vec<_>>()[..] else {
                            return Err("a WebSocket message requires one payload".into());
                        };

                        return Ok(format!(
                            "{{ {variant}: {} }}",
                            self.expression(argument, indent)?
                        ));
                    }
                }

                let callee = self.expression(&call.func, indent)?;

                let wraps_value = matches!(callee.as_str(), "Some" | "Ok" | "Err");

                let arguments = call
                    .args
                    .iter()
                    .map(|argument| {
                        if wraps_value {
                            self.value(argument, indent)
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

                        match self.expression_types.infer(&call.args[0]) {
                            Some(payload) => {
                                self.type_transpiler.validate_option_payload(&payload)?;
                            }

                            None if matches!(call.args[0], Expr::Lit(_) | Expr::Unary(_)) => {}

                            None => {
                                return Err("cannot determine the Some payload type".into());
                            }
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

                let owner = receiver_type
                    .as_ref()
                    .and_then(|ty| self.expression_types.declared_name(ty));

                let receiver_kind = receiver_type
                    .as_ref()
                    .and_then(|ty| self.expression_types.std_name(ty));

                let method = call.method.to_string();
                let method = str::source_name(&method).to_owned();

                self.validate_collection_option(
                    receiver_type.as_ref(),
                    receiver_kind.as_deref(),
                    &method,
                )?;

                if receiver_kind.as_deref() == Some("Option") && method == "map" {
                    self.validate_mapped_option(expression)?;
                }

                let receiver = self.expression(&call.receiver, indent)?;

                let input = self.closure_input_of(
                    receiver_type.as_ref(),
                    receiver_kind.as_deref(),
                    &method,
                );

                let arguments = call
                    .args
                    .iter()
                    .map(|argument| {
                        self.closure_input = input.clone();

                        let value = self.argument(argument, indent);

                        self.closure_input = None;

                        value
                    })
                    .collect::<Result<Vec<_>, _>>()?;

                /* A method of the crate's own type is never a standard one. */
                if let Some(owner) = owner {
                    return self.declared_method(
                        &owner,
                        &method,
                        &call.receiver,
                        receiver,
                        &arguments,
                    );
                }

                let element = receiver_type
                    .as_ref()
                    .and_then(|ty| ty.type_argument(0))
                    .map(|ty| self.expression_types.operand_of(&ty));

                let value_kind = receiver_type
                    .as_ref()
                    .map(|ty| self.expression_types.operand_of(ty))
                    .unwrap_or(RustOperand::Unknown);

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

                        Ok(format!(
                            "\u{1}{name}\u{1}.{operation}({receiver}, {argument})"
                        ))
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

                        Ok(format!("\u{1}{unsigned}\u{1}.fromUnsignedAbs({receiver})"))
                    }

                    "get" | "insert" | "remove"
                        if matches!(receiver_kind.as_deref(), Some("BTreeMap" | "HashMap")) =>
                    {
                        let expected = if method == "insert" { 2 } else { 1 };

                        if arguments.len() != expected {
                            return Err("invalid Rust map argument count".into());
                        }

                        let helper = match method.as_str() {
                            "get" => "\u{1}rustMapGet\u{1}",
                            "insert" if receiver_kind.as_deref() == Some("BTreeMap") => {
                                "\u{1}rustBTreeMapInsert\u{1}"
                            }
                            "insert" => "\u{1}rustMapInsert\u{1}",
                            "remove" => "\u{1}rustMapRemove\u{1}",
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

                    "clone" if arguments.is_empty() && value_kind.has_value_identity() => {
                        Ok(receiver)
                    }

                    "clone"
                        if receiver_kind.as_deref() == Some("Option")
                            && element
                                .as_ref()
                                .is_some_and(RustOperand::has_value_identity) =>
                    {
                        Ok(receiver)
                    }

                    "clone"
                        if receiver_kind.as_deref() == Some("Vec")
                            && element
                                .as_ref()
                                .is_some_and(RustOperand::has_value_identity) =>
                    {
                        Ok(format!("\u{1}rustToVec\u{1}({receiver})"))
                    }

                    "split_once" if matches!(receiver_kind.as_deref(), Some("String" | "str")) => {
                        if arguments.len() != 1 {
                            return Err("split_once requires one separator".into());
                        }

                        Ok(format!(
                            "\u{1}rustSplitOnce\u{1}({receiver}, {})",
                            arguments[0]
                        ))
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
                            "\u{1}rustParseInteger\u{1}({receiver}, {minimum}, {maximum}, (value) => {constructor})"
                        ))
                    }

                    "skip" if receiver_kind.as_deref() == Some("RustIterator") => {
                        if arguments.len() != 1 {
                            return Err("iterator skip requires one count".into());
                        }

                        Ok(format!("\u{1}rustSkip\u{1}({receiver}, {})", arguments[0]))
                    }

                    "and_then" if receiver_kind.as_deref() == Some("Result") => {
                        if arguments.len() != 1 {
                            return Err("Result::and_then requires one mapper".into());
                        }

                        Ok(format!(
                            "\u{1}rustAndThen\u{1}({receiver}, {})",
                            arguments[0]
                        ))
                    }

                    "get" | "truncate" | "push" if receiver_kind.as_deref() == Some("Vec") => {
                        if arguments.len() != 1 {
                            return Err("vector operation requires one argument".into());
                        }

                        let argument = &arguments[0];

                        Ok(match method.as_str() {
                            "get" => format!("\u{1}rustVecGet\u{1}({receiver}, {argument})"),
                            "truncate" => {
                                format!("\u{1}rustVecTruncate\u{1}({receiver}, {argument})")
                            }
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
                            "first" => format!("\u{1}rustVecGet\u{1}({receiver}, 0)"),
                            "last" => format!("({receiver}.at(-1) ?? null)"),
                            "pop" => format!("({receiver}.pop() ?? null)"),
                            "clear" => format!("\u{1}rustVecTruncate\u{1}({receiver}, 0)"),
                            "reverse" => format!("({receiver}.reverse(), null)"),
                            _ => unreachable!(),
                        })
                    }

                    "take" | "any" | "all" if receiver_kind.as_deref() == Some("RustIterator") => {
                        if arguments.len() != 1 {
                            return Err("iterator operation requires one argument".into());
                        }

                        let helper = match method.as_str() {
                            "take" => "\u{1}rustTake\u{1}",
                            "any" => "\u{1}rustAny\u{1}",
                            "all" => "\u{1}rustAll\u{1}",
                            _ => unreachable!(),
                        };

                        Ok(format!("{helper}({receiver}, {})", arguments[0]))
                    }

                    "count" | "next" if receiver_kind.as_deref() == Some("RustIterator") => {
                        if !arguments.is_empty() {
                            return Err("iterator operation takes no arguments".into());
                        }

                        let helper = if method == "count" {
                            "\u{1}rustCount\u{1}"
                        } else {
                            "\u{1}rustNext\u{1}"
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

                        Ok(format!("\u{1}rustIter\u{1}({receiver})"))
                    }

                    "find" | "filter" if receiver_kind.as_deref() == Some("RustIterator") => {
                        if arguments.len() != 1 {
                            return Err("iterator predicate requires one argument".into());
                        }

                        let helper = if method == "find" {
                            "\u{1}rustFind\u{1}"
                        } else {
                            "\u{1}rustFilter\u{1}"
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

                        Ok(format!("\u{1}rustCollect\u{1}({receiver})"))
                    }

                    "ok_or_else" if receiver_kind.as_deref() == Some("Option") => {
                        if arguments.len() != 1 {
                            return Err("Option::ok_or_else requires one argument".into());
                        }

                        Ok(format!(
                            "\u{1}rustOkOrElse\u{1}({receiver}, {})",
                            arguments[0]
                        ))
                    }

                    "unwrap_or_else" if receiver_kind.as_deref() == Some("Option") => {
                        if arguments.len() != 1 {
                            return Err("Option::unwrap_or_else requires one argument".into());
                        }

                        Ok(format!(
                            "\u{1}rustOptionUnwrapOrElse\u{1}({receiver}, {})",
                            arguments[0]
                        ))
                    }

                    "and_then" if receiver_kind.as_deref() == Some("Option") => {
                        if arguments.len() != 1 {
                            return Err("Option::and_then requires one argument".into());
                        }

                        Ok(format!(
                            "\u{1}rustOptionAndThen\u{1}({receiver}, {})",
                            arguments[0]
                        ))
                    }

                    "or_else" if receiver_kind.as_deref() == Some("Option") => {
                        if arguments.len() != 1 {
                            return Err("Option::or_else requires one argument".into());
                        }

                        Ok(format!(
                            "\u{1}rustOptionOrElse\u{1}({receiver}, {})",
                            arguments[0]
                        ))
                    }

                    "filter" if receiver_kind.as_deref() == Some("Option") => {
                        if arguments.len() != 1 {
                            return Err("Option::filter requires one argument".into());
                        }

                        Ok(format!(
                            "\u{1}rustOptionFilter\u{1}({receiver}, {})",
                            arguments[0]
                        ))
                    }

                    "or" if receiver_kind.as_deref() == Some("Option") => {
                        if arguments.len() != 1 {
                            return Err("Option::or requires one argument".into());
                        }

                        Ok(format!(
                            "\u{1}rustOptionOr\u{1}({receiver}, {})",
                            arguments[0]
                        ))
                    }

                    "unwrap_or_else" if receiver_kind.as_deref() == Some("Result") => {
                        if arguments.len() != 1 {
                            return Err("Result::unwrap_or_else requires one argument".into());
                        }

                        Ok(format!(
                            "\u{1}rustResultUnwrapOrElse\u{1}({receiver}, {})",
                            arguments[0]
                        ))
                    }

                    "or_else" if receiver_kind.as_deref() == Some("Result") => {
                        if arguments.len() != 1 {
                            return Err("Result::or_else requires one argument".into());
                        }

                        Ok(format!(
                            "\u{1}rustResultOrElse\u{1}({receiver}, {})",
                            arguments[0]
                        ))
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

                        Ok(format!("\u{1}rustOkOr\u{1}({receiver}, {})", arguments[0]))
                    }

                    "map" if receiver_kind.as_deref() == Some("Option") => {
                        if arguments.len() != 1 {
                            return Err("Option::map requires one mapper".into());
                        }

                        Ok(format!(
                            "\u{1}rustOptionMap\u{1}({receiver}, {})",
                            arguments[0]
                        ))
                    }

                    "unwrap" if receiver_kind.as_deref() == Some("Option") => {
                        Ok(format!("\u{1}rustOptionUnwrap\u{1}({receiver})"))
                    }

                    "unwrap_or" if receiver_kind.as_deref() == Some("Option") => {
                        if arguments.len() != 1 {
                            return Err("Option::unwrap_or requires one value".into());
                        }

                        Ok(format!(
                            "\u{1}rustOptionUnwrapOr\u{1}({receiver}, {})",
                            arguments[0],
                        ))
                    }

                    "map_err" | "map" if receiver_kind.as_deref() == Some("Result") => {
                        if arguments.len() != 1 {
                            return Err(format!("Rust {method} requires exactly one mapper").into());
                        }

                        let helper = if method == "map_err" {
                            "\u{1}rustMapErr\u{1}"
                        } else {
                            "\u{1}rustMap\u{1}"
                        };

                        Ok(format!("{helper}({receiver}, {})", arguments[0],))
                    }

                    "unwrap" if receiver_kind.as_deref() == Some("Result") => {
                        Ok(format!("\u{1}rustUnwrap\u{1}({receiver})"))
                    }

                    "unwrap_or" if receiver_kind.as_deref() == Some("Result") => {
                        if arguments.len() != 1 {
                            return Err("Rust unwrap_or requires one fallback".into());
                        }

                        Ok(format!(
                            "\u{1}rustUnwrapOr\u{1}({receiver}, {})",
                            arguments[0],
                        ))
                    }

                    "as_bytes" if matches!(receiver_kind.as_deref(), Some("String" | "str")) => {
                        Ok(format!("new TextEncoder().encode({receiver})"))
                    }

                    "to_vec"
                        if receiver_kind.as_deref() == Some("Vec")
                            && element
                                .as_ref()
                                .is_some_and(RustOperand::has_value_identity) =>
                    {
                        Ok(format!("\u{1}rustToVec\u{1}({receiver})"))
                    }

                    "ip" if receiver_kind.as_deref() == Some("SocketAddr") => {
                        Ok(format!("\u{1}rustSocketAddrIp\u{1}({receiver})"))
                    }

                    "is_loopback"
                        if matches!(
                            receiver_kind.as_deref(),
                            Some("IpAddr" | "Ipv4Addr" | "Ipv6Addr")
                        ) =>
                    {
                        Ok(format!("\u{1}rustIpIsLoopback\u{1}({receiver})"))
                    }

                    "len"
                        if matches!(
                            receiver_kind.as_deref(),
                            Some(
                                "Vec"
                                    | "String"
                                    | "str"
                                    | "BTreeMap"
                                    | "HashMap"
                                    | "BTreeSet"
                                    | "HashSet"
                                    | "Bytes"
                                    | "Utf8Bytes"
                            )
                        ) =>
                    {
                        Ok(format!("\u{1}rustLen\u{1}({receiver})"))
                    }

                    "is_empty"
                        if matches!(
                            receiver_kind.as_deref(),
                            Some("BTreeMap" | "HashMap" | "BTreeSet" | "HashSet")
                        ) =>
                    {
                        Ok(format!("({receiver}.size === 0)"))
                    }

                    "is_empty"
                        if matches!(
                            receiver_kind.as_deref(),
                            Some("Vec" | "String" | "str" | "Bytes" | "Utf8Bytes")
                        ) =>
                    {
                        Ok(format!("({receiver}.length === 0)"))
                    }

                    "is_some" if receiver_kind.as_deref() == Some("Option") => {
                        Ok(format!("({receiver} !== null)"))
                    }

                    "is_none" if receiver_kind.as_deref() == Some("Option") => {
                        Ok(format!("({receiver} === null)"))
                    }

                    "to_string" if value_kind == RustOperand::Double => {
                        Ok(format!("\u{1}rustDisplayFloat\u{1}({receiver})"))
                    }

                    "to_string" if value_kind == RustOperand::Single => {
                        Ok(format!("\u{1}rustDisplaySingle\u{1}({receiver})"))
                    }

                    "to_string"
                        if value_kind.has_value_identity()
                            && !matches!(value_kind, RustOperand::UnitEnum { .. }) =>
                    {
                        Ok(format!("String({receiver})"))
                    }

                    "to_owned" if value_kind.has_value_identity() => Ok(receiver),

                    _ => self.runtime_method(
                        receiver_kind.as_deref(),
                        &method,
                        &receiver,
                        &arguments,
                    ),
                }
            }

            Expr::Await(awaited) => Ok(format!(
                "await {}",
                self.expression(&awaited.base, indent,)?,
            )),

            Expr::Try(tried) => {
                self.validate_propagation(&tried.expr)?;

                let value = self.expression(&tried.expr, indent)?;

                let boundary = match &self.boundary {
                    Some(boundary) => boundary.clone(),

                    None => {
                        let boundary = self.identifiers.temporary("result");
                        self.boundary = Some(boundary.clone());
                        boundary
                    }
                };

                self.propagations += 1;

                Ok(format!("{boundary}.take({value})"))
            }

            Expr::Field(field) => {
                let base = self.expression(&field.base, indent)?;

                match &field.member {
                    Member::Named(name) => {
                        /*
                         * Rust field names are part of the projected
                         * data shape. Do not silently camelCase them.
                         */
                        let name = self.member_name(&field.base, &name.to_string())?;

                        Ok(format!("{base}.{name}"))
                    }

                    Member::Unnamed(index) => Ok(format!("{base}[{}]", index.index,)),
                }
            }

            Expr::Binary(binary) => {
                self.reject_dereferenced_target(binary)?;

                if let Some(value) = self.integer_binary(binary, indent)? {
                    return Ok(value);
                }

                if let Some(value) = self.float_binary(binary, indent)? {
                    return Ok(value);
                }

                self.plain_binary(binary, indent)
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

                        return Ok(format!("\u{1}{name}\u{1}.{operation}({value})"));
                    }

                    if name == "f32" && matches!(unary.op, UnOp::Neg(_)) {
                        self.numeric_types.insert(RustTypeTranspiledIntoTs::F32);

                        let value = self.expression(&unary.expr, indent)?;

                        return Ok(format!("\u{1}f32\u{1}.negate({value})"));
                    }
                }

                if !matches!(unary.op, UnOp::Deref(_)) {
                    let operand = self.expression_types.operand(&unary.expr);

                    let supported = match unary.op {
                        UnOp::Not(_) => operand == RustOperand::Boolean,
                        _ => matches!(operand, RustOperand::Double | RustOperand::IntegerLiteral),
                    };

                    if !supported {
                        return Err(format!(
                            "cannot preserve the semantics of: {}",
                            unary.to_token_stream()
                        )
                        .into());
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

            Expr::Reference(value) => {
                if value.mutability.is_some()
                    && self
                        .expression_types
                        .operand(&value.expr)
                        .has_value_identity()
                {
                    return Err("mutable references to primitive values are not supported".into());
                }

                self.expression(&value.expr, indent)
            }

            Expr::Assign(value) => {
                if matches!(value.left.as_ref(), Expr::Unary(unary) if matches!(unary.op, UnOp::Deref(_)))
                {
                    return Err("assignment through a reference is not supported".into());
                }

                let mut target = self.expression(&value.left, indent)?;

                /* `rustIndex` reads an element: a target needs the position. */
                if let Expr::Index(index) = value.left.as_ref() {
                    target = format!(
                        "{receiver}[\u{1}rustPosition\u{1}({receiver}, {})]",
                        self.expression(&index.index, indent)?,
                        receiver = self.expression(&index.expr, indent)?,
                    );
                }

                Ok(format!("{target} = {}", self.value(&value.right, indent)?,))
            }

            Expr::Return(value) => {
                if let Some(value) = &value.expr {
                    Ok(format!("return {}", self.value(value, indent)?))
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
                    .map(|value| self.value(value, indent))
                    .collect::<Result<Vec<_>, _>>()?;

                Ok(format!("[{}]", values.join(", "),))
            }

            Expr::Array(array) => {
                let values = array
                    .elems
                    .iter()
                    .map(|value| self.value(value, indent))
                    .collect::<Result<Vec<_>, _>>()?;

                Ok(format!("[{}]", values.join(", "),))
            }

            Expr::Index(index) => {
                let receiver = self.expression_types.infer(&index.expr);

                if receiver
                    .as_ref()
                    .and_then(|ty| self.expression_types.std_name(ty))
                    .as_deref()
                    != Some("Vec")
                {
                    return Err("indexing is only supported on Rust sequences".into());
                }

                Ok(format!(
                    "\u{1}rustIndex\u{1}({}, {})",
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

                let last = structure
                    .path
                    .segments
                    .last()
                    .ok_or("Rust struct expression has no type")?
                    .ident
                    .to_string();

                let fields = structure
                    .fields
                    .iter()
                    .map(|field| {
                        let name = match &field.member {
                            Member::Named(name) => str::source_name(&name.to_string()).to_owned(),

                            Member::Unnamed(index) => index.index.to_string(),
                        };

                        if name == "__proto__" {
                            return Err("__proto__ cannot be a TypeScript field name".into());
                        }

                        let value = self.value(&field.expr, indent)?;

                        Ok((name, value))
                    })
                    .collect::<Result<Vec<_>, Box<dyn Error>>>()?;

                if let Some((enumeration, variant)) = self.variant_of(&structure.path) {
                    let representation = EnumRepresentation::new(enumeration)?;

                    return representation.structure(representation.variant(&variant)?, &fields);
                }

                if !self.declares(&last) {
                    return Err(format!("unresolved Rust structure: {last}").into());
                }

                let fields = fields
                    .iter()
                    .map(|(name, value)| format!("{name}: {value}"))
                    .collect::<Vec<_>>();

                Ok(format!("new \u{1}{last}\u{1}({{ {} }})", fields.join(", ")))
            }

            Expr::If(expression) => {
                if expression.else_branch.is_none() {
                    return Err("value-producing if requires an else branch".into());
                }

                Self::reject_escaping_flow(&Expr::If(expression.clone()))?;

                let body = self.if_statement(expression, indent + 2, true)?;

                Ok(format!("(() => {{\n{}{}}})()", body, " ".repeat(indent)))
            }

            Expr::Match(expression) => {
                Self::reject_escaping_flow(&Expr::Match(expression.clone()))?;

                let body = self.match_statement(expression, indent + 2, true)?;

                Ok(format!("(() => {{\n{}{}}})()", body, " ".repeat(indent)))
            }

            Expr::Closure(closure) => {
                let bindings = self.expression_types.bindings();
                let identifiers = self.identifiers.bindings();
                let propagations = self.propagations;
                let input = self.closure_input.take();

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
                            Ok(self.identifiers.temporary("unused"))
                        } else {
                            self.expression_types
                                .bind(pattern, input.clone().filter(|_| index == 0));

                            self.pattern(pattern)
                        }
                    })
                    .collect::<Result<Vec<_>, _>>()?;

                let body = self.value(&closure.body, indent)?;

                self.expression_types.restore_bindings(bindings);
                self.identifiers.restore_bindings(identifiers);

                if self.propagations != propagations {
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

                    return Ok(format!("\u{1}f32\u{1}.{operation}({value})"));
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

                Ok(format!("\u{1}{destination}\u{1}.{operation}({value})"))
            }

            Expr::Block(block) => {
                Self::reject_escaping_flow(&Expr::Block(block.clone()))?;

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
            let temporary = self.identifiers.temporary("if_let");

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
                    let value = self.value(alternate, indent + 2)?;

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
        let temporary = self.identifiers.temporary("let_else");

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

        if matches!(expression.expr.as_ref(), Expr::Reference(reference) if reference.mutability.is_some())
            && inferred
                .as_ref()
                .is_some_and(|ty| self.expression_types.operand_of(ty).has_value_identity())
        {
            return Err("mutable iteration requires object-backed Rust elements".into());
        }

        let iterable = match receiver
            .as_ref()
            .and_then(|ty| self.expression_types.std_name(ty))
            .as_deref()
        {
            Some("BTreeMap") => format!("\u{1}rustBTreeEntries\u{1}({value})"),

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

        let temporary = self.identifiers.temporary("match");

        let mut output = format!("{pad}const {temporary} = {value};\n");

        let guarded = expression
            .arms
            .iter()
            .any(|arm| matches!(&arm.pat, Pat::Guard(_)));
        let selected = if guarded {
            let selected = self.identifiers.temporary("match_selected");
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
                    let value = if return_tail {
                        self.value(body, body_indent)?
                    } else {
                        self.expression(body, body_indent)?
                    };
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
                    "{pad}throw new globalThis.Error(\"non-exhaustive Rust match\");\n"
                ));
            } else if let Some(selected) = &selected {
                output.push_str(&format!(
                    "{pad}if (!{selected}) {{ throw new globalThis.Error(\"non-exhaustive Rust match\"); }}\n"
                ));
            }
        } else if !has_wildcard && !first {
            output.push_str(&format!(
                "{pad}else {{ throw new globalThis.Error(\"non-exhaustive Rust match\"); }}\n"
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
                let (enumeration, variant) = self
                    .variant_of(&path.path)
                    .ok_or("unsupported reachable Rust match pattern")?;

                let representation = EnumRepresentation::new(enumeration)?;
                let condition =
                    representation.condition(representation.variant(&variant)?, value)?;

                Ok((condition, Vec::new(), false))
            }

            Pat::TupleStruct(tuple) => {
                if tuple.elems.len() != 1 {
                    return Err(
                        "tuple enum match variants with more than one field require dedicated transpilation"
                            .into(),
                    );
                }

                let field = tuple.elems.first().expect("one tuple field");

                let (condition, source) = match self.variant_of(&tuple.path) {
                    Some((enumeration, variant)) => {
                        let representation = EnumRepresentation::new(enumeration)?;
                        let variant = representation.variant(&variant)?;

                        (
                            representation.condition(variant, value)?,
                            representation.payload(variant, value)?,
                        )
                    }

                    None => match tuple.path.get_ident().map(ToString::to_string).as_deref() {
                        Some("Some") => (format!("{value} !== null"), value.to_owned()),

                        Some(variant @ ("Ok" | "Err")) => (
                            format!(
                                "typeof {value} === \"object\" && {value} !== null && {variant:?} in {value}"
                            ),
                            format!("{value}.{variant}"),
                        ),

                        _ => {
                            let (variant, _) = self
                                .expression_types
                                .web_socket_message(&tuple.path)
                                .ok_or("unresolved tuple-struct match pattern")?;

                            (
                                format!(
                                    "typeof {value} === \"object\" && {value} !== null && {variant:?} in {value}"
                                ),
                                format!("{value}.{variant}"),
                            )
                        }
                    },
                };

                let mut bindings = Vec::new();

                if !matches!(field, Pat::Wild(_)) {
                    let binding = self.pattern(field)?;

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

    fn argument(&mut self, expression: &Expr, indent: usize) -> Result<String, Box<dyn Error>> {
        if let Expr::Path(path) = expression
            && let Some((enumeration, variant)) = self.variant_of(&path.path)
        {
            let representation = EnumRepresentation::new(enumeration)?;
            let variant = representation.variant(&variant)?;

            if matches!(variant.fields, syn::Fields::Unnamed(_)) {
                if variant.fields.len() != 1 {
                    return Err("unsupported enum constructor callback arity".into());
                }

                let value = representation.tuple(variant, &["value".to_owned()])?;

                return Ok(format!("(value) => ({value})"));
            }
        }

        self.value(expression, indent)
    }

    /* The enum of the crate and the variant that a path names. */
    fn variant_of(&self, path: &syn::Path) -> Option<(&'a syn::ItemEnum, String)> {
        self.expression_types.variant_fields(path)?;

        let mut segments = path.segments.iter().rev();
        let variant = segments.next()?.ident.to_string();
        let name = segments.next()?.ident.to_string();

        let name = if name == "Self" {
            self.owner.clone()?
        } else {
            name
        };

        self.expression_types
            .items()
            .iter()
            .find_map(|item| match item {
                Item::Enum(enumeration) if enumeration.ident == name.as_str() => Some(enumeration),
                _ => None,
            })
            .map(|enumeration| (enumeration, variant))
    }

    fn declares(&self, name: &str) -> bool {
        self.expression_types.items().iter().any(|item| match item {
            Item::Struct(item) => item.ident == name,
            Item::Enum(item) => item.ident == name,
            _ => false,
        })
    }

    fn declared_method(
        &self,
        owner: &str,
        method: &str,
        receiver_expression: &Expr,
        receiver: String,
        arguments: &[String],
    ) -> Result<String, Box<dyn Error>> {
        let is_structure = self
            .expression_types
            .items()
            .iter()
            .any(|item| matches!(item, Item::Struct(item) if item.ident == owner));

        if self.expression_types.has_inherent_method(owner, method) {
            if !is_structure {
                return Err(
                    format!("methods on Rust enums are not supported: {owner}::{method}").into(),
                );
            }

            return Ok(format!("{receiver}.{method}({})", arguments.join(", ")));
        }

        let operand = self.expression_types.operand(receiver_expression);

        if method == "clone" && matches!(operand, RustOperand::UnitEnum { .. }) {
            return Ok(receiver);
        }

        Err(format!("unsupported method on Rust type: {owner}::{method}").into())
    }

    /* Methods of the runtime types keep the names their JavaScript API uses. */
    fn runtime_method(
        &self,
        receiver_kind: Option<&str>,
        method: &str,
        receiver: &str,
        arguments: &[String],
    ) -> Result<String, Box<dyn Error>> {
        let runtime_receiver = matches!(
            receiver_kind,
            None | Some("TcpListener" | "TcpStream" | "WebSocketStream")
        );
        let builds_configuration = receiver_kind == Some("WebSocketConfig");

        let name = match method {
            "accept" | "close" | "next" | "send" => Some(method),
            "local_addr" => Some("localAddr"),
            "max_message_size" if builds_configuration => Some("maxMessageSize"),
            "max_frame_size" if builds_configuration => Some("maxFrameSize"),
            _ => None,
        };

        match name {
            Some(name) if runtime_receiver || builds_configuration => {
                Ok(format!("{receiver}.{name}({})", arguments.join(", ")))
            }

            _ => Err(format!(
                "unsupported Rust method: {}::{method}",
                receiver_kind.unwrap_or("unresolved type")
            )
            .into()),
        }
    }

    fn closure_input_of(
        &self,
        receiver: Option<&Type>,
        receiver_kind: Option<&str>,
        method: &str,
    ) -> Option<Type> {
        let argument = match (receiver_kind?, method) {
            ("Option", "map" | "and_then" | "filter")
            | ("RustIterator", "filter" | "find" | "any" | "all")
            | ("Result", "map" | "and_then") => 0,
            ("Result", "map_err" | "or_else" | "unwrap_or_else") => 1,
            _ => return None,
        };

        receiver?.type_argument(argument)
    }

    fn validate_mapped_option(&self, call: &Expr) -> Result<(), Box<dyn Error>> {
        let payload = self
            .expression_types
            .infer(call)
            .and_then(|ty| ty.type_argument(0))
            .ok_or("cannot determine the Option::map result type")?;

        self.type_transpiler.validate_option_payload(&payload)
    }

    /* `?` returns the error unchanged: a From conversion cannot be honored. */
    fn validate_propagation(&self, value: &Expr) -> Result<(), Box<dyn Error>> {
        let expected = self
            .resolved_return_type()
            .ok_or("question-mark propagation requires Option or Result")?;

        let inner = self
            .expression_types
            .infer(value)
            .and_then(|ty| self.expression_types.canonical(&ty))
            .ok_or_else(|| {
                format!(
                    "cannot determine the type propagated by the question mark: {}",
                    value.to_token_stream()
                )
            })?;

        let kind = self.expression_types.std_name(&inner);

        match self.expression_types.std_name(&expected).as_deref() {
            Some("Option") if kind.as_deref() == Some("Option") => Ok(()),

            Some("Result") if kind.as_deref() == Some("Result") => {
                let error = |ty: &Type| {
                    ty.type_argument(1)
                        .map(|error| error.to_token_stream().to_string())
                };

                if error(&expected).is_none() || error(&expected) != error(&inner) {
                    return Err(format!(
                        "question-mark error conversion is not supported: {}",
                        value.to_token_stream()
                    )
                    .into());
                }

                Ok(())
            }

            _ => Err("unsupported question-mark propagation".into()),
        }
    }

    /* The return type with its aliases expanded. */
    pub(crate) fn resolved_return_type(&self) -> Option<Type> {
        self.expression_types.canonical(self.return_type.as_ref()?)
    }

    /*
     * A value stored or returned. Rust copies a composite Copy place, where
     * JavaScript would share it.
     */
    fn value(&mut self, expression: &Expr, indent: usize) -> Result<String, Box<dyn Error>> {
        let output = self.expression(expression, indent)?;

        if !self.is_owned_place(expression) {
            return Ok(output);
        }

        match self.expression_types.infer(expression) {
            Some(ty)
                if !matches!(ty, Type::Reference(_))
                    && self.expression_types.is_copy_composite(&ty) =>
            {
                if self.expression_types.is_shallow_copyable(&ty) {
                    return Ok(format!("[...{output}]"));
                }

                if self.expression_types.is_flat_record(&ty) {
                    return Ok(format!("{{ ...{output} }}"));
                }

                Err(format!(
                    "implicit copy of a composite Rust value would alias it: {}",
                    expression.to_token_stream()
                )
                .into())
            }

            _ => Ok(output),
        }
    }

    fn is_owned_place(&self, expression: &Expr) -> bool {
        match expression {
            Expr::Paren(value) => self.is_owned_place(&value.expr),
            Expr::Group(value) => self.is_owned_place(&value.expr),
            Expr::Field(_) | Expr::Index(_) => true,
            Expr::Unary(unary) => matches!(unary.op, UnOp::Deref(_)),
            Expr::Path(path) => path.path.get_ident().is_some_and(|name| {
                self.identifiers.binding(&name.to_string()).is_some()
                    || (name == "self" && self.owns_receiver)
            }),
            _ => false,
        }
    }

    fn reject_dereferenced_target(&self, binary: &syn::ExprBinary) -> Result<(), Box<dyn Error>> {
        if matches!(
            binary.op,
            BinOp::AddAssign(_)
                | BinOp::SubAssign(_)
                | BinOp::MulAssign(_)
                | BinOp::DivAssign(_)
                | BinOp::RemAssign(_)
                | BinOp::BitAndAssign(_)
                | BinOp::BitOrAssign(_)
                | BinOp::BitXorAssign(_)
                | BinOp::ShlAssign(_)
                | BinOp::ShrAssign(_)
        ) && matches!(binary.left.as_ref(), Expr::Unary(unary) if matches!(unary.op, UnOp::Deref(_)))
        {
            return Err("assignment through a reference is not supported".into());
        }

        Ok(())
    }

    /* A value block becomes a closure, which `return` and loops cannot leave. */
    fn reject_escaping_flow(expression: &Expr) -> Result<(), Box<dyn Error>> {
        if EscapingFlow::contains(expression) {
            return Err(
                "return, break or continue inside a value expression is not supported".into(),
            );
        }

        Ok(())
    }

    /* Operators that are neither integer nor f32 arithmetic. */
    fn plain_binary(
        &mut self,
        binary: &syn::ExprBinary,
        indent: usize,
    ) -> Result<String, Box<dyn Error>> {
        let left = self.expression_types.operand(&binary.left);
        let right = self.expression_types.operand(&binary.right);
        let either = |operand: RustOperand| left == operand || right == operand;
        let composite = left.is_composite() || right.is_composite();
        let comparable = left.has_value_identity() || right.has_value_identity();

        let unsupported = || -> Box<dyn Error> {
            format!(
                "cannot preserve the semantics of: {}",
                binary.to_token_stream()
            )
            .into()
        };

        let mut ordered_text = false;

        let operator = match binary.op {
            BinOp::And(_) => "&&",
            BinOp::Or(_) => "||",

            BinOp::Eq(_) | BinOp::Ne(_) => {
                let none = either(RustOperand::None);

                if !none && (composite || !comparable) {
                    return Err(unsupported());
                }

                if matches!(binary.op, BinOp::Eq(_)) {
                    "==="
                } else {
                    "!=="
                }
            }

            BinOp::Lt(_) | BinOp::Le(_) | BinOp::Gt(_) | BinOp::Ge(_) => {
                ordered_text = either(RustOperand::Text);

                if composite
                    || !(ordered_text
                        || either(RustOperand::Boolean)
                        || either(RustOperand::Double)
                        || either(RustOperand::Single))
                {
                    return Err(unsupported());
                }

                match binary.op {
                    BinOp::Lt(_) => "<",
                    BinOp::Le(_) => "<=",
                    BinOp::Gt(_) => ">",
                    _ => ">=",
                }
            }

            BinOp::Add(_) | BinOp::AddAssign(_) => {
                if composite || !(either(RustOperand::Double) || either(RustOperand::Text)) {
                    return Err(unsupported());
                }

                if matches!(binary.op, BinOp::Add(_)) {
                    "+"
                } else {
                    "+="
                }
            }

            BinOp::Sub(_)
            | BinOp::Mul(_)
            | BinOp::Div(_)
            | BinOp::Rem(_)
            | BinOp::SubAssign(_)
            | BinOp::MulAssign(_)
            | BinOp::DivAssign(_)
            | BinOp::RemAssign(_) => {
                if composite || !either(RustOperand::Double) {
                    return Err(unsupported());
                }

                match binary.op {
                    BinOp::Sub(_) => "-",
                    BinOp::Mul(_) => "*",
                    BinOp::Div(_) => "/",
                    BinOp::Rem(_) => "%",
                    BinOp::SubAssign(_) => "-=",
                    BinOp::MulAssign(_) => "*=",
                    BinOp::DivAssign(_) => "/=",
                    _ => "%=",
                }
            }

            _ => return Err(unsupported()),
        };

        let left = self.expression(&binary.left, indent)?;
        let right = self.expression(&binary.right, indent)?;

        if ordered_text {
            return Ok(format!(
                "(\u{1}rustCompareStrings\u{1}({left}, {right}) {operator} 0)"
            ));
        }

        Ok(format!("({left} {operator} {right})"))
    }

    fn integer_constructor(&mut self, name: &str, value: &str) -> Result<String, Box<dyn Error>> {
        let numeric_type = RustTypeTranspiledIntoTs::from_rust_ident(name)
            .ok_or("integer type has no canonical mapping")?;

        self.numeric_types.insert(numeric_type);

        Ok(format!("\u{1}{name}\u{1}.fromInteger({value})"))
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
            format!("\u{1}f32\u{1}.castFloat({left})")
        } else {
            left
        };

        let right = if right_type.is_none() {
            format!("\u{1}f32\u{1}.castFloat({right})")
        } else {
            right
        };

        let value = format!("\u{1}f32\u{1}.arithmetic({left}, {right}, {operator:?})");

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
                "(\u{1}{name}\u{1}.compare({left}, {right}) {operator} 0)"
            )));
        }

        let operation = match operator {
            "&" | "|" | "^" => "bitwise",
            "<<" | ">>" => "shift",
            _ => "arithmetic",
        };

        let value = format!("\u{1}{name}\u{1}.{operation}({left}, {right}, {operator:?})");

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

    fn unit_value(&self, name: &str) -> Option<String> {
        let items = self.expression_types.items();

        let structure = items.iter().find_map(|item| match item {
            Item::Struct(structure)
                if structure.ident == name && matches!(structure.fields, syn::Fields::Unit) =>
            {
                Some(structure)
            }

            _ => None,
        })?;

        let members = RustTypeMembers::from_items(items, name);

        if !members.methods().is_empty() {
            let reachable = RustReachability::analyse(items);

            if members
                .methods()
                .iter()
                .any(|method| reachable.contains_method(name, method))
            {
                return Some(format!("new \u{1}{name}\u{1}()"));
            }
        }

        if SerdeAttributes::has_serialized_representation(&structure.attrs) {
            Some("null".to_owned())
        } else {
            Some("({})".to_owned())
        }
    }

    fn path(&self, expression: &syn::ExprPath) -> Result<String, Box<dyn Error>> {
        let segments = expression
            .path
            .segments
            .iter()
            .map(|segment| segment.ident.to_string())
            .collect::<Vec<_>>();

        let unresolved = || -> Box<dyn Error> {
            format!("unresolved Rust path: {}", segments.join("::")).into()
        };

        let (last, parents) = segments.split_last().ok_or("empty Rust path expression")?;

        let Some(owner) = parents.last() else {
            if let Some(binding) = self.identifiers.binding(last) {
                return Ok(binding.to_owned());
            }

            if let Some(value) = self.unit_value(last) {
                return Ok(value);
            }

            return Ok(match last.as_str() {
                "self" => "this".to_owned(),
                "None" => "null".to_owned(),
                "Some" | "Ok" | "Err" => last.to_owned(),
                "timeout" => "\u{1}rustTimeout\u{1}".to_owned(),
                "accept_async_with_config" => "\u{1}acceptWebSocketWithConfig\u{1}".to_owned(),
                _ => return Err(unresolved()),
            });
        };

        if self.declares(owner) {
            let name = str::source_name(last);

            let derived = name == "default"
                && self.expression_types.items().iter().any(|item| {
                    matches!(item, Item::Struct(item)
                        if item.ident == owner.as_str()
                            && item.derives_default().unwrap_or(false))
                });

            if !derived && !self.expression_types.has_inherent_method(owner, name) {
                return Err(unresolved());
            }

            return Ok(format!("\u{1}{owner}\u{1}.{name}"));
        }

        let external = matches!(
            segments[0].as_str(),
            "std" | "core" | "tokio" | "tokio_tungstenite" | "tungstenite" | "bytes"
        );

        if segments.len() > 2 && !external {
            return Err(unresolved());
        }

        Ok(match (owner.as_str(), last.as_str()) {
            ("ExitCode", "SUCCESS") => "0",
            ("ExitCode", "FAILURE") => "1",
            ("Ipv4Addr", "LOCALHOST") => "\"127.0.0.1\"",
            ("Ipv6Addr", "LOCALHOST") => "\"::1\"",
            ("SocketAddr", "new") => "\u{1}rustSocketAddrNew\u{1}",
            ("TcpListener", "bind") => "\u{1}NodeTcpListener\u{1}.bind",
            ("WebSocketConfig", "default") => "\u{1}NodeWebSocketConfig\u{1}.default",
            ("Bytes", "from") => "\u{1}bytesFrom\u{1}",
            ("Utf8Bytes", "from") => "\u{1}utf8BytesFrom\u{1}",
            ("time", "timeout") if external => "\u{1}rustTimeout\u{1}",
            ("tokio_tungstenite", "accept_async_with_config") => {
                "\u{1}acceptWebSocketWithConfig\u{1}"
            }
            _ => return Err(unresolved()),
        }
        .to_owned())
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
                Ok("(() => { throw new globalThis.Error(\"Rust panic\"); })()".to_owned())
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

                    let debug = specification == "?";
                    let operand = self.expression_types.operand(&expression);
                    let value = self.expression(&expression, 0)?;

                    fragments.push(match operand {
                        RustOperand::Text if debug => format!("JSON.stringify({value})"),
                        RustOperand::Double if debug => {
                            format!("\u{1}rustDebugFloat\u{1}({value})")
                        }
                        RustOperand::Double => {
                            format!("\u{1}rustDisplayFloat\u{1}({value})")
                        }
                        RustOperand::Single if debug => {
                            format!("\u{1}rustDebugSingle\u{1}({value})")
                        }
                        RustOperand::Single => {
                            format!("\u{1}rustDisplaySingle\u{1}({value})")
                        }
                        RustOperand::UnitEnum { renamed: false } if debug => {
                            format!("String({value})")
                        }
                        RustOperand::UnitEnum { .. } | RustOperand::Composite => {
                            return Err(
                                "formatting this Rust value requires its trait implementation"
                                    .into(),
                            );
                        }
                        RustOperand::Unknown | RustOperand::None => {
                            return Err("cannot determine the type of a formatted value".into());
                        }
                        _ => format!("String({value})"),
                    });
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
                if value.by_ref.is_some() && value.mutability.is_some() {
                    return Err("mutable reference bindings are not supported".into());
                }

                if value.subpat.is_some() {
                    return Err("binding with a subpattern requires dedicated transpilation".into());
                }

                let source = value.ident.to_string();
                Ok(self.identifiers.declare(&source, str::source_name(&source)))
            }

            Pat::Wild(_) => {
                let name = self.identifiers.temporary("unused");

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

    /* A class keeps its field names; a serialized data type uses serde's. */
    fn member_name(&self, receiver: &Expr, name: &str) -> Result<String, Box<dyn Error>> {
        let Some(owner) = self.expression_types.type_name_of(receiver) else {
            return Ok(str::source_name(name).to_owned());
        };

        let items = self.expression_types.items();

        let data = items.iter().find_map(|item| match item {
            Item::Struct(structure)
                if structure.ident == owner.as_str()
                    && SerdeAttributes::has_serialized_representation(&structure.attrs)
                    && RustTypeMembers::from_items(items, &owner)
                        .methods()
                        .is_empty() =>
            {
                Some(structure)
            }

            _ => None,
        });

        let Some(structure) = data else {
            return Ok(items.typescript_field_name(&owner, name));
        };

        let field = structure
            .fields
            .iter()
            .find(|field| field.ident.as_ref().is_some_and(|ident| ident == name))
            .ok_or_else(|| format!("unknown field: {owner}::{name}"))?;

        let attributes = SerdeAttributes::parse(&field.attrs)?;

        if attributes.skipped() {
            return Err(format!("skipped field has no TypeScript value: {owner}::{name}").into());
        }

        attributes
            .serialized_field_name(name, SerdeAttributes::parse(&structure.attrs)?.rename_all())
    }
}
