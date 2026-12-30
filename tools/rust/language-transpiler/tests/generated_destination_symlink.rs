mod common;

use std::fs;

use crate::common::TestEnvironment;

#[test]
fn rejects_symbolic_link_destination() {
    let environment = TestEnvironment::prepare(&["rust", "cargo", "library"]);

    environment.write("external/marker.txt", "protected\n");

    let external = environment.path("external");
    let destination = environment.path("generated");

    #[cfg(unix)]
    std::os::unix::fs::symlink(&external, &destination).unwrap();

    #[cfg(windows)]
    std::os::windows::fs::symlink_dir(&external, &destination).unwrap();

    environment.configure(&[(".", "generated")]);

    let before = environment.snapshot("external");

    for command in ["check", "generate"] {
        TestEnvironment::assert_failure(&environment.execute(command));

        assert_eq!(before, environment.snapshot("external"));

        assert!(
            fs::symlink_metadata(&destination)
                .unwrap()
                .file_type()
                .is_symlink(),
        );
    }
}
