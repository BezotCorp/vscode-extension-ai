use syn::ItemImpl;

pub(crate) trait ImplOwner {
    fn owner(&self) -> Option<String>;
}

impl ImplOwner for ItemImpl {
    fn owner(&self) -> Option<String> {
        let syn::Type::Path(path) = self.self_ty.as_ref() else {
            return None;
        };

        path.path
            .segments
            .last()
            .map(|segment| segment.ident.to_string())
    }
}
