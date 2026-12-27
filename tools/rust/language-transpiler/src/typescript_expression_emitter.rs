use std::{collections::BTreeSet, error::Error};

use crate::{
    rust_expression_types::RustExpressionTypes,
    rust_type_transpiled_into_ts::RustTypeTranspiledIntoTs,
};

use quote::ToTokens;
use syn::{BinOp, Expr, ExprLit, Lit, Member, Pat, Stmt, UnOp};

pub(crate) struct TypeScriptExpressionEmitter<'a> {
    owner: Option<String>,
    temporary_index: usize,
    expression_types: RustExpressionTypes<'a>,
    numeric_types: BTreeSet<RustTypeTranspiledIntoTs>,
}

impl<'a> TypeScriptExpressionEmitter<'a> {
    pub(crate) fn new(owner: String, items: &'a [syn::Item], signature: &syn::Signature) -> Self {
        Self {
            expression_types: RustExpressionTypes::new(items, owner.clone(), signature),
            owner: Some(owner),
            temporary_index: 0,
            numeric_types: BTreeSet::new(),
        }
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

    fn block_with_tail(
        &mut self,
        block: &syn::Block,
        indent: usize,
        return_tail: bool,
    ) -> Result<String, Box<dyn Error>> {
        let mut output = String::new();

        let bindings = self.expression_types.bindings();
        let statement_count = block.stmts.len();

        for (index, statement) in block.stmts.iter().enumerate() {
            let is_tail = return_tail
                && index + 1 == statement_count
                && matches!(statement, Stmt::Expr(_, None));

            output.push_str(&self.statement(statement, indent, is_tail)?);
        }

        self.expression_types.restore_bindings(bindings);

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
                    let pattern = Self::pattern(&local.pat)?;

                    return Ok(format!("{pad}let {pattern};\n"));
                };

                if let Some((_, diverge)) = &init.diverge {
                    return self.let_else_statement(&local.pat, &init.expr, diverge, indent);
                }

                let pattern = Self::pattern(&local.pat)?;

                let inferred = self.expression_types.infer(&init.expr);

                let value = self.expression(&init.expr, indent)?;

                self.expression_types.bind(&local.pat, inferred);

                Ok(format!("{pad}let {pattern} = {value};\n"))
            }

            Stmt::Expr(Expr::If(expression), _) => self.if_statement(expression, indent, is_tail),

            Stmt::Expr(Expr::Loop(expression), _) => self.loop_statement(expression, indent),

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
                if let Lit::Int(value) = &expression.lit
                    && RustExpressionTypes::integer(value.suffix())
                {
                    return self.integer_constructor(
                        value.suffix(),
                        &if RustExpressionTypes::bigint(value.suffix()) {
                            format!("{}n", value.base10_digits())
                        } else {
                            value.base10_digits().to_owned()
                        },
                    );
                }

                Self::literal(expression)
            }

            Expr::Call(call) => {
                if let Expr::Path(path) = call.func.as_ref() {
                    let mut segments = path.path.segments.iter().rev();

                    let function = segments
                        .next()
                        .map(|segment| segment.ident.to_string());

                    let owner = segments
                        .next()
                        .map(|segment| segment.ident.to_string());

                    if let (Some(function), Some(owner)) = (&function, &owner)
                        && function == "from"
                        && RustExpressionTypes::integer(owner)
                    {
                        if call.args.len() != 1 {
                            return Err("integer conversion requires one argument".into());
                        }

                        let argument = &call.args[0];

                        let source = self
                            .expression_types
                            .infer(argument)
                            .as_ref()
                            .and_then(RustExpressionTypes::type_name)
                            .ok_or("cannot resolve integer conversion source type")?;

                        if !RustExpressionTypes::lossless_integer_conversion(
                            &source,
                            owner,
                        ) {
                            return Err(format!(
                                "unsupported integer conversion: {source} to {owner}"
                            ).into());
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

                let callee =
                    self.expression(
                        &call.func,
                        indent,
                    )?;

                let wraps_value = matches!(
                    callee.as_str(),
                    "Some" | "Ok" | "Err"
                );

                let arguments =
                    call.args
                        .iter()
                        .map(|argument| {
                            if wraps_value {
                                self.expression(
                                    argument,
                                    indent,
                                )
                            } else {
                                self.argument(
                                    argument,
                                    indent,
                                )
                            }
                        })
                        .collect::<Result<
                            Vec<_>,
                            _,
                        >>()?;

                match callee.as_str() {
                    "Some" => {
                        if arguments.len()
                            != 1
                        {
                            return Err(
                                "Some requires one argument"
                                    .into(),
                            );
                        }

                        Ok(
                            arguments[0]
                                .clone(),
                        )
                    }

                    "Ok" => {
                        if arguments.len()
                            != 1
                        {
                            return Err(
                                "Ok requires one argument"
                                    .into(),
                            );
                        }

                        Ok(format!(
                            "{{ Ok: {} }}",
                            arguments[0],
                        ))
                    }

                    "Err" => {
                        if arguments.len()
                            != 1
                        {
                            return Err(
                                "Err requires one argument"
                                    .into(),
                            );
                        }

                        Ok(format!(
                            "{{ Err: {} }}",
                            arguments[0],
                        ))
                    }

                    _ => Ok(format!(
                        "{callee}({})",
                        arguments.join(", "),
                    )),
                }
            }

            Expr::MethodCall(call) => {
                let receiver_type = self.expression_types.infer(&call.receiver);

                let receiver_kind = receiver_type
                    .as_ref()
                    .and_then(RustExpressionTypes::type_name);

                let receiver =
                    self.expression(
                        &call.receiver,
                        indent,
                    )?;

                let arguments =
                    call.args
                        .iter()
                        .map(|argument| {
                            self.argument(
                                argument,
                                indent,
                            )
                        })
                        .collect::<Result<
                            Vec<_>,
                            _,
                        >>()?;

                let method =
                    call.method.to_string();

                match method.as_str() {
                    "iter" | "iter_mut"
                        if receiver_kind.as_deref() == Some("Vec") =>
                    {
                        if !arguments.is_empty() {
                            return Err("Vec iteration takes no arguments".into());
                        }

                        if method == "iter_mut" {
                            let element = receiver_type
                                .as_ref()
                                .and_then(|ty| {
                                    RustExpressionTypes::type_argument(ty, 0)
                                })
                                .ok_or("cannot resolve mutable iterator element")?;

                            if !self.expression_types.is_named_structure(&element) {
                                return Err(
                                    "mutable iteration requires object-backed Rust elements"
                                        .into(),
                                );
                            }
                        }

                        Ok(format!("rustIter({receiver})"))
                    }

                    "find" | "filter"
                        if receiver_kind.as_deref() == Some("RustIterator") =>
                    {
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

                    "collect"
                        if receiver_kind.as_deref() == Some("RustIterator") =>
                    {
                        if !arguments.is_empty() {
                            return Err("iterator collect takes no arguments".into());
                        }

                        if let Some(generics) = &call.turbofish {
                            let supported = generics.args.len() == 1
                                && matches!(
                                    generics.args.first(),
                                    Some(syn::GenericArgument::Type(ty))
                                        if RustExpressionTypes::type_name(ty)
                                            .as_deref() == Some("Vec")
                                );

                            if !supported {
                                return Err(
                                    "only Vec collection is currently supported".into(),
                                );
                            }
                        }

                        Ok(format!("rustCollect({receiver})"))
                    }

                    "ok_or"
                        if receiver_kind.as_deref() == Some("Option") =>
                    {
                        if arguments.len() != 1 {
                            return Err("Option::ok_or requires one error".into());
                        }

                        Ok(format!("rustOkOr({receiver}, {})", arguments[0]))
                    }

                    "map"
                        if receiver_kind.as_deref() == Some("Option") =>
                    {
                        if arguments.len() != 1 {
                            return Err("Option::map requires one mapper".into());
                        }

                        Ok(format!("rustOptionMap({receiver}, {})", arguments[0]))
                    }

                    "unwrap"
                        if receiver_kind.as_deref() == Some("Option") =>
                    {
                        Ok(format!("rustOptionUnwrap({receiver})"))
                    }

                    "unwrap_or"
                        if receiver_kind.as_deref() == Some("Option") =>
                    {
                        if arguments.len() != 1 {
                            return Err("Option::unwrap_or requires one value".into());
                        }

                        Ok(format!(
                            "rustOptionUnwrapOr({receiver}, {})",
                            arguments[0],
                        ))
                    }

                    "map_err" | "map" => {
                        if arguments.len() != 1 {
                            return Err(format!(
                                "Rust {method} requires exactly one mapper"
                            )
                            .into());
                        }

                        let helper =
                            if method == "map_err" {
                                "rustMapErr"
                            } else {
                                "rustMap"
                            };

                        Ok(format!(
                            "{helper}({receiver}, {})",
                            arguments[0],
                        ))
                    }

                    "unwrap" => Ok(format!(
                        "rustUnwrap({receiver})"
                    )),

                    "unwrap_or" => {
                        if arguments.len() != 1 {
                            return Err(
                                "Rust unwrap_or requires one fallback"
                                    .into(),
                            );
                        }

                        Ok(format!(
                            "rustUnwrapOr({receiver}, {})",
                            arguments[0],
                        ))
                    }

                    "as_bytes" => Ok(format!(
                        "new TextEncoder().encode({receiver})"
                    )),

                    "to_vec" => Ok(format!(
                        "rustToVec({receiver})"
                    )),

                    "ip" => Ok(format!(
                        "rustSocketAddrIp({receiver})"
                    )),

                    "is_loopback" => Ok(format!(
                        "rustIpIsLoopback({receiver})"
                    )),

                    "len" => Ok(format!(
                        "rustLen({receiver})"
                    )),

                    "is_empty" => Ok(format!(
                        "({receiver}.length === 0)"
                    )),

                    "is_some" => Ok(format!(
                        "({receiver} !== null)"
                    )),

                    "is_none" => Ok(format!(
                        "({receiver} === null)"
                    )),

                    "to_string"
                    | "to_owned" => {
                        Ok(format!(
                            "String({receiver})"
                        ))
                    }

                    _ => Ok(format!(
                        "{receiver}.{}({})",
                        Self::identifier(
                            &method,
                        ),
                        arguments.join(", "),
                    )),
                }
            }

            Expr::Await(awaited) => {
                Ok(format!(
                    "await {}",
                    self.expression(
                        &awaited.base,
                        indent,
                    )?,
                ))
            }

            Expr::Try(tried) => {
                Ok(format!(
                    "__rust_result.take({})",
                    self.expression(
                        &tried.expr,
                        indent,
                    )?,
                ))
            }

            Expr::Field(field) => {
                let base =
                    self.expression(
                        &field.base,
                        indent,
                    )?;

                match &field.member {
                    Member::Named(name) => {
                        /*
                         * Rust field names are part of the projected
                         * data shape. Do not silently camelCase them.
                         */
                        Ok(format!(
                            "{base}.{}",
                            name,
                        ))
                    }

                    Member::Unnamed(index) => {
                        Ok(format!(
                            "{base}[{}]",
                            index.index,
                        ))
                    }
                }
            },

            Expr::Binary(binary) => {
                if let Some(value) = self.integer_binary(binary, indent)? {
                    return Ok(value);
                }

                let operator =
                    match binary.op {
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
                    self.expression(
                        &binary.left,
                        indent,
                    )?,
                    self.expression(
                        &binary.right,
                        indent,
                    )?,
                ))
            }

            Expr::Unary(unary) => {
                let operator =
                    match unary.op {
                        UnOp::Deref(_) => "",
                        UnOp::Not(_) => "!",
                        UnOp::Neg(_) => "-",
                        _ => {
                            return Err(
                                "unsupported reachable unary operator"
                                    .into(),
                            );
                        }
                    };

                Ok(format!(
                    "{operator}{}",
                    self.expression(
                        &unary.expr,
                        indent,
                    )?,
                ))
            }

            Expr::Paren(value) => {
                Ok(format!(
                    "({})",
                    self.expression(
                        &value.expr,
                        indent,
                    )?,
                ))
            }

            Expr::Group(value) => {
                self.expression(
                    &value.expr,
                    indent,
                )
            }

            Expr::Reference(value) => {
                self.expression(
                    &value.expr,
                    indent,
                )
            }

            Expr::Assign(value) => {
                Ok(format!(
                    "{} = {}",
                    self.expression(
                        &value.left,
                        indent,
                    )?,
                    self.expression(
                        &value.right,
                        indent,
                    )?,
                ))
            }

            Expr::Return(value) => {
                if let Some(value) =
                    &value.expr
                {
                    Ok(format!(
                        "return {}",
                        self.expression(
                            value,
                            indent,
                        )?,
                    ))
                } else {
                    Ok(
                        "return".to_owned(),
                    )
                }
            }

            Expr::Break(value) => {
                if let Some(value) =
                    &value.expr
                {
                    Ok(format!(
                        "break {}",
                        self.expression(
                            value,
                            indent,
                        )?,
                    ))
                } else {
                    Ok(
                        "break".to_owned(),
                    )
                }
            }

            Expr::Continue(_) => {
                Ok("continue".to_owned())
            }

            Expr::Tuple(tuple) => {
                if tuple.elems.is_empty() {
                    return Ok("null".to_owned());
                }

                let values =
                    tuple.elems
                        .iter()
                        .map(|value| {
                            self.expression(
                                value,
                                indent,
                            )
                        })
                        .collect::<Result<
                            Vec<_>,
                            _,
                        >>()?;

                Ok(format!(
                    "[{}]",
                    values.join(", "),
                ))
            }

            Expr::Array(array) => {
                let values =
                    array.elems
                        .iter()
                        .map(|value| {
                            self.expression(
                                value,
                                indent,
                            )
                        })
                        .collect::<Result<
                            Vec<_>,
                            _,
                        >>()?;

                Ok(format!(
                    "[{}]",
                    values.join(", "),
                ))
            }

            Expr::Index(index) => {
                Ok(format!(
                    "{}[{}]",
                    self.expression(
                        &index.expr,
                        indent,
                    )?,
                    self.expression(
                        &index.index,
                        indent,
                    )?,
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
                    .map(|segment| {
                        segment.ident.to_string()
                    })
                    .collect::<Vec<_>>();

                let last =
                    segments
                        .last()
                        .ok_or(
                            "Rust struct expression has no type",
                        )?
                        .clone();

                let fields = structure
                    .fields
                    .iter()
                    .map(|field| {
                        let name =
                            match &field.member {
                                Member::Named(name) => {
                                    name.to_string()
                                }

                                Member::Unnamed(index) => {
                                    index.index.to_string()
                                }
                            };

                        let value =
                            self.expression(
                                &field.expr,
                                indent,
                            )?;

                        Ok(format!(
                            "{name}: {value}"
                        ))
                    })
                    .collect::<Result<
                        Vec<_>,
                        Box<dyn Error>,
                    >>()?;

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
                        .map(|segment| {
                            segment != "Self"
                        })
                        .unwrap_or(false)
                {
                    return Ok(format!(
                        "{{ {last}: {{ {} }} }}",
                        fields.join(", "),
                    ));
                }

                let typescript_type =
                    if last == "Self" {
                        self.owner
                            .clone()
                            .ok_or(
                                "Self struct expression used outside impl",
                            )?
                    } else {
                        last
                    };

                Ok(format!(
                    "new {typescript_type}({{ {} }})",
                    fields.join(", "),
                ))
            },


            Expr::If(_) => Err(


                "reachable value-producing Rust if expression requires dedicated value-flow transpilation"


                    .into(),


            ),



            Expr::Closure(closure) => {
                let parameters =
                    closure.inputs
                        .iter()
                        .enumerate()
                        .map(|(index, pattern)| {
                            if matches!(pattern, Pat::Wild(_)) {
                                Ok(format!("_unused{index}"))
                            } else {
                                Self::pattern(pattern)
                            }
                        })
                        .collect::<Result<
                            Vec<_>,
                            _,
                        >>()?;

                let body =
                    self.expression(
                        &closure.body,
                        indent,
                    )?;

                if body.contains("__rust_result.take(") {
                    return Err(
                        "question-mark propagation inside closures is not supported yet"
                            .into(),
                    );
                }

                Ok(format!(
                    "({}) => ({body})",
                    parameters.join(", "),
                ))
            }

            Expr::Cast(_) => Err(
                "reachable Rust cast requires a semantic conversion rule".into(),
            ),

            Expr::Block(block) => {
                let body =
                    self.block(
                        &block.block,
                        indent + 2,
                    )?;

                Ok(format!(
                    "(() => {{\n{}{}}})()",
                    body,
                    " ".repeat(indent),
                ))
            }

            Expr::Macro(value) => {
                self.macro_expression(
                    &value.mac,
                )
            }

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
        if matches!(expression.cond.as_ref(), Expr::Let(_)) {
            return Err("reachable if-let requires dedicated pattern transpilation".into());
        }

        let pad = " ".repeat(indent);

        let condition = self.expression(&expression.cond, indent)?;

        let then_body = self.block_with_tail(&expression.then_branch, indent + 2, return_tail)?;

        let mut output = format!("{pad}if ({condition}) {{\n");

        output.push_str(&then_body);

        output.push_str(&format!("{pad}}}"));

        if let Some((_, alternate)) = &expression.else_branch {
            match alternate.as_ref() {
                Expr::If(alternate_if) => {
                    let nested = self.if_statement(alternate_if, indent, return_tail)?;

                    let nested = nested.strip_prefix(&pad).unwrap_or(&nested);

                    output.push_str(" else ");

                    output.push_str(nested);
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

        let value_expression = self.expression(value, indent)?;

        let temporary = self.temporary("let_else");

        let diverge_expression = match diverge {
            Expr::Block(block) => self.block_with_tail(&block.block, indent + 2, false)?,

            expression => {
                format!(
                    "{}{};\n",
                    " ".repeat(indent + 2,),
                    self.expression(expression, indent + 2,)?,
                )
            }
        };

        match pattern {
            Pat::TupleStruct(tuple) => {
                let variant = tuple
                    .path
                    .segments
                    .last()
                    .ok_or("let-else tuple variant has no name")?
                    .ident
                    .to_string();

                if tuple.elems.len() != 1 {
                    return Err(
                        "let-else tuple variants with more than one field are not supported yet"
                            .into(),
                    );
                }

                let binding = Self::pattern(tuple.elems.first().expect("one pattern"))?;

                if variant == "Some" {
                    return Ok(format!(
                        "{pad}const {temporary} = {value_expression};\n\
                         {pad}if ({temporary} === null) {{\n\
                         {diverge_expression}\
                         {pad}}}\n\
                         {pad}const {binding} = {temporary};\n"
                    ));
                }

                Ok(format!(
                    "{pad}const {temporary} = {value_expression};\n\
                     {pad}if (typeof {temporary} !== \"object\" || {temporary} === null || {variant:?} in {temporary} === false) {{\n\
                     {diverge_expression}\
                     {pad}}}\n\
                     {pad}const {binding} = ({temporary} as Record<string, unknown>)[{variant:?}];\n"
                ))
            }

            _ => Err(format!(
                "unsupported reachable let-else pattern: {}",
                quote::ToTokens::to_token_stream(pattern,),
            )
            .into()),
        }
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

        let mut first = true;

        for arm in &expression.arms {
            let (condition, bindings, wildcard) =
                self.match_pattern(&arm.pat, &temporary, indent)?;

            if wildcard {
                output.push_str(&format!("{pad}else {{\n"));
            } else if first {
                output.push_str(&format!("{pad}if ({condition}) {{\n"));
            } else {
                output.push_str(&format!("{pad}else if ({condition}) {{\n"));
            }

            for binding in bindings {
                output.push_str(&format!("{}{binding}\n", " ".repeat(indent + 2,),));
            }

            match arm.body.as_ref() {
                Expr::Block(block) => {
                    output.push_str(&self.block_with_tail(
                        &block.block,
                        indent + 2,
                        return_tail,
                    )?);
                }

                body => {
                    let body = self.expression(body, indent + 2)?;

                    if return_tail {
                        output.push_str(&format!("{}return {body};\n", " ".repeat(indent + 2,),));
                    } else {
                        output.push_str(&format!("{}{body};\n", " ".repeat(indent + 2,),));
                    }
                }
            }

            output.push_str(&format!("{pad}}}\n"));

            first = false;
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
                    let binding = Self::pattern(field)?;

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

        if RustExpressionTypes::bigint(name) {
            Ok(format!("{name}(BigInt({value}))"))
        } else {
            Ok(format!("{name}(Number({value}))"))
        }
    }

    fn integer_operand(
        &mut self,
        expression: &Expr,
        indent: usize,
    ) -> Result<String, Box<dyn Error>> {
        if let Expr::Lit(literal) = expression
            && let Lit::Int(value) = &literal.lit
            && value.suffix().is_empty()
        {
            return Ok(format!("{}n", value.base10_digits()));
        }

        let value = self.expression(expression, indent)?;

        Ok(format!("BigInt({value})"))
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
            .and_then(RustExpressionTypes::type_name);

        let right_type = self
            .expression_types
            .infer(&binary.right)
            .as_ref()
            .and_then(RustExpressionTypes::type_name);

        let Some(name) = left_type.as_ref().or(right_type.as_ref()) else {
            return Ok(None);
        };

        if !RustExpressionTypes::integer(name) {
            return Ok(None);
        }

        let (operator, assignment, comparison) = match binary.op {
            BinOp::Add(_) => ("+", false, false),
            BinOp::Sub(_) => ("-", false, false),
            BinOp::Mul(_) => ("*", false, false),
            BinOp::Div(_) => ("/", false, false),
            BinOp::Rem(_) => ("%", false, false),

            BinOp::AddAssign(_) => ("+", true, false),
            BinOp::SubAssign(_) => ("-", true, false),
            BinOp::MulAssign(_) => ("*", true, false),
            BinOp::DivAssign(_) => ("/", true, false),
            BinOp::RemAssign(_) => ("%", true, false),

            BinOp::Eq(_) => ("===", false, true),
            BinOp::Ne(_) => ("!==", false, true),
            BinOp::Lt(_) => ("<", false, true),
            BinOp::Le(_) => ("<=", false, true),
            BinOp::Gt(_) => (">", false, true),
            BinOp::Ge(_) => (">=", false, true),

            _ => return Ok(None),
        };

        if let (Some(left), Some(right)) = (&left_type, &right_type)
            && left != right
        {
            return Err("integer expression requires matching operand types".into());
        }

        let left = self.integer_operand(&binary.left, indent)?;
        let right = self.integer_operand(&binary.right, indent)?;

        let operation = format!("{left} {operator} {right}");

        if comparison {
            return Ok(Some(format!("({operation})")));
        }

        let value = self.integer_constructor(name, &operation)?;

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

            return Ok(Some(format!("({target} = {value})")));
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

            return Ok(format!("{owner}.{}", Self::identifier(&segments[1],),));
        }

        match segments.join("::").as_str() {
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
            .map(|segment| Self::identifier(segment))
            .collect::<Vec<_>>()
            .join("."))
    }

    fn literal(expression: &ExprLit) -> Result<String, Box<dyn Error>> {
        match &expression.lit {
            Lit::Str(value) => Ok(format!("{:?}", value.value(),)),

            Lit::Char(value) => Ok(format!("{:?}", value.value().to_string(),)),

            Lit::Byte(value) => Ok(value.value().to_string()),

            Lit::Int(value) => Ok(value.base10_digits().to_owned()),

            Lit::Float(value) => Ok(value.base10_digits().to_owned()),

            Lit::Bool(value) => Ok(value.value.to_string()),

            other => Err(format!(
                "unsupported reachable Rust literal: {}",
                other.to_token_stream(),
            )
            .into()),
        }
    }

    fn macro_expression(&self, mac: &syn::Macro) -> Result<String, Box<dyn Error>> {
        let name = mac
            .path
            .segments
            .last()
            .ok_or("macro path is empty")?
            .ident
            .to_string();

        match name.as_str() {
            "panic" | "todo" | "unreachable" => {
                Ok("(() => { throw new Error(\"Rust panic\"); })()".to_owned())
            }

            _ => Err(format!("unsupported reachable Rust macro: {name}!").into()),
        }
    }

    fn pattern(pattern: &Pat) -> Result<String, Box<dyn Error>> {
        match pattern {
            Pat::Ident(value) => Ok(value.ident.to_string()),

            Pat::Wild(_) => Ok("_".to_owned()),

            Pat::Reference(value) => Self::pattern(&value.pat),

            Pat::Type(value) => Self::pattern(&value.pat),

            Pat::Tuple(value) => {
                let members = value
                    .elems
                    .iter()
                    .map(Self::pattern)
                    .collect::<Result<Vec<_>, _>>()?;

                Ok(format!("[{}]", members.join(", "),))
            }

            other => Err(format!(
                "unsupported reachable Rust binding pattern: {}",
                other.to_token_stream(),
            )
            .into()),
        }
    }

    fn identifier(value: &str) -> String {
        let mut output = String::new();

        let mut uppercase = false;

        for character in value.chars() {
            if character == '_' {
                uppercase = true;
                continue;
            }

            if uppercase {
                output.extend(character.to_uppercase());

                uppercase = false;
            } else {
                output.push(character);
            }
        }

        output
    }
}
