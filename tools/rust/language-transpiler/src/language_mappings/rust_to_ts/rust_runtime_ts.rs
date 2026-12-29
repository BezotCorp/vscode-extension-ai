use std::collections::BTreeSet;

use crate::language_mappings::{
    RustBTreeMapTs, RustIntegerTs, RustIteratorTs, RustMapTs, RustOptionTs, RustResultTs,
    RustStringTs, RustVecTs, UsizeTs,
};

/* The support file that gives generated code its Rust semantics. */
pub(crate) struct RustRuntimeTs;

impl RustRuntimeTs {
    pub(crate) const MODULE: &'static str = "./rust_runtime";
    pub(crate) const PATH: &'static str = "src/rust_runtime.ts";

    pub(crate) const HELPERS: &'static [&'static str] = &[
        "RustOptionBoundary",
        "RustResultBoundary",
        "rustMapGet",
        "rustMapRemove",
        "rustMapInsert",
        "rustBTreeEntries",
        "rustSkip",
        "rustSplitOnce",
        "rustParseInteger",
        "rustAndThen",
        "rustIndex",
        "rustCollect",
        "rustFilter",
        "rustFind",
        "rustIter",
        "rustVecGet",
        "rustVecTruncate",
        "rustTake",
        "rustCount",
        "rustAny",
        "rustAll",
        "rustNext",
        "rustLen",
        "rustMap",
        "rustMapErr",
        "rustOkOr",
        "rustOkOrElse",
        "rustOptionUnwrapOrElse",
        "rustOptionAndThen",
        "rustOptionOrElse",
        "rustOptionFilter",
        "rustOptionOr",
        "rustResultUnwrapOrElse",
        "rustResultOrElse",
        "rustOptionMap",
        "rustOptionUnwrap",
        "rustOptionUnwrapOr",
        "rustToVec",
        "rustTry",
        "rustUnwrap",
        "rustUnwrapOr",
    ];

    /* The helpers that a piece of generated code calls. */
    pub(crate) fn helpers_used_by(body: &str) -> BTreeSet<&'static str> {
        Self::HELPERS
            .iter()
            .copied()
            .filter(|helper| {
                body.contains(&format!("{helper}("))
                    || body.contains(&format!("{helper}<"))
                    || body.contains(&format!("{helper}."))
                    || body.contains(&format!("instanceof {helper}"))
            })
            .collect()
    }

    pub(crate) fn content() -> String {
        [
            r#"import type { U8, Usize } from "./rust_types.js";
import { u8, usize } from "./rust_types.js";
"#,
            RustResultTs::RUNTIME,
            RustOptionTs::RUNTIME,
            RustVecTs::RUNTIME,
            RustIteratorTs::RUNTIME,
            RustMapTs::RUNTIME,
            RustBTreeMapTs::RUNTIME,
            RustStringTs::RUNTIME,
            RustIntegerTs::RUNTIME,
            UsizeTs::RUNTIME,
        ]
        .join("\n\n")
    }
}
