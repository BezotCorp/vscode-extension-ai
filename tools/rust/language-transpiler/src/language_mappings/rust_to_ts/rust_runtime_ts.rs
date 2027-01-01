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
        "rustBTreeMapInsert",
        "rustBTreeOrder",
        "rustDebugFloat",
        "rustDebugSingle",
        "rustDisplayFloat",
        "rustDisplaySingle",
        "rustSkip",
        "rustSplitOnce",
        "rustCompareStrings",
        "rustParseInteger",
        "rustAndThen",
        "rustIndex",
        "rustPosition",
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
