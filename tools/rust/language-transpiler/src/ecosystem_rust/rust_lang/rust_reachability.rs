use std::collections::{BTreeMap, BTreeSet, VecDeque};

use syn::{ImplItem, Item, ItemFn, Visibility};

use crate::ecosystem_rust::rust_lang::dependency_visitor::DependencyVisitor;
use crate::ecosystem_rust::{ImplOwner, ReachableItem};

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

                    if name == "main" || matches!(function.vis, Visibility::Public(_)) {
                        roots.push_back(ReachableItem::Function(name));
                    }
                }

                Item::Impl(item_impl) => {
                    let Some(owner) = item_impl.owner() else {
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

            let Some(body) = item.body(&functions, &methods) else {
                continue;
            };

            let visitor = DependencyVisitor::analyse(body);

            for function in visitor.called_functions() {
                if functions.contains_key(function) {
                    roots.push_back(ReachableItem::Function(function.clone()));
                }
            }

            for method in visitor.called_methods() {
                if let Some(candidates) = methods.get(method) {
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
}
