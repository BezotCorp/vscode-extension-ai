use std::collections::{BTreeMap, BTreeSet, VecDeque};

use syn::{
    Expr, ExprCall, ExprMethodCall, ImplItem, Item, ItemFn, ItemImpl, Visibility, visit::Visit,
};

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) enum ReachableItem {
    Function(String),
    Method { owner: String, name: String },
}

pub(crate) struct RustReachability {
    reachable: BTreeSet<ReachableItem>,
}

impl RustReachability {
    pub(crate) fn analyse(items: &[Item]) -> Self {
        let mut functions = BTreeMap::<String, &ItemFn>::new();

        let mut methods = BTreeMap::<String, Vec<(String, &syn::ImplItemFn)>>::new();

        let mut roots = VecDeque::new();

        for item in items {
            match item {
                Item::Fn(function) => {
                    let name = function.sig.ident.to_string();

                    functions.insert(name.clone(), function);

                    if matches!(function.vis, Visibility::Public(_)) {
                        roots.push_back(ReachableItem::Function(name));
                    }
                }

                Item::Impl(item_impl) => {
                    let Some(owner) = Self::impl_owner(item_impl) else {
                        continue;
                    };

                    for item in &item_impl.items {
                        let ImplItem::Fn(method) = item else {
                            continue;
                        };

                        let name = method.sig.ident.to_string();

                        methods
                            .entry(name.clone())
                            .or_default()
                            .push((owner.clone(), method));

                        if matches!(method.vis, Visibility::Public(_)) {
                            roots.push_back(ReachableItem::Method {
                                owner: owner.clone(),
                                name,
                            });
                        }
                    }
                }

                _ => {}
            }
        }

        let mut reachable = BTreeSet::new();

        while let Some(item) = roots.pop_front() {
            if !reachable.insert(item.clone()) {
                continue;
            }

            let body = match &item {
                ReachableItem::Function(name) => {
                    functions.get(name).map(|function| function.block.as_ref())
                }

                ReachableItem::Method { owner, name } => methods.get(name).and_then(|candidates| {
                    candidates.iter().find_map(|(candidate_owner, method)| {
                        (candidate_owner == owner).then_some(&method.block)
                    })
                }),
            };

            let Some(body) = body else {
                continue;
            };

            let mut visitor = DependencyVisitor::default();

            visitor.visit_block(body);

            for function in visitor.called_functions {
                if functions.contains_key(&function) {
                    roots.push_back(ReachableItem::Function(function));
                }
            }

            for method in visitor.called_methods {
                if let Some(candidates) = methods.get(&method) {
                    for (owner, _) in candidates {
                        roots.push_back(ReachableItem::Method {
                            owner: owner.clone(),
                            name: method.clone(),
                        });
                    }
                }
            }
        }

        Self { reachable }
    }

    pub(crate) fn contains_function(&self, name: &str) -> bool {
        self.reachable
            .contains(&ReachableItem::Function(name.to_owned()))
    }

    pub(crate) fn contains_method(&self, owner: &str, name: &str) -> bool {
        self.reachable.contains(&ReachableItem::Method {
            owner: owner.to_owned(),
            name: name.to_owned(),
        })
    }

    fn impl_owner(item_impl: &ItemImpl) -> Option<String> {
        let syn::Type::Path(path) = item_impl.self_ty.as_ref() else {
            return None;
        };

        path.path
            .segments
            .last()
            .map(|segment| segment.ident.to_string())
    }
}

#[derive(Default)]
struct DependencyVisitor {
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
