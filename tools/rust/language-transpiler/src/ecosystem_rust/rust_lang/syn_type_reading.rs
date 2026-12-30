use syn::{GenericArgument, PathArguments, Type};

pub(crate) trait SynTypeReading {
    fn type_name(&self) -> Option<String>;

    fn type_argument(&self, index: usize) -> Option<Type>;
}

impl SynTypeReading for Type {
    fn type_name(&self) -> Option<String> {
        match self {
            Type::Reference(reference) => reference.elem.type_name(),

            Type::Paren(parenthesized) => parenthesized.elem.type_name(),

            Type::Group(group) => group.elem.type_name(),

            Type::Path(path) => path
                .path
                .segments
                .last()
                .map(|segment| segment.ident.to_string()),

            _ => None,
        }
    }

    fn type_argument(&self, index: usize) -> Option<Type> {
        match self {
            Type::Reference(reference) => reference.elem.type_argument(index),

            Type::Paren(parenthesized) => parenthesized.elem.type_argument(index),

            Type::Group(group) => group.elem.type_argument(index),

            Type::Slice(slice) => (index == 0).then(|| slice.elem.as_ref().clone()),

            Type::Array(array) => (index == 0).then(|| array.elem.as_ref().clone()),

            Type::Path(path) => {
                let segment = path.path.segments.last()?;

                let PathArguments::AngleBracketed(arguments) = &segment.arguments else {
                    return None;
                };

                arguments
                    .args
                    .iter()
                    .filter_map(|argument| match argument {
                        GenericArgument::Type(ty) => Some(ty.clone()),
                        _ => None,
                    })
                    .nth(index)
            }

            _ => None,
        }
    }
}
