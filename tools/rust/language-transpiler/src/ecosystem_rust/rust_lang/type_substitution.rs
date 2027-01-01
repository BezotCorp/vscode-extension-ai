use std::collections::BTreeMap;

use syn::{
    Type,
    visit_mut::{self, VisitMut},
};

/* Replaces the parameters of a generic alias by the arguments it is given. */
pub(crate) struct TypeSubstitution {
    arguments: BTreeMap<String, Type>,
}

impl TypeSubstitution {
    pub(crate) fn new(arguments: BTreeMap<String, Type>) -> Self {
        Self { arguments }
    }
}

impl VisitMut for TypeSubstitution {
    fn visit_type_mut(&mut self, ty: &mut Type) {
        if let Type::Path(path) = ty
            && let Some(name) = path.path.get_ident()
            && let Some(argument) = self.arguments.get(&name.to_string())
        {
            *ty = argument.clone();

            return;
        }

        visit_mut::visit_type_mut(self, ty);
    }
}
