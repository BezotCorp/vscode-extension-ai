pub(crate) trait RustIdentifier {
    fn source_name(&self) -> &str;
}

impl RustIdentifier for str {
    fn source_name(&self) -> &str {
        self.strip_prefix("r#").unwrap_or(self)
    }
}
