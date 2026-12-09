#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) enum ReachableItem {
    Function(String),
    Method { owner: String, name: String },
}
