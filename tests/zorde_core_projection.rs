//! Verify the two legacy syntax projections against pinned canonical Git blobs.
//! This is source integrity, not guest execution or compiler proof.
use std::io::Write;
use std::process::{Command, Stdio};
fn assert_projection(source: &str, expected: &str) {
    let canonical = source
        .replace("): int {", ") -> int {")
        .replace("): bool {", ") -> bool {");
    let mut child = Command::new("git")
        .args(["hash-object", "--stdin"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("git available");
    child
        .stdin
        .take()
        .unwrap()
        .write_all(canonical.as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    assert_eq!(String::from_utf8(output.stdout).unwrap().trim(), expected);
}
#[test]
fn pinned_shared_core_projections() {
    assert_projection(
        include_str!("../src/core/unicode_transition.ores"),
        "d05e83b6ae736c974f8aae63a17b60f2630c7133",
    );
    assert_projection(
        include_str!("../src/core/zorde_string_policy.ores"),
        "617dff5d4b494942bd396e53805eff0acd86a7f4",
    );
}
