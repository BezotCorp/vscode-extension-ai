use std::fs;
use std::path::Path;

use semver::Version;

use crate::release_unit_kind::ReleaseUnitKind;
use crate::{Result, invalid};

pub(crate) fn identity(kind: ReleaseUnitKind, content: &str) -> Result<Option<(String, Version)>> {
    match kind {
        ReleaseUnitKind::Cargo => cargo_identity(content),
        ReleaseUnitKind::Npm => npm_identity(content),
    }
}

pub(crate) fn version(kind: ReleaseUnitKind, content: &str) -> Result<Option<Version>> {
    Ok(identity(kind, content)?.map(|(_, version)| version))
}

pub(crate) fn update_version(
    path: &Path,
    kind: ReleaseUnitKind,
    current: &Version,
    next: &Version,
) -> Result<()> {
    let content = fs::read_to_string(path)?;

    let updated = match kind {
        ReleaseUnitKind::Cargo => update_cargo_version(&content, current, next)?,
        ReleaseUnitKind::Npm => update_npm_version(&content, current, next)?,
    };

    if content == updated {
        return Err(invalid(format!("Version was not updated in {}", path.display(),)).into());
    }

    fs::write(path, updated)?;

    Ok(())
}

fn cargo_identity(content: &str) -> Result<Option<(String, Version)>> {
    let document: toml::Value = toml::from_str(content)?;

    let Some(package) = document.get("package").and_then(toml::Value::as_table) else {
        return Ok(None);
    };

    let Some(name) = package.get("name").and_then(toml::Value::as_str) else {
        return Ok(None);
    };

    let Some(version) = package.get("version").and_then(toml::Value::as_str) else {
        return Ok(None);
    };

    Ok(Some((
        name.to_owned(),
        Version::parse(version)
            .map_err(|error| invalid(format!("Invalid Cargo version {version:?}: {error}",)))?,
    )))
}

fn npm_identity(content: &str) -> Result<Option<(String, Version)>> {
    let document: serde_json::Value = serde_json::from_str(content)?;

    let Some(name) = document.get("name").and_then(serde_json::Value::as_str) else {
        return Ok(None);
    };

    let Some(version) = document.get("version").and_then(serde_json::Value::as_str) else {
        return Ok(None);
    };

    Ok(Some((
        name.to_owned(),
        Version::parse(version)
            .map_err(|error| invalid(format!("Invalid package version {version:?}: {error}",)))?,
    )))
}

fn update_cargo_version(content: &str, current: &Version, next: &Version) -> Result<String> {
    let mut result = String::with_capacity(content.len());
    let mut in_package = false;
    let mut updated = false;

    for line in content.split_inclusive('\n') {
        let trimmed = line.trim();

        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            in_package = trimmed == "[package]";
        }

        if in_package
            && !updated
            && trimmed.starts_with("version")
            && trimmed
                .split_once('=')
                .is_some_and(|(_, value)| value.trim().trim_matches('"') == current.to_string())
        {
            let indentation = &line[..line.len() - line.trim_start().len()];

            let newline = if line.ends_with('\n') { "\n" } else { "" };

            result.push_str(indentation);
            result.push_str("version = \"");
            result.push_str(&next.to_string());
            result.push('"');
            result.push_str(newline);

            updated = true;
        } else {
            result.push_str(line);
        }
    }

    if !updated {
        return Err(invalid(format!("Cannot find Cargo package version {current}",)).into());
    }

    Ok(result)
}

fn update_npm_version(content: &str, current: &Version, next: &Version) -> Result<String> {
    let document: serde_json::Value = serde_json::from_str(content)?;

    let actual = document
        .get("version")
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| invalid("Missing package.json version"))?;

    if actual != current.to_string() {
        return Err(invalid(format!(
            "package.json version mismatch: {actual} != {current}",
        ))
        .into());
    }

    let current_literal = format!("\"{current}\"");
    let next_literal = format!("\"{next}\"");

    let version_key = content
        .find("\"version\"")
        .ok_or_else(|| invalid("Cannot locate package.json version key"))?;

    let remainder = &content[version_key..];

    let value_offset = remainder.find(&current_literal).ok_or_else(|| {
        invalid(format!(
            "Cannot locate package.json version value {current}",
        ))
    })?;

    let start = version_key + value_offset;
    let end = start + current_literal.len();

    let mut result = String::with_capacity(content.len());

    result.push_str(&content[..start]);
    result.push_str(&next_literal);
    result.push_str(&content[end..]);

    Ok(result)
}
