//! Runs the program itself, as the release workflow does with the installed one.

use std::process::Command;

/// There is no display to open a window on, so the program fails if it tries.
#[test]
fn version_is_printed_without_a_window() {
    let output = Command::new(env!("CARGO_BIN_EXE_keikaku"))
        .arg("--version")
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(String::from_utf8(output.stdout).unwrap(), concat!("keikaku ", env!("CARGO_PKG_VERSION"), "\n"));
}
