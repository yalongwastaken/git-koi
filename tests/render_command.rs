use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use chrono::Days;
use git_koi::behavior::{Behavior, select_behavior};
use git_koi::coat::KoiBody;
use git_koi::history::{AccountSnapshot, ContributionDay};
use git_koi::koi::{KoiDevelopment, derive_koi_development};
use git_koi::motion::frame_count;
use git_koi::output::{ExportScale, encode_gif, encode_gif_scaled, encode_png, encode_png_scaled};
use git_koi::pond::PondSize;
use git_koi::render::{KoiFrame, SwimLoop, render_koi, render_koi_in, render_swim_frame};

const HISTORY_FIXTURE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/account-with-history.json"
);

#[test]
fn render_writes_the_days_loop_still_and_preview_as_the_renderer_draws_them() {
    // Two quiet weeks make the koi rest, so the loop can't pass as the fallback cruise.
    let mut account_snapshot = read_fixture_snapshot();
    let contribution_history = account_snapshot.contribution_history.as_mut().unwrap();
    for day_offset in 1..=14 {
        contribution_history.days.push(ContributionDay {
            date: contribution_history.observed_on + Days::new(day_offset),
            contribution_count: 0,
        });
    }
    contribution_history.observed_on = contribution_history.days.last().unwrap().date;
    let scratch_directory = fresh_directory("render-default");
    let snapshot_path = scratch_directory.join("snapshot.json");
    fs::write(
        &snapshot_path,
        serde_json::to_string(&account_snapshot).unwrap(),
    )
    .unwrap();
    let output_directory = scratch_directory.join("koi");
    let command_output = run_git_koi(&[
        "render",
        snapshot_path.to_str().unwrap(),
        "--output-dir",
        output_directory.to_str().unwrap(),
    ]);
    assert_eq!(
        command_output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&command_output.stderr)
    );

    let koi_development = derive_koi_development(&account_snapshot).unwrap();
    let behavior = select_behavior(&koi_development);
    assert_eq!(behavior, Behavior::Rest);
    let swim_frames: Vec<KoiFrame> = (0..frame_count(behavior))
        .map(|frame_index| {
            render_swim_frame(&koi_development, KoiBody::White, behavior, frame_index)
        })
        .collect();
    assert_eq!(
        fs::read(output_directory.join("koi.gif")).unwrap(),
        encode_gif(&swim_frames).unwrap()
    );
    assert_eq!(
        fs::read(output_directory.join("koi.png")).unwrap(),
        encode_png(&render_koi(&koi_development, KoiBody::White)).unwrap()
    );
    let preview_html = fs::read_to_string(output_directory.join("preview.html")).unwrap();
    assert!(preview_html.contains(r#"src="koi.gif""#));
    assert!(preview_html.contains(r#"src="koi.png""#));
    assert!(!preview_html.contains("<script"));
    assert!(preview_html.contains(&koi_development.observed_on.to_string()));
    assert!(command_output.stdout.is_empty());

    let koi_line = fs::read_to_string(output_directory.join("koi-line.txt")).unwrap();
    assert!(
        koi_line.starts_with("rest today ·"),
        "unexpected koi_line: {koi_line}"
    );
    assert!(koi_line.contains("contributions"));
    assert!(koi_line.ends_with('\n'));
}

#[test]
fn the_body_option_redraws_the_koi_in_that_body() {
    let output_directory = fresh_directory("render-black");
    let command_output = run_git_koi(&[
        "render",
        HISTORY_FIXTURE,
        "--output-dir",
        output_directory.to_str().unwrap(),
        "--body",
        "black",
    ]);
    assert_eq!(command_output.status.code(), Some(0));
    let koi_development = read_fixture_development();
    let black_png = encode_png(&render_koi(&koi_development, KoiBody::Black)).unwrap();
    assert_ne!(
        black_png,
        encode_png(&render_koi(&koi_development, KoiBody::White)).unwrap()
    );
    assert_eq!(
        fs::read(output_directory.join("koi.png")).unwrap(),
        black_png
    );
    let preview_html = fs::read_to_string(output_directory.join("preview.html")).unwrap();
    assert!(preview_html.contains("black body"));
}

#[test]
fn the_size_and_scale_options_draw_the_days_pond_in_any_order() {
    let output_directory = fresh_directory("render-pond");
    let command_output = run_git_koi(&[
        "render",
        HISTORY_FIXTURE,
        "--scale",
        "1",
        "--body",
        "asagi",
        "--size",
        "300x256",
        "--output-dir",
        output_directory.to_str().unwrap(),
    ]);
    assert_eq!(
        command_output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&command_output.stderr)
    );
    let koi_development = read_fixture_development();
    let behavior = select_behavior(&koi_development);
    let pond_size: PondSize = "300x256".parse().unwrap();
    let swim_loop = SwimLoop::new(&koi_development, KoiBody::Asagi, behavior, pond_size);
    let swim_frames: Vec<KoiFrame> = (0..swim_loop.frame_count())
        .map(|frame_index| swim_loop.render_frame(frame_index))
        .collect();
    assert_eq!(
        fs::read(output_directory.join("koi.gif")).unwrap(),
        encode_gif_scaled(&swim_frames, ExportScale::new(1).unwrap()).unwrap()
    );
    assert_eq!(
        fs::read(output_directory.join("koi.png")).unwrap(),
        encode_png_scaled(
            &render_koi_in(&koi_development, KoiBody::Asagi, pond_size),
            ExportScale::new(1).unwrap()
        )
        .unwrap()
    );
    let preview_html = fs::read_to_string(output_directory.join("preview.html")).unwrap();
    assert!(preview_html.contains(r#"width="300" height="256""#));
    assert!(preview_html.contains("asagi body, 300x256 pond"));
}

#[test]
fn render_reads_a_snapshot_as_windows_powershell_saves_it() {
    // Given `collect`'s standard output, Windows PowerShell ends each line with CRLF;
    // `>` then writes UTF-16 after a byte-order mark, and `Out-File -Encoding utf8`
    // writes a mark before the UTF-8.
    let collected_json = serde_json::to_string_pretty(&read_fixture_snapshot()).unwrap();
    let powershell_text = format!("\u{feff}{collected_json}\n").replace('\n', "\r\n");
    let saved_snapshots: [(&str, Vec<u8>); 2] = [
        (
            "redirected",
            powershell_text
                .encode_utf16()
                .flat_map(u16::to_le_bytes)
                .collect(),
        ),
        ("out-file-utf8", powershell_text.into_bytes()),
    ];
    let scratch_directory = fresh_directory("render-powershell-snapshot");
    let fixture_png = encode_png(&render_koi(&read_fixture_development(), KoiBody::White)).unwrap();
    for (snapshot_name, snapshot_bytes) in saved_snapshots {
        let snapshot_path = scratch_directory.join(format!("{snapshot_name}.json"));
        fs::write(&snapshot_path, snapshot_bytes).unwrap();
        let output_directory = scratch_directory.join(snapshot_name);
        let command_output = run_git_koi(&[
            "render",
            snapshot_path.to_str().unwrap(),
            "--output-dir",
            output_directory.to_str().unwrap(),
        ]);
        assert_eq!(
            command_output.status.code(),
            Some(0),
            "{snapshot_name}: {}",
            String::from_utf8_lossy(&command_output.stderr)
        );
        assert_eq!(
            fs::read(output_directory.join("koi.png")).unwrap(),
            fixture_png,
            "{snapshot_name}"
        );
    }
}

#[test]
fn an_unrenderable_snapshot_keeps_the_previous_files() {
    let directory = fresh_directory("render-failure-snapshot");
    let file_names = ["koi.gif", "koi.png", "preview.html", "koi-line.txt"];
    for name in file_names {
        fs::write(directory.join(name), format!("previous {name}")).unwrap();
    }
    let output = run_git_koi(&[
        "render",
        concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/account.json"),
        "--output-dir",
        directory.to_str().unwrap(),
    ]);
    assert_eq!(output.status.code(), Some(1));
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(
        error.starts_with("git-koi: contribution history is unavailable"),
        "{error}"
    );
    for name in file_names {
        assert_eq!(
            fs::read(directory.join(name)).unwrap(),
            format!("previous {name}").as_bytes()
        );
    }
    assert_eq!(fs::read_dir(directory).unwrap().count(), file_names.len());
}

#[test]
fn render_leaves_unrelated_temporary_paths_intact() {
    let directory = fresh_directory("render-temporary-paths");
    let unrelated = directory.join("koi.gif.tmp");
    let occupied = directory.join("koi.png.tmp");
    fs::write(&unrelated, "keep me").unwrap();
    fs::create_dir(&occupied).unwrap();
    #[cfg(unix)]
    let link = directory.join("preview.html.tmp");
    #[cfg(unix)]
    std::os::unix::fs::symlink(&unrelated, &link).unwrap();
    let unrelated_entry_count = fs::read_dir(&directory).unwrap().count();
    fs::write(directory.join("koi.gif"), "old GIF").unwrap();

    let output = run_git_koi(&[
        "render",
        HISTORY_FIXTURE,
        "--output-dir",
        directory.to_str().unwrap(),
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        fs::read(directory.join("koi.gif"))
            .unwrap()
            .starts_with(b"GIF")
    );
    assert!(directory.join("koi.png").is_file());
    assert_eq!(fs::read_to_string(&unrelated).unwrap(), "keep me");
    assert!(occupied.is_dir());
    #[cfg(unix)]
    assert_eq!(fs::read_link(&link).unwrap(), unrelated);
    assert!(!directory.join("preview.html").is_symlink());
    assert_eq!(
        fs::read_dir(directory).unwrap().count(),
        unrelated_entry_count + 4
    );
}

#[test]
fn a_failed_rename_cleans_up_unpublished_files_and_allows_a_retry() {
    let directory = fresh_directory("render-failed-rename");
    let blocked = directory.join("koi.png");
    fs::create_dir(&blocked).unwrap();
    let preview = directory.join("preview.html");
    fs::write(&preview, "old preview").unwrap();
    let unrelated = directory.join("koi-line.txt.tmp");
    fs::write(&unrelated, "keep me").unwrap();
    let arguments = [
        "render",
        HISTORY_FIXTURE,
        "--output-dir",
        directory.to_str().unwrap(),
    ];

    let failed = run_git_koi(&arguments);
    assert_eq!(failed.status.code(), Some(1));
    let error = String::from_utf8_lossy(&failed.stderr);
    let expected = format!("git-koi: replace {}:", blocked.display());
    assert!(error.starts_with(&expected), "{error}");
    assert!(directory.join("koi.gif").is_file());
    assert!(blocked.is_dir());
    assert_eq!(fs::read_to_string(&preview).unwrap(), "old preview");
    assert_eq!(fs::read_to_string(&unrelated).unwrap(), "keep me");
    assert_eq!(fs::read_dir(&directory).unwrap().count(), 4);

    fs::remove_dir(&blocked).unwrap();
    let retry = run_git_koi(&arguments);
    assert!(
        retry.status.success(),
        "{}",
        String::from_utf8_lossy(&retry.stderr)
    );
    assert!(blocked.is_file());
    assert_ne!(fs::read_to_string(preview).unwrap(), "old preview");
    assert_eq!(fs::read_to_string(unrelated).unwrap(), "keep me");
    assert_eq!(fs::read_dir(directory).unwrap().count(), 5);
}

#[test]
fn render_usage_errors_exit_two_and_help_exits_zero() {
    for invalid_arguments in [
        &["render", HISTORY_FIXTURE][..],
        &["render", "--output-dir", "koi"],
        &["render", HISTORY_FIXTURE, "--output-dir", "koi", "--size"],
        &[
            "render",
            HISTORY_FIXTURE,
            "--output-dir",
            "koi",
            "--body",
            "white",
            "--body",
            "black",
        ],
        &["render", HISTORY_FIXTURE, "--body", "white"],
        &["render", HISTORY_FIXTURE, "--output-dir", ""],
    ] {
        let command_output = run_git_koi(invalid_arguments);
        assert_eq!(
            command_output.status.code(),
            Some(2),
            "{invalid_arguments:?}"
        );
        assert!(String::from_utf8_lossy(&command_output.stderr).starts_with("Usage:"));
    }
    let help_output = run_git_koi(&["render", "--help"]);
    assert_eq!(help_output.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&help_output.stdout).contains("platinum"));
}

#[test]
fn invalid_render_values_print_the_reason_and_point_to_help_and_exit_two() {
    let output_directory = fresh_directory("render-invalid-values").join("koi");
    for (option, invalid_value, expected_reason) in [
        ("--body", "red", "koi body \"red\" is not one of "),
        ("--size", "4096x256", "pond size 4096x256 needs each side "),
        (
            "--size",
            "4294967296x256",
            "pond size 4294967296x256 needs each side ",
        ),
        (
            "--size",
            "256x4294967296",
            "pond size 256x4294967296 needs each side ",
        ),
        ("--size", "wide", "pond size \"wide\" is not WIDTHxHEIGHT"),
        ("--scale", "0", "export scale 0 is not from "),
        (
            "--scale",
            "4294967296",
            "export scale 4294967296 is not from ",
        ),
        (
            "--scale",
            "five",
            "export scale \"five\" is not a whole number",
        ),
    ] {
        let command_output = run_git_koi(&[
            "render",
            HISTORY_FIXTURE,
            "--output-dir",
            output_directory.to_str().unwrap(),
            option,
            invalid_value,
        ]);
        assert_eq!(command_output.status.code(), Some(2), "{option}");
        assert!(command_output.stdout.is_empty());
        assert!(!output_directory.exists());
        let error_text = String::from_utf8_lossy(&command_output.stderr);
        assert!(
            error_text.starts_with(&format!("git-koi: {expected_reason}")),
            "{error_text}"
        );
        assert!(
            error_text.ends_with("\nTry 'git-koi --help' for more information.\n"),
            "{error_text}"
        );
        assert_eq!(error_text.lines().count(), 2, "{error_text}");
    }
}

#[test]
fn version_prints_the_manifest_version_and_exits_zero() {
    let version_output = run_git_koi(&["--version"]);
    assert_eq!(version_output.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&version_output.stdout),
        format!("git-koi {}\n", env!("CARGO_PKG_VERSION"))
    );
}

fn read_fixture_snapshot() -> AccountSnapshot {
    serde_json::from_str(&fs::read_to_string(HISTORY_FIXTURE).unwrap()).unwrap()
}

fn read_fixture_development() -> KoiDevelopment {
    derive_koi_development(&read_fixture_snapshot()).unwrap()
}

/// An empty directory of the given name under Cargo's scratch space for tests.
fn fresh_directory(directory_name: &str) -> PathBuf {
    let directory_path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(directory_name);
    let _ = fs::remove_dir_all(&directory_path);
    fs::create_dir_all(&directory_path).unwrap();
    directory_path
}

/// Run the command from Cargo's scratch directory, so a usage case that writes by
/// mistake writes there and not into the repository.
fn run_git_koi(arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_git-koi"))
        .current_dir(env!("CARGO_TARGET_TMPDIR"))
        .args(arguments)
        .output()
        .unwrap()
}
