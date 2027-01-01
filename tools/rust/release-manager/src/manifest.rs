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

pub(crate) fn updated_version(
    content: &str,
    kind: ReleaseUnitKind,
    current: &Version,
    next: &Version,
) -> Result<String> {
    let updated = match kind {
        ReleaseUnitKind::Cargo => update_cargo_version(content, current, next)?,
        ReleaseUnitKind::Npm => update_npm_version(content, current, next)?,
    };

    if content == updated {
        return Err(invalid("Version was not updated").into());
    }

    Ok(updated)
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
    let mut expected: toml::Value = toml::from_str(content)?;
    let package = expected
        .get_mut("package")
        .and_then(toml::Value::as_table_mut)
        .ok_or_else(|| invalid("Missing Cargo package"))?;

    if package.get("version").and_then(toml::Value::as_str) != Some(current.to_string().as_str()) {
        return Err(invalid("Cargo package version mismatch").into());
    }

    package.insert("version".to_owned(), toml::Value::String(next.to_string()));

    let mut offset = 0;
    let mut result = None;

    for line in content.split_inclusive('\n') {
        if let Some((key, rhs)) = line.split_once('=')
            && matches!(
                key.trim(),
                "version" | "package.version" | "\"version\"" | "'version'"
            )
        {
            let value = rhs.trim_start();
            if let Some(quote) = value.chars().next()
                && matches!(quote, '\'' | '"')
                && let Some(end) = value[1..].find(quote)
                && value[1..1 + end] == current.to_string()
            {
                let start = offset + key.len() + 1 + (rhs.len() - value.len()) + 1;
                let mut candidate = content.to_owned();
                candidate.replace_range(start..start + end, &next.to_string());

                if toml::from_str::<toml::Value>(&candidate).is_ok_and(|value| value == expected)
                    && result.replace(candidate).is_some()
                {
                    return Err(invalid("Ambiguous Cargo package version spelling").into());
                }
            }
        }

        offset += line.len();
    }

    result.ok_or_else(|| invalid("Cannot safely locate Cargo package version").into())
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

    let mut depth = 0usize;
    let mut strings = Vec::new();
    let mut offset = 0usize;
    let bytes = content.as_bytes();

    while offset < bytes.len() {
        match bytes[offset] {
            b'{' | b'[' => {
                depth += 1;
                offset += 1;
            }
            b'}' | b']' => {
                depth -= 1;
                offset += 1;
            }
            b'"' => {
                let start = offset;
                offset += 1;

                while offset < bytes.len() {
                    match bytes[offset] {
                        b'\\' => offset += 2,
                        b'"' => {
                            offset += 1;
                            break;
                        }
                        _ => offset += 1,
                    }
                }

                if depth == 1 {
                    strings.push((start, offset));
                }
            }
            _ => offset += 1,
        }
    }

    let mut value_span = None;

    for pair in strings.windows(2) {
        let (key_start, key_end) = pair[0];
        let (value_start, value_end) = pair[1];

        if serde_json::from_str::<String>(&content[key_start..key_end])? == "version"
            && content[key_end..value_start].trim() == ":"
            && value_span.replace((value_start, value_end)).is_some()
        {
            return Err(invalid("Duplicate package.json version key").into());
        }
    }

    let (start, end) =
        value_span.ok_or_else(|| invalid("Cannot locate top-level package version"))?;
    let mut result = content.to_owned();
    result.replace_range(start..end, &serde_json::to_string(&next.to_string())?);

    let mut expected = document;
    expected["version"] = serde_json::Value::String(next.to_string());

    if serde_json::from_str::<serde_json::Value>(&result)? != expected {
        return Err(invalid("Unexpected package.json change").into());
    }

    Ok(result)
}
