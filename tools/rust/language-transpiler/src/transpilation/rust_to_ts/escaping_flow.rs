use syn::{Expr, visit::Visit};

pub(crate) struct EscapingFlow {
    found: bool,
}

impl<'ast> Visit<'ast> for EscapingFlow {
    fn visit_expr(&mut self, expression: &'ast Expr) {
        match expression {
            Expr::Return(_) | Expr::Break(_) | Expr::Continue(_) => self.found = true,
            Expr::Closure(_) => {}
            _ => syn::visit::visit_expr(self, expression),
        }
    }
}

impl EscapingFlow {
    pub(crate) fn contains(expression: &Expr) -> bool {
        let mut visitor = Self { found: false };

        visitor.visit_expr(expression);

        visitor.found
    }
}
