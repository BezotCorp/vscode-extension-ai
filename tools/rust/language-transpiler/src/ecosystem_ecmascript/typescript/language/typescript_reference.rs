use std::collections::{BTreeMap, BTreeSet};

/*
 * Emitters write a use of an imported name between two U+0001 marks, so that
 * imports never depend on reading the generated text back. JSON and Rust
 * literals escape that character, so no literal can forge a mark.
 */
pub(crate) trait TypeScriptReference {
    /*
     * Replaces every mark by the local name of its import, renaming imports
     * that a source name in `taken` would hide.
     */
    fn resolve_references(
        &self,
        taken: &BTreeSet<String>,
        reserved: &BTreeSet<String>,
    ) -> (String, BTreeMap<String, String>);
}

const MARK: char = '\u{1}';

impl TypeScriptReference for str {
    fn resolve_references(
        &self,
        taken: &BTreeSet<String>,
        reserved: &BTreeSet<String>,
    ) -> (String, BTreeMap<String, String>) {
        let mut output = String::new();
        let mut locals = BTreeMap::new();
        let mut occupied = taken.union(reserved).cloned().collect::<BTreeSet<_>>();

        occupied.extend(self.split(MARK).skip(1).step_by(2).map(str::to_owned));

        for (index, fragment) in self.split(MARK).enumerate() {
            if index % 2 == 0 {
                output.push_str(fragment);
                continue;
            }

            let local = locals.entry(fragment.to_owned()).or_insert_with(|| {
                if !taken.contains(fragment) {
                    return fragment.to_owned();
                }

                let mut candidate = format!("__rust_{fragment}");

                while occupied.contains(&candidate) {
                    candidate.push('_');
                }

                occupied.insert(candidate.clone());

                candidate
            });

            output.push_str(local);
        }

        (output, locals)
    }
}
