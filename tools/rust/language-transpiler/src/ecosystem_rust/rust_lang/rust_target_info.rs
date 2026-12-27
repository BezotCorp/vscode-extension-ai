use std::{error::Error, process::Command};

pub(crate) struct RustTargetInfo {
    pointer_width: u16,
}

impl RustTargetInfo {
    pub(crate) fn detect() -> Result<Self, Box<dyn Error>> {
        let output = Command::new("rustc")
            .arg("--print")
            .arg("cfg")
            .output()
            .map_err(|error| format!("cannot execute rustc --print cfg: {error}"))?;

        if !output.status.success() {
            return Err(format!(
                "rustc --print cfg failed:\n{}",
                String::from_utf8_lossy(&output.stderr),
            )
            .into());
        }

        let cfg = String::from_utf8(output.stdout)?;

        let pointer_width = cfg
            .lines()
            .find_map(|line| {
                line.strip_prefix("target_pointer_width=\"")
                    .and_then(|value| value.strip_suffix('"'))
                    .and_then(|value| value.parse::<u16>().ok())
            })
            .ok_or("rustc did not report target_pointer_width")?;

        if !matches!(pointer_width, 16 | 32 | 64) {
            return Err(format!("unsupported Rust target pointer width: {pointer_width}").into());
        }

        Ok(Self { pointer_width })
    }

    pub(crate) fn pointer_width(&self) -> u16 {
        self.pointer_width
    }
}
