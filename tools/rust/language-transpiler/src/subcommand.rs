use std::error::Error;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use crate::transpiler::Transpiler;

macro_rules! define_subcommands {
    ($($variant:ident => $name:literal => $method:ident),+ $(,)?) => {
        pub(crate) enum Subcommand {
            $($variant(PathBuf)),+
        }

        impl Subcommand {
            pub(crate) fn resolve(action: &OsStr, config: PathBuf) -> Option<Self> {
                match action.to_str() {
                    $(Some($name) => Some(Self::$variant(config)),)+

                    _ => None,
                }
            }

            pub(crate) fn names() -> &'static [&'static str] {
                &[$($name),+]
            }

            pub(crate) fn execute(
                &self,
                transpiler: &Transpiler,
            ) -> Result<(), Box<dyn Error>> {
                match self {
                    $(Self::$variant(_) => transpiler.$method(),)+
                }
            }

            pub(crate) fn config_path(&self) -> &Path {
                match self {
                    $(Self::$variant(path) => path,)+
                }
            }
        }
    };
}

define_subcommands! {
    Generate => "generate" => generate,
    Check => "check" => check,
}
