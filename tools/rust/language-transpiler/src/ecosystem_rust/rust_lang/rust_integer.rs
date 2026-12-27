/*
 * Fixed-width Rust integers. usize and isize are excluded: their
 * width depends on the compilation target.
 */
#[derive(Clone, Copy)]
pub(crate) struct RustInteger {
    signed: bool,
    width: u16,
}

impl RustInteger {
    pub(crate) fn parse(name: &str) -> Option<Self> {
        let (signed, width) = match name.split_at_checked(1)? {
            ("i", width) => (true, width),
            ("u", width) => (false, width),
            _ => return None,
        };

        let width = match width {
            "8" => 8,
            "16" => 16,
            "32" => 32,
            "64" => 64,
            "128" => 128,
            _ => return None,
        };

        Some(Self { signed, width })
    }

    /* Any Rust integer type, including usize and isize which `parse` excludes. */
    pub(crate) fn names_integer_type(name: &str) -> bool {
        Self::parse(name).is_some() || matches!(name, "usize" | "isize")
    }

    pub(crate) fn width(self) -> u16 {
        self.width
    }

    pub(crate) fn is_signed(self) -> bool {
        self.signed
    }

    pub(crate) fn is_bigint(self) -> bool {
        self.width >= 64
    }

    pub(crate) fn converts_losslessly_to(self, destination: Self) -> bool {
        match (self.signed, destination.signed) {
            (false, true) => destination.width > self.width,
            (true, false) => false,
            _ => destination.width >= self.width,
        }
    }
}
