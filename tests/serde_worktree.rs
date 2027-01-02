//! Source-only parity between the live Python verifier and Rust candidate.
// No guest or compiler is invoked. Keep the production gate until qualified.
#[allow(dead_code)]
#[path = "../scripts/verify-zorde-checkout.rs"]
mod candidate;
use std::os::unix::fs::{symlink, DirBuilderExt, PermissionsExt};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::{AtomicU64, Ordering},
};

static NEXT: AtomicU64 = AtomicU64::new(0);
struct Fixture {
    root: PathBuf,
    head: String,
    tree: String,
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}
fn git(root: &Path, args: &[&str]) -> String {
    let out = Command::new("/usr/bin/git")
        .current_dir(root)
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("LC_ALL", "C")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .args(args)
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}: {:?}", out);
    String::from_utf8(out.stdout).unwrap().trim().to_owned()
}
impl Fixture {
    fn new() -> Self {
        let root = loop {
            let p = std::env::temp_dir().join(format!(
                "serde-tree-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            match fs::DirBuilder::new().mode(0o700).create(&p) {
                Ok(()) => break p,
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => panic!("{e}"),
            }
        };
        let mut f = Self {
            root,
            head: String::new(),
            tree: String::new(),
        };
        git(&f.root, &["init", "-q", "--object-format=sha1"]);
        git(&f.root, &["config", "user.email", "test@example.invalid"]);
        git(&f.root, &["config", "user.name", "Synthetic"]);
        fs::write(f.root.join("test.atto"), b"define fnc test() -> void {}\n").unwrap();
        fs::write(f.root.join(".gitignore"), b"scratch.tmp\n").unwrap();
        f.commit();
        f
    }
    fn commit(&mut self) {
        git(&self.root, &["add", "."]);
        git(&self.root, &["commit", "-qm", "synthetic"]);
        self.head = git(&self.root, &["rev-parse", "HEAD"]);
        self.tree = git(&self.root, &["rev-parse", "HEAD^{tree}"]);
    }
    fn python(&self, head: &str, tree: &str, expected: bool) {
        let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts/verify-serde-worktree.py");
        let out = Command::new("/usr/bin/timeout")
            .args(["15s", "python3", "-I", "-S", "-B"])
            .arg(script)
            .arg("--root")
            .arg(&self.root)
            .args(["--head", head, "--tree", tree])
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("LC_ALL", "C")
            .output()
            .unwrap();
        assert_eq!(
            out.status.code(),
            Some(if expected { 0 } else { 2 }),
            "{out:?}"
        );
        if expected {
            assert!(String::from_utf8_lossy(&out.stdout)
                .contains("RAW_SERDE_SOURCE_CHECK_PASS tracked=2"));
        }
    }
    fn verify(&self, expected: bool) {
        self.python(&self.head, &self.tree, expected);
        let actual = candidate::verify(&self.root, &self.head, &self.tree);
        if expected {
            assert_eq!(actual.unwrap(), 2);
        } else {
            assert!(actual.is_err(), "{actual:?}");
        }
    }
}
#[test]
fn pristine() {
    Fixture::new().verify(true);
}
#[test]
fn modified_blob() {
    let f = Fixture::new();
    fs::write(f.root.join("test.atto"), b"changed").unwrap();
    f.verify(false);
}
#[test]
fn staged_index_only() {
    let f = Fixture::new();
    let p = f.root.join("test.atto");
    let original = fs::read(&p).unwrap();
    fs::write(&p, b"staged").unwrap();
    git(&f.root, &["add", "test.atto"]);
    fs::write(&p, original).unwrap();
    f.verify(false);
    assert!(
        candidate::verify_tracked(&f.root, &f.head, &f.tree).is_err(),
        "generated-artifact mode must not accept staged source mutations"
    );
}
#[test]
fn generated_artifact_mode_allows_only_untracked_inventory_difference() {
    let f = Fixture::new();
    fs::write(f.root.join("generated.ores"), b"synthetic output").unwrap();
    assert_eq!(
        candidate::verify_tracked(&f.root, &f.head, &f.tree).unwrap(),
        2
    );
    assert!(candidate::verify(&f.root, &f.head, &f.tree).is_err());
    git(&f.root, &["add", "generated.ores"]);
    assert!(candidate::verify_tracked(&f.root, &f.head, &f.tree).is_err());
}
#[test]
fn ignored_and_untracked() {
    let f = Fixture::new();
    fs::write(f.root.join("scratch.tmp"), b"ignored").unwrap();
    f.verify(false);
    fs::remove_file(f.root.join("scratch.tmp")).unwrap();
    fs::write(f.root.join("extra.atto"), b"extra").unwrap();
    f.verify(false);
}
#[test]
fn wrong_identity() {
    let f = Fixture::new();
    let zero = "0".repeat(40);
    f.python(&zero, &f.tree, false);
    assert!(candidate::verify(&f.root, &zero, &f.tree).is_err());
    f.python(&f.head, &zero, false);
    assert!(candidate::verify(&f.root, &f.head, &zero).is_err());
}
#[test]
fn tracked_symlink() {
    let mut f = Fixture::new();
    symlink("test.atto", f.root.join("shortcut")).unwrap();
    f.commit();
    f.verify(false);
}
#[test]
fn executable_mode() {
    let f = Fixture::new();
    fs::set_permissions(f.root.join("test.atto"), fs::Permissions::from_mode(0o755)).unwrap();
    f.verify(false);
}
#[test]
fn candidate_rejects_untracked_empty_directory() {
    let f = Fixture::new();
    fs::create_dir(f.root.join("empty")).unwrap();
    assert!(candidate::verify(&f.root, &f.head, &f.tree).is_err());
}
