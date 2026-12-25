// Tests for scripts/verify-archive.sh, which the release workflow and action.yml run.
// A stand-in for `gh` records its arguments, so these show what the script asks `gh`
// to enforce, not that a real attestation passes or that either caller runs the script.
// These tests require bash, so they only run on Unix.

#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const VERIFY_SCRIPT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/scripts/verify-archive.sh");

#[test]
fn verification_accepts_only_the_release_workflow_at_the_versions_tag() {
    let directory = fresh_directory("verify-accepts");

    let output = run_verification(&directory, 0);

    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let gh_arguments = fs::read_to_string(directory.join("gh-arguments.txt")).unwrap();
    assert_eq!(
        gh_arguments.lines().collect::<Vec<_>>(),
        [
            "attestation",
            "verify",
            "some dir/koi.tar.gz",
            "--bundle",
            "some dir/koi.tar.gz.sigstore.json",
            "--repo",
            "yalongwastaken/git-koi",
            "--signer-workflow",
            "yalongwastaken/git-koi/.github/workflows/release.yml",
            "--source-ref",
            "refs/tags/v9.8.7",
            "--deny-self-hosted-runners",
        ]
    );
}

#[test]
fn verification_fails_and_names_the_archive_when_gh_refuses_it() {
    let directory = fresh_directory("verify-refuses");

    let output = run_verification(&directory, 4);

    assert_eq!(output.status.code(), Some(1));
    let error_text = String::from_utf8_lossy(&output.stderr);
    assert!(
        error_text.contains("could not verify that some dir/koi.tar.gz was built by"),
        "{error_text}"
    );
}

/// Run the script on an archive of version 9.8.7, with a `gh` that exits with this code.
fn run_verification(directory: &Path, gh_exit_code: i32) -> Output {
    let stand_in_gh = directory.join("gh");
    fs::write(
        &stand_in_gh,
        format!(
            "#!/usr/bin/env bash\nprintf '%s\\n' \"$@\" > gh-arguments.txt\nexit {gh_exit_code}\n"
        ),
    )
    .unwrap();
    fs::set_permissions(&stand_in_gh, fs::Permissions::from_mode(0o755)).unwrap();
    let search_path = format!("{}:{}", directory.display(), std::env::var("PATH").unwrap());
    Command::new("bash")
        .args([VERIFY_SCRIPT, "some dir/koi.tar.gz", "9.8.7"])
        .current_dir(directory)
        .env("PATH", search_path)
        .output()
        .unwrap()
}

fn fresh_directory(directory_name: &str) -> PathBuf {
    let directory_path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(directory_name);
    let _ = fs::remove_dir_all(&directory_path);
    fs::create_dir_all(&directory_path).unwrap();
    directory_path
}
