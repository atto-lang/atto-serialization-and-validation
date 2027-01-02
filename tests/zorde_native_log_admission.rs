//! Exercise the exact live inline native-output gate, not a simulated guest.
//! The production Python heredoc remains active until the Rust candidate is
//! qualified and its source-local launcher admission is independently reviewed.
use std::fs;
use std::io::Write;
use std::os::unix::fs::{symlink, DirBuilderExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};

const LOG: &str = "zorde-generated-smoke-native.log";
const OPENING: &str = "  python3 -I -S - \"$ORESLANG_BIN\" \"$root/artifacts/zorde-generated/registry-smoke.ores\" <<'PY'\n";
static NEXT: AtomicU64 = AtomicU64::new(0);

struct Scratch(PathBuf);
impl Scratch {
    fn new() -> Self {
        for _ in 0..128 {
            let p = std::env::temp_dir().join(format!(
                "zorde-log-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            match fs::DirBuilder::new().mode(0o700).create(&p) {
                Ok(()) => return Self(p),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => panic!("{e}"),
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
fn executable(path: &Path, body: &str) {
    fs::write(path, body).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o700)).unwrap();
}
#[test]
fn exact_native_log_admission_controls() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let source =
        fs::read_to_string(root.join("scripts/test-zorde-generated-guest-source-local.sh"))
            .unwrap();
    assert_eq!(
        source.matches(OPENING).count(),
        1,
        "native output gate moved"
    );
    let (_, rest) = source.split_once(OPENING).unwrap();
    let (block, _) = rest
        .split_once("\nPY\nstatus=$?")
        .expect("native output gate terminator");
    for token in [
        "os.O_EXCL",
        "os.O_NOFOLLOW",
        "os.O_DIRECTORY",
        "RLIMIT_FSIZE",
    ] {
        assert!(block.contains(token), "missing {token}");
    }
    let scratch = Scratch::new();
    let base = &scratch.0;
    let guest = base.join("synthetic-guest.ores");
    fs::write(&guest, "synthetic fixture, not Atto code\n").unwrap();
    let good = base.join("good");
    let bad = base.join("bad");
    let large = base.join("large");
    executable(&good, "#!/bin/sh\nprintf 'synthetic success\\n'\n");
    executable(&bad, "#!/bin/sh\nexit 7\n");
    executable(&large, "#!/bin/sh\nhead -c 20000000 /dev/zero\n");
    let mut count = 0;
    for label in [
        "fresh", "regular", "fifo", "symlink", "dangling", "hardlink", "alias", "public",
        "nonzero", "large",
    ] {
        let dir = base.join(format!("case-{label}"));
        fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
        let log = dir.join(LOG);
        let protected = base.join(format!("{label}-protected"));
        let mut destination = dir.clone();
        let compiler = match label {
            "nonzero" => &bad,
            "large" => &large,
            _ => &good,
        };
        match label {
            "regular" => fs::write(&log, b"preserve").unwrap(),
            "fifo" => assert!(Command::new("/usr/bin/mkfifo")
                .arg(&log)
                .status()
                .unwrap()
                .success()),
            "symlink" | "hardlink" => {
                fs::write(&protected, b"preserve").unwrap();
                if label == "symlink" {
                    symlink(&protected, &log).unwrap();
                } else {
                    fs::hard_link(&protected, &log).unwrap();
                }
            }
            "dangling" => symlink(&protected, &log).unwrap(),
            "alias" => {
                destination = base.join("alias-link");
                symlink(&dir, &destination).unwrap();
            }
            "public" => fs::set_permissions(&dir, fs::Permissions::from_mode(0o750)).unwrap(),
            _ => {}
        }
        // An outer deadline covers even a regression that blocks opening a FIFO.
        // No inherited startup hook or credential is passed to the synthetic gate.
        let mut child = Command::new("/usr/bin/timeout")
            .args([
                "--signal=TERM",
                "--kill-after=2s",
                "5s",
                "/usr/bin/python3",
                "-I",
                "-S",
                "-",
            ])
            .arg(compiler)
            .arg(&guest)
            .current_dir(base)
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("LC_ALL", "C")
            .env("NATIVE_LOG_DIR", &destination)
            .env("NATIVE_LOG_NAME", LOG)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(block.as_bytes())
            .unwrap();
        let result = child.wait_with_output().unwrap();
        assert!(
            !matches!(result.status.code(), Some(124 | 137)),
            "gate hung: {label}"
        );
        assert_eq!(
            result.status.success(),
            label == "fresh",
            "{label}: {result:?}"
        );
        if label == "fresh" {
            assert_eq!(fs::read(&log).unwrap(), b"synthetic success\n");
            assert_eq!(fs::metadata(&log).unwrap().permissions().mode() & 0o077, 0);
        }
        if label == "regular" {
            assert_eq!(fs::read(&log).unwrap(), b"preserve");
        }
        if matches!(label, "symlink" | "hardlink") {
            assert_eq!(fs::read(&protected).unwrap(), b"preserve");
        }
        if label == "dangling" {
            assert!(!protected.exists());
        }
        if label == "large" {
            assert!(fs::metadata(&log).unwrap().len() <= 16 * 1024 * 1024);
        }
        count += 1;
        println!("PASS {label}");
    }
    assert_eq!(count, 10);
    println!("ZORDE_NATIVE_LOG_ADMISSION_SYNTHETIC_10_OF_10_PASSED");
}
