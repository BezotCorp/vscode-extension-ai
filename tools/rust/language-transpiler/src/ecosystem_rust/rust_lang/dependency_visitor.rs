use std::collections::BTreeSet;

use syn::{Block, Expr, ExprCall, ExprMethodCall, visit::Visit};

#[derive(Default)]
pub(crate) struct DependencyVisitor {
    called_functions: BTreeSet<String>,
    called_methods: BTreeSet<String>,
}

impl<'ast> Visit<'ast> for DependencyVisitor {
    fn visit_expr_call(&mut self, expression: &'ast ExprCall) {
        if let Expr::Path(path) = expression.func.as_ref() {
            let segments = path
                .path
                .segments
                .iter()
                .map(|segment| segment.ident.to_string())
                .collect::<Vec<_>>();

            if let Some(name) = segments.last() {
                self.called_functions.insert(name.clone());

                /*
                 * Foo::bar(...)
                 *
                 * Conservatively treat bar as a potentially
                 * reachable associated method as well.
                 *
                 * Over-inclusion is safe here; omission is not.
                 */
                if segments.len() >= 2 {
                    self.called_methods.insert(name.clone());
                }
            }
        }

        syn::visit::visit_expr_call(self, expression);
    }

    fn visit_expr_method_call(&mut self, expression: &'ast ExprMethodCall) {
        self.called_methods.insert(expression.method.to_string());

        syn::visit::visit_expr_method_call(self, expression);
    }
}

impl DependencyVisitor {
    pub(crate) fn analyse(block: &Block) -> Self {
        let mut visitor = Self::default();

        visitor.visit_block(block);

        visitor
    }

    pub(crate) fn called_functions(&self) -> &BTreeSet<String> {
        &self.called_functions
    }

    pub(crate) fn called_methods(&self) -> &BTreeSet<String> {
        &self.called_methods
    }
}
