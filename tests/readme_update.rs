// Tests for the "Update the README line" bash step in action.yml,
// which runs scripts/update-readme-line.sh.
// These tests require bash and awk, so they only run on Unix.

#![cfg(unix)]

use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const README_UPDATE_SCRIPT: &str =
    concat!(env!("CARGO_MANIFEST_DIR"), "/scripts/update-readme-line.sh");

#[test]
fn readme_update_inserts_the_koi_line_between_the_markers() {
    let dir = fresh_directory("readme-happy");
    let readme = dir.join("README.md");
    fs::write(
        &readme,
        "# Profile\n<!-- koi-line:start -->\n<!-- koi-line:end -->\nMore text\n",
    )
    .unwrap();
    fs::write(
        dir.join("koi-line.txt"),
        "Cruising today · 5,212 contributions\n",
    )
    .unwrap();

    let output = run_readme_update(&readme, &dir);
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        fs::read_to_string(&readme).unwrap(),
        "# Profile\n<!-- koi-line:start -->\nCruising today · 5,212 contributions\n<!-- koi-line:end -->\nMore text\n"
    );
}

#[test]
fn readme_update_replaces_the_previous_line_on_a_second_run() {
    let dir = fresh_directory("readme-replace");
    let readme = dir.join("README.md");
    fs::write(
        &readme,
        "<!-- koi-line:start -->\nResting today · 100 contributions\n<!-- koi-line:end -->\n",
    )
    .unwrap();
    fs::write(
        dir.join("koi-line.txt"),
        "Cruising today · 101 contributions\n",
    )
    .unwrap();

    let output = run_readme_update(&readme, &dir);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        fs::read_to_string(&readme).unwrap(),
        "<!-- koi-line:start -->\nCruising today · 101 contributions\n<!-- koi-line:end -->\n"
    );
}

#[test]
fn repeated_updates_preserve_an_unrelated_file_at_the_old_temporary_path() {
    check_repeated_updates(false);
}

#[test]
fn repeated_updates_preserve_a_symlink_and_its_target_at_the_old_temporary_path() {
    check_repeated_updates(true);
}

fn check_repeated_updates(use_symlink: bool) {
    let directory = fresh_directory(if use_symlink {
        "readme-temp-link"
    } else {
        "readme-temp-file"
    });
    let readme = directory.join("My Profile.md");
    let old_temporary_path = directory.join("My Profile.md.tmp");
    let target = directory.join("unrelated");
    if use_symlink {
        fs::write(&target, "keep me").unwrap();
        symlink(&target, &old_temporary_path).unwrap();
    } else {
        fs::write(&old_temporary_path, "keep me").unwrap();
    }
    fs::write(
        &readme,
        "# Profile\n<!-- koi-line:start -->\n<!-- koi-line:end -->\nFooter\n",
    )
    .unwrap();
    fs::set_permissions(&readme, fs::Permissions::from_mode(0o640)).unwrap();

    for line in ["first update", "second update"] {
        fs::write(directory.join("koi-line.txt"), format!("{line}\n")).unwrap();
        let output = run_readme_update(&readme, &directory);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(
            fs::read_to_string(&readme).unwrap(),
            format!("# Profile\n<!-- koi-line:start -->\n{line}\n<!-- koi-line:end -->\nFooter\n")
        );
        assert!(!readme.is_symlink());
        assert_eq!(fs::read_to_string(&old_temporary_path).unwrap(), "keep me");
        if use_symlink {
            assert_eq!(fs::read_link(&old_temporary_path).unwrap(), target);
        }
        assert_eq!(
            fs::metadata(&readme).unwrap().permissions().mode() & 0o777,
            0o640
        );
    }
}

#[test]
fn a_failed_creation_leaves_the_readme_intact_and_allows_a_retry() {
    check_failed_update("create", "mktemp() { return 23; }");
}

#[test]
fn a_failed_write_leaves_the_readme_intact_and_allows_a_retry() {
    // Limit regular file writes in the script alone. The test can still read stderr.
    check_failed_update("write", "trap '' XFSZ\nulimit -f 0");
}

#[test]
fn a_failed_permission_change_leaves_the_readme_intact_and_allows_a_retry() {
    check_failed_update("set permissions on", "chmod() { return 23; }");
}

#[test]
fn a_failed_replacement_keeps_its_exit_status_even_if_cleanup_reports_an_error() {
    // Remove the file but report a different error from cleanup.
    let failed = check_failed_update(
        "replace",
        r#"mv() { return 23; }
           rm() { command rm "$@"; return 24; }"#,
    );
    assert_eq!(failed.status.code(), Some(23));
}

fn check_failed_update(operation: &str, setup: &str) -> Output {
    let directory = fresh_directory(&format!("readme-failed-{operation}"));
    let readme = directory.join("README.md");
    let original = "<!-- koi-line:start -->\nold\n<!-- koi-line:end -->\n";
    fs::write(&readme, original).unwrap();
    fs::write(directory.join("koi-line.txt"), "new\n").unwrap();
    let unrelated = directory.join("README.md.tmp");
    fs::write(&unrelated, "keep me").unwrap();

    // Bash reads this file before running the script, only on the failing attempt.
    let startup = directory.join("setup.bash");
    fs::write(&startup, setup).unwrap();
    let entry_count = fs::read_dir(&directory).unwrap().count();
    let failed = readme_update_command(&readme, &directory)
        .env("BASH_ENV", startup)
        .output()
        .unwrap();
    assert!(!failed.status.success(), "{operation}");
    assert_eq!(fs::read_to_string(&readme).unwrap(), original);
    assert_eq!(fs::read_to_string(&unrelated).unwrap(), "keep me");
    assert_eq!(fs::read_dir(&directory).unwrap().count(), entry_count);

    let error = String::from_utf8_lossy(&failed.stderr);
    assert!(
        error.contains(&format!("failed to {operation} ")),
        "{error}"
    );
    assert!(error.contains(directory.to_str().unwrap()), "{error}");

    let retry = run_readme_update(&readme, &directory);
    assert!(
        retry.status.success(),
        "{}",
        String::from_utf8_lossy(&retry.stderr)
    );
    assert_eq!(
        fs::read_to_string(readme).unwrap(),
        "<!-- koi-line:start -->\nnew\n<!-- koi-line:end -->\n"
    );
    assert_eq!(fs::read_to_string(unrelated).unwrap(), "keep me");
    assert_eq!(fs::read_dir(directory).unwrap().count(), entry_count);
    failed
}

#[test]
fn readme_update_fails_and_leaves_the_readme_untouched_without_a_start_marker() {
    let dir = fresh_directory("readme-no-start");
    let readme = dir.join("README.md");
    let original = "# Profile\n<!-- koi-line:end -->\n";
    fs::write(&readme, original).unwrap();
    fs::write(
        dir.join("koi-line.txt"),
        "Cruising today · 5,212 contributions\n",
    )
    .unwrap();

    let output = run_readme_update(&readme, &dir);
    assert_ne!(output.status.code(), Some(0));
    assert_eq!(fs::read_to_string(&readme).unwrap(), original);
}

#[test]
fn readme_update_fails_and_leaves_the_readme_untouched_without_an_end_marker() {
    let dir = fresh_directory("readme-no-end");
    let readme = dir.join("README.md");
    let original = "# Profile\n<!-- koi-line:start -->\n";
    fs::write(&readme, original).unwrap();
    fs::write(
        dir.join("koi-line.txt"),
        "Cruising today · 5,212 contributions\n",
    )
    .unwrap();

    let output = run_readme_update(&readme, &dir);
    assert_ne!(output.status.code(), Some(0));
    assert_eq!(fs::read_to_string(&readme).unwrap(), original);
}

#[test]
fn readme_update_fails_and_leaves_the_readme_untouched_when_end_comes_before_start() {
    let dir = fresh_directory("readme-reversed");
    let readme = dir.join("README.md");
    let original = "<!-- koi-line:end -->\n<!-- koi-line:start -->\n";
    fs::write(&readme, original).unwrap();
    fs::write(
        dir.join("koi-line.txt"),
        "Cruising today · 5,212 contributions\n",
    )
    .unwrap();

    let output = run_readme_update(&readme, &dir);
    assert_ne!(output.status.code(), Some(0));
    assert_eq!(fs::read_to_string(&readme).unwrap(), original);
}

#[test]
fn readme_update_does_not_match_markers_inside_inline_code() {
    let dir = fresh_directory("readme-inline-code");
    let readme = dir.join("README.md");
    // Markers appear only inside backticks, not as bare whole lines.
    let original = "Add `<!-- koi-line:start -->` and `<!-- koi-line:end -->` to your README.\n";
    fs::write(&readme, original).unwrap();
    fs::write(
        dir.join("koi-line.txt"),
        "Cruising today · 5,212 contributions\n",
    )
    .unwrap();

    let output = run_readme_update(&readme, &dir);
    assert_ne!(output.status.code(), Some(0));
    assert_eq!(fs::read_to_string(&readme).unwrap(), original);
}

#[test]
fn readme_update_fails_and_leaves_the_readme_untouched_with_a_marker_on_more_than_one_line() {
    let output_directory = fresh_directory("readme-repeated-markers");
    fs::write(
        output_directory.join("koi-line.txt"),
        "cruise today · 5,212 contributions\n",
    )
    .unwrap();
    let readme_path = output_directory.join("README.md");
    let repeated_marker_readmes = [
        // A stray start above the pair: rewriting after both starts would drop the
        // sections between them.
        "# Me\n<!-- koi-line:start -->\n## About\n<!-- koi-line:start -->\n<!-- koi-line:end -->\nFooter\n",
        "<!-- koi-line:start -->\n<!-- koi-line:end -->\n<!-- koi-line:start -->\n",
        "<!-- koi-line:start -->\n<!-- koi-line:end -->\nText\n<!-- koi-line:start -->\n<!-- koi-line:end -->\n",
    ];
    for original_readme in repeated_marker_readmes {
        fs::write(&readme_path, original_readme).unwrap();
        let output = run_readme_update(&readme_path, &output_directory);
        assert_eq!(output.status.code(), Some(1), "{original_readme}");
        assert!(
            String::from_utf8_lossy(&output.stderr).contains("is on more than one line"),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(fs::read_to_string(&readme_path).unwrap(), original_readme);
    }
}

#[test]
fn readme_update_keeps_crlf_line_endings() {
    let output_directory = fresh_directory("readme-crlf");
    fs::write(
        output_directory.join("koi-line.txt"),
        "cruise today · 5,212 contributions\n",
    )
    .unwrap();
    let readme_path = output_directory.join("README.md");
    fs::write(
        &readme_path,
        "# Profile\r\n<!-- koi-line:start -->\r\nrest today · 5,200 contributions\r\n<!-- koi-line:end -->\r\nMore text\r\n",
    )
    .unwrap();

    let output = run_readme_update(&readme_path, &output_directory);
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        fs::read_to_string(&readme_path).unwrap(),
        "# Profile\r\n<!-- koi-line:start -->\r\ncruise today · 5,212 contributions\r\n<!-- koi-line:end -->\r\nMore text\r\n"
    );
}

#[test]
fn readme_update_fails_and_leaves_the_readme_untouched_without_a_koi_line() {
    let output_directory = fresh_directory("readme-no-koi-line");
    let readme_path = output_directory.join("README.md");
    let original_readme =
        "<!-- koi-line:start -->\nrest today · 100 contributions\n<!-- koi-line:end -->\n";
    fs::write(&readme_path, original_readme).unwrap();

    let output = run_readme_update(&readme_path, &output_directory);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(fs::read_to_string(&readme_path).unwrap(), original_readme);
}

fn fresh_directory(directory_name: &str) -> PathBuf {
    let directory_path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(directory_name);
    let _ = fs::remove_dir_all(&directory_path);
    fs::create_dir_all(&directory_path).unwrap();
    directory_path
}

fn readme_update_command(readme_path: &Path, output_dir: &Path) -> Command {
    let mut command = Command::new("bash");
    command
        .arg(README_UPDATE_SCRIPT)
        .env("KOI_README_PATH", readme_path)
        .env("KOI_OUTPUT_DIR", output_dir);
    command
}

fn run_readme_update(readme_path: &Path, output_dir: &Path) -> Output {
    readme_update_command(readme_path, output_dir)
        .output()
        .unwrap()
}
