use std::error::Error;

use syn::ItemStruct;

pub(crate) trait DerivedDefault {
    fn derives_default(&self) -> Result<bool, Box<dyn Error>>;
}

impl DerivedDefault for ItemStruct {
    fn derives_default(&self) -> Result<bool, Box<dyn Error>> {
        for attribute in &self.attrs {
            if attribute.path().is_ident("derive") {
                let derivatives = attribute.parse_args_with(
                    syn::punctuated::Punctuated::<syn::Path, syn::Token![,]>::parse_terminated,
                )?;

                if derivatives.iter().any(|path| path.is_ident("Default")) {
                    return Ok(true);
                }
            }
        }

        Ok(false)
    }
}
