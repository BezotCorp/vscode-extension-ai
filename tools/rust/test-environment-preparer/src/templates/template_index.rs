use std::{collections::HashSet, error::Error, fs, path::Path};

use crate::templates::template::Template;

pub(crate) struct TemplateIndex {
    templates: Vec<Template>,
}

impl TemplateIndex {
    pub(crate) fn load(root: &Path) -> Result<Self, Box<dyn Error>> {
        let content = fs::read_to_string(root.join("index.json"))?;

        let templates: Vec<Template> = serde_json::from_str(&content)?;

        let mut identifiers = HashSet::new();
        let mut routes = HashSet::new();

        for template in &templates {
            template.validate(root)?;

            if !identifiers.insert(template.id()) {
                return Err(format!("duplicate template identifier: {}", template.id(),).into());
            }

            if !routes.insert(template.arguments()) {
                return Err(format!(
                    "duplicate template route: {}",
                    template.arguments().join(" "),
                )
                .into());
            }
        }

        Ok(Self { templates })
    }

    pub(crate) fn select(&self, arguments: &[String]) -> Result<&Template, Box<dyn Error>> {
        self.templates
            .iter()
            .find(|template| template.arguments() == arguments)
            .ok_or_else(|| {
                let routes = self
                    .templates
                    .iter()
                    .map(|template| template.arguments().join(" "))
                    .collect::<Vec<_>>()
                    .join("\n");

                format!(
                    "unknown template route: {}\nAvailable routes:\n{routes}",
                    arguments.join(" "),
                )
                .into()
            })
    }
}
