use syn::{Attribute, Item};

pub(crate) trait ItemAttributes {
    fn attributes_mut(&mut self) -> Option<&mut Vec<Attribute>>;
}

impl ItemAttributes for Item {
    fn attributes_mut(&mut self) -> Option<&mut Vec<Attribute>> {
        match self {
            Item::Const(item) => Some(&mut item.attrs),
            Item::Enum(item) => Some(&mut item.attrs),
            Item::ExternCrate(item) => Some(&mut item.attrs),
            Item::Fn(item) => Some(&mut item.attrs),
            Item::ForeignMod(item) => Some(&mut item.attrs),
            Item::Impl(item) => Some(&mut item.attrs),
            Item::Macro(item) => Some(&mut item.attrs),
            Item::Mod(item) => Some(&mut item.attrs),
            Item::Static(item) => Some(&mut item.attrs),
            Item::Struct(item) => Some(&mut item.attrs),
            Item::Trait(item) => Some(&mut item.attrs),
            Item::TraitAlias(item) => Some(&mut item.attrs),
            Item::Type(item) => Some(&mut item.attrs),
            Item::Union(item) => Some(&mut item.attrs),
            Item::Use(item) => Some(&mut item.attrs),
            _ => None,
        }
    }
}
