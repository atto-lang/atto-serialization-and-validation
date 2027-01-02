//! Synthetic admission refusals only; never actual Atto guest evidence.
use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT: AtomicU64 = AtomicU64::new(0);

struct Scratch(PathBuf);
impl Scratch {
    fn new() -> Self {
        for _ in 0..128 {
            let path = std::env::temp_dir().join(format!(
                "serde-admission-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            match fs::DirBuilder::new().mode(0o700).create(&path) {
                Ok(()) => return Self(path),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => panic!("scratch creation failed: {e}"),
            }
        }
        panic!("scratch namespace exhausted");
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

struct Fixture {
    scratch: Scratch,
    env: BTreeMap<&'static str, String>,
}
impl Fixture {
    fn new() -> Self {
        let scratch = Scratch::new();
        let compiler = scratch.0.join("synthetic-compiler");
        fs::write(
            &compiler,
            b"#!/bin/sh\nprintf invoked > \"$SYNTHETIC_MARKER\"\nexit 42\n",
        )
        .unwrap();
        fs::set_permissions(&compiler, fs::Permissions::from_mode(0o700)).unwrap();
        let evidence = scratch.0.join("evidence");
        fs::DirBuilder::new().mode(0o700).create(&evidence).unwrap();
        let env = BTreeMap::from([
            (
                "PATH",
                std::env::var("PATH").unwrap_or_else(|_| "/usr/bin:/bin".into()),
            ),
            ("GITHUB_ACTIONS", "false".into()),
            ("EXPECTED_SOURCE_SHA", "a".repeat(40)),
            ("EXPECTED_SOURCE_TREE", "b".repeat(40)),
            ("EXPECTED_COMPILER_SHA256", "0".repeat(64)),
            ("ORESLANG_BIN", compiler.to_str().unwrap().into()),
            ("SERDE_EVIDENCE_ROOT", evidence.to_str().unwrap().into()),
            (
                "SYNTHETIC_MARKER",
                scratch.0.join("invoked").to_str().unwrap().into(),
            ),
        ]);
        Self { scratch, env }
    }

    fn refused(&self, expected: &str) {
        let result = Command::new("timeout")
            .args(["--signal=TERM", "--kill-after=2s", "15s", "bash"])
            .arg(root().join("scripts/test-serde-source-local.sh"))
            .env_clear()
            .envs(&self.env)
            .output()
            .unwrap();
        let stderr = String::from_utf8_lossy(&result.stderr);
        assert_eq!(result.status.code(), Some(2), "{stderr}");
        assert!(stderr.contains(expected), "wanted {expected}; got {stderr}");
        assert!(
            !self.scratch.0.join("invoked").exists(),
            "synthetic compiler ran"
        );
        assert_eq!(
            fs::read_dir(self.scratch.0.join("evidence"))
                .unwrap()
                .count(),
            0,
            "refusal must not create evidence"
        );
    }
}

#[test]
fn missing_source_approval() {
    let mut f = Fixture::new();
    f.env.remove("EXPECTED_SOURCE_SHA");
    f.refused("missing immutable approved HEAD");
}
#[test]
fn wrong_repository() {
    let mut f = Fixture::new();
    f.env.insert("GITHUB_ACTIONS", "true".into());
    f.env
        .insert("GITHUB_REPOSITORY", "untrusted/example".into());
    f.refused("runner is not in the approved source repository");
}
#[test]
fn compiler_digest_mismatch() {
    Fixture::new().refused("compiler digest mismatch");
}
#[test]
fn evidence_inside_checkout() {
    let mut f = Fixture::new();
    f.env
        .insert("SERDE_EVIDENCE_ROOT", root().to_str().unwrap().into());
    f.refused("evidence must remain outside source checkout");
}
#[test]
fn relative_compiler() {
    let mut f = Fixture::new();
    f.env.insert("ORESLANG_BIN", "synthetic-compiler".into());
    f.refused("compiler path must be absolute");
}
#[test]
fn invalid_tree_and_digest() {
    let mut f = Fixture::new();
    f.env.insert("EXPECTED_SOURCE_TREE", "B".repeat(40));
    f.refused("missing immutable approved tree");
    f.env.insert("EXPECTED_SOURCE_TREE", "b".repeat(40));
    f.env.insert("EXPECTED_COMPILER_SHA256", "x".repeat(64));
    f.refused("missing independently approved compiler digest");
}
#[test]
fn symlinked_compiler_or_evidence() {
    let mut f = Fixture::new();
    let link = f.scratch.0.join("compiler-link");
    std::os::unix::fs::symlink(f.scratch.0.join("synthetic-compiler"), &link).unwrap();
    f.env.insert("ORESLANG_BIN", link.to_str().unwrap().into());
    f.refused("approved compiler path is not an ordinary executable");
    f.env.insert(
        "ORESLANG_BIN",
        f.scratch
            .0
            .join("synthetic-compiler")
            .to_str()
            .unwrap()
            .into(),
    );
    let link = f.scratch.0.join("evidence-link");
    std::os::unix::fs::symlink(f.scratch.0.join("evidence"), &link).unwrap();
    f.env
        .insert("SERDE_EVIDENCE_ROOT", link.to_str().unwrap().into());
    f.refused("approved evidence root is not an ordinary directory");
}
