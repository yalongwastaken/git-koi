use std::cell::RefCell;
use std::collections::BTreeMap;
use std::fs;
use std::process::Command;

use chrono::{Datelike, Days, NaiveDate, Weekday};
use git_koi::coat::KoiBody;
use git_koi::collect::{CollectionError, GraphqlClient, collect_account_snapshot};
use git_koi::history::{
    ContributionHistoryError, LanguageColor, calculate_language_shares, summarize_contributions,
};
use git_koi::koi::derive_koi_development;
use git_koi::render::render_koi;
use serde_json::{Value, json};

const LOGIN: &str = "synthetic-koi";

#[test]
fn collected_snapshot_covers_every_page_and_day_and_renders() {
    let github = RecordedGitHub::new();
    let account_snapshot = collect_account_snapshot(&github, LOGIN, date("2026-01-03")).unwrap();

    assert_eq!(account_snapshot.account_id, 4242);
    assert_eq!(account_snapshot.repositories.len(), 4);
    assert_eq!(
        calculate_language_shares(&account_snapshot).unwrap(),
        BTreeMap::from([("Python".to_owned(), 0.5), ("Rust".to_owned(), 0.5)])
    );
    assert_eq!(
        account_snapshot.language_colors,
        Some(BTreeMap::from([
            ("Python".to_owned(), Some(LanguageColor([0x35, 0x72, 0xa5]))),
            ("Rust".to_owned(), Some(LanguageColor([0xde, 0xa5, 0x84]))),
        ]))
    );
    let contribution_history = account_snapshot.contribution_history.as_ref().unwrap();
    assert_eq!(contribution_history.days[0].date, date("2024-11-20"));
    assert_eq!(contribution_history.observed_on, date("2026-01-02"));
    let contribution_summary = summarize_contributions(&account_snapshot).unwrap();
    let expected_total: u64 = date("2024-11-20")
        .iter_days()
        .take_while(|day| *day <= date("2026-01-02"))
        .map(|day| u64::from(synthetic_count(day)))
        .sum();
    assert_eq!(contribution_summary.total_contributions, expected_total);

    let koi_frame = render_koi(
        &derive_koi_development(&account_snapshot).unwrap(),
        KoiBody::default(),
    );
    assert!(
        koi_frame
            .as_rgba_bytes()
            .chunks(4)
            .any(|pixel| pixel[3] != 0)
    );
}

#[test]
fn calendar_is_requested_one_year_at_a_time_from_account_creation() {
    let github = RecordedGitHub::new();
    collect_account_snapshot(&github, LOGIN, date("2026-01-03")).unwrap();

    let calendar_windows: Vec<(String, String)> = github
        .requests
        .borrow()
        .iter()
        .filter_map(|variables| {
            Some((variables.get("from")?.clone(), variables.get("to")?.clone()))
        })
        .collect();
    assert_eq!(
        calendar_windows,
        [
            (
                "2024-11-20T00:00:00Z".to_owned(),
                "2025-11-19T23:59:59Z".to_owned()
            ),
            (
                "2025-11-20T00:00:00Z".to_owned(),
                "2026-01-02T23:59:59Z".to_owned()
            ),
        ]
    );
}

#[test]
fn a_calendar_github_cuts_short_is_requested_again_until_complete() {
    /// Days the cutting GitHub keeps from the end of each request, deliberately unlike
    /// GitHub's own limit and short enough that every year-long window gets cut.
    const DAYS_KEPT_PER_CUT_REQUEST: u64 = 100;
    let github_cutting_each_calendar = RecordedGitHub {
        calendar: |from, to| {
            let first_day_kept = from.max(to - Days::new(DAYS_KEPT_PER_CUT_REQUEST - 1));
            Ok(calendar_response(first_day_kept, to, |_| true))
        },
        ..RecordedGitHub::new()
    };
    let complete_snapshot =
        collect_account_snapshot(&RecordedGitHub::new(), LOGIN, date("2026-01-03")).unwrap();

    assert_eq!(
        collect_account_snapshot(&github_cutting_each_calendar, LOGIN, date("2026-01-03")),
        Ok(complete_snapshot)
    );
}

#[test]
fn the_day_in_progress_is_left_out_even_when_github_reports_it() {
    let github = RecordedGitHub {
        calendar: |from, _| Ok(calendar_response(from, date("2026-01-03"), |_| true)),
        ..RecordedGitHub::new()
    };
    let account_snapshot = collect_account_snapshot(&github, LOGIN, date("2026-01-03")).unwrap();

    let contribution_history = account_snapshot.contribution_history.unwrap();
    assert_eq!(contribution_history.observed_on, date("2026-01-02"));
    assert_eq!(
        contribution_history.days.last().unwrap().date,
        date("2026-01-02")
    );
}

#[test]
fn an_account_created_today_has_an_empty_history_through_yesterday() {
    let github = RecordedGitHub {
        account: json!({ "databaseId": 4242, "createdAt": "2026-01-03T08:00:00Z" }),
        ..RecordedGitHub::new()
    };
    let account_snapshot = collect_account_snapshot(&github, LOGIN, date("2026-01-03")).unwrap();

    assert!(
        github
            .requests
            .borrow()
            .iter()
            .all(|variables| !variables.contains_key("from"))
    );
    let contribution_history = account_snapshot.contribution_history.unwrap();
    assert_eq!(contribution_history.observed_on, date("2026-01-02"));
    assert!(contribution_history.days.is_empty());
}

#[test]
fn gh_failures_pass_through_unchanged() {
    let github = RecordedGitHub {
        calendar: |_, _| {
            Err(CollectionError::GhFailed(
                "HTTP 401: Bad credentials".to_owned(),
            ))
        },
        ..RecordedGitHub::new()
    };
    let collection_result = collect_account_snapshot(&github, LOGIN, date("2026-01-03"));
    assert_eq!(
        collection_result,
        Err(CollectionError::GhFailed(
            "HTTP 401: Bad credentials".to_owned()
        ))
    );
    assert_eq!(
        collection_result.unwrap_err().to_string(),
        "gh api failed: HTTP 401: Bad credentials"
    );
}

#[test]
fn unknown_accounts_fail_instead_of_producing_an_empty_snapshot() {
    let github = RecordedGitHub {
        account: Value::Null,
        ..RecordedGitHub::new()
    };
    assert_eq!(
        collect_account_snapshot(&github, LOGIN, date("2026-01-03")),
        Err(CollectionError::AccountNotFound(LOGIN.to_owned()))
    );
}

#[test]
fn missing_repository_fields_fail_instead_of_guessing() {
    let mut github = RecordedGitHub::new();
    github.owned_pages[1]["nodes"][0]
        .as_object_mut()
        .unwrap()
        .remove("isFork");
    match collect_account_snapshot(&github, LOGIN, date("2026-01-03")) {
        Err(CollectionError::UnexpectedResponse(detail)) => assert!(detail.contains("isFork")),
        other => panic!("expected an unexpected-response error, got {other:?}"),
    }
}

#[test]
fn two_colors_for_one_language_fail() {
    let mut github = RecordedGitHub::new();
    github.owned_pages[1]["nodes"][0]["primaryLanguage"]["color"] = json!("#000000");
    assert_eq!(
        collect_account_snapshot(&github, LOGIN, date("2026-01-03")),
        Err(CollectionError::ConflictingLanguageColor("Rust".to_owned()))
    );
}

#[test]
fn calendar_gaps_fail_instead_of_shortening_the_history() {
    let github = RecordedGitHub {
        calendar: |from, to| Ok(calendar_response(from, to, |day| day != date("2025-06-01"))),
        ..RecordedGitHub::new()
    };
    assert_eq!(
        collect_account_snapshot(&github, LOGIN, date("2026-01-03")),
        Err(CollectionError::InvalidHistory(
            ContributionHistoryError::MissingDate(date("2025-06-01"))
        ))
    );
}

#[test]
fn a_day_github_leaves_out_asks_the_operator_to_try_again_not_to_add_it() {
    let github_leaving_out_a_day = RecordedGitHub {
        calendar: |request_start, request_end| {
            Ok(calendar_response(
                request_start,
                request_end,
                |calendar_date| calendar_date != date("2025-06-01"),
            ))
        },
        ..RecordedGitHub::new()
    };
    assert_operator_repair(
        &github_leaving_out_a_day,
        &ContributionHistoryError::MissingDate(date("2025-06-01")),
    );
}

#[test]
fn a_day_github_reports_twice_asks_the_operator_to_try_again() {
    let github_reporting_a_day_twice = RecordedGitHub {
        calendar: |request_start, request_end| {
            let mut calendar_answer = calendar_response(request_start, request_end, |_| true);
            let reported_again =
                json!({ "date": request_start.to_string(), "contributionCount": 99 });
            calendar_answer["user"]["contributionsCollection"]["contributionCalendar"]["weeks"]
                .as_array_mut()
                .unwrap()
                .push(json!({ "contributionDays": [reported_again] }));
            Ok(calendar_answer)
        },
        ..RecordedGitHub::new()
    };
    assert_operator_repair(
        &github_reporting_a_day_twice,
        &ContributionHistoryError::ConflictingDate(date("2024-11-20")),
    );
}

/// Collection fails with the history rule, but its message names the date and a repair
/// the operator can make instead of the repair the rule names for a snapshot's author.
fn assert_operator_repair(
    recorded_github: &RecordedGitHub,
    expected_history_error: &ContributionHistoryError,
) {
    let collection_error =
        collect_account_snapshot(recorded_github, LOGIN, date("2026-01-03")).unwrap_err();
    let CollectionError::InvalidHistory(history_error) = &collection_error else {
        panic!("expected the history rule, got {collection_error:?}");
    };
    assert_eq!(history_error, expected_history_error);
    let operator_message = collection_error.to_string();
    let reported_date = match expected_history_error {
        ContributionHistoryError::MissingDate(reported_date)
        | ContributionHistoryError::ConflictingDate(reported_date) => reported_date.to_string(),
        unexpected_history_error => {
            panic!("no operator repair is expected for {unexpected_history_error:?}")
        }
    };
    assert!(
        operator_message.contains(&reported_date),
        "{operator_message}"
    );
    assert!(operator_message.contains("try again"), "{operator_message}");
    assert!(
        !operator_message.contains(&expected_history_error.to_string()),
        "{operator_message}"
    );
}

#[test]
fn a_calendar_starting_after_account_creation_fails() {
    let github = RecordedGitHub {
        calendar: |from, to| Ok(calendar_response(from, to, |day| day >= date("2024-12-01"))),
        ..RecordedGitHub::new()
    };
    assert_eq!(
        collect_account_snapshot(&github, LOGIN, date("2026-01-03")),
        Err(CollectionError::IncompleteCalendar {
            created_on: date("2024-11-20"),
            first_reported_on: Some(date("2024-12-01")),
        })
    );
}

#[test]
fn command_line_usage_errors_exit_two_and_help_exits_zero() {
    for invalid_arguments in [
        &[][..],
        &["collect"],
        &["collect", "--output", "x"],
        &["render"],
    ] {
        let command_output = run_git_koi(invalid_arguments, None);
        assert_eq!(command_output.status.code(), Some(2));
        assert!(String::from_utf8_lossy(&command_output.stderr).starts_with("Usage:"));
    }
    let help_output = run_git_koi(&["--help"], None);
    assert_eq!(help_output.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&help_output.stdout).contains("GH_TOKEN"));
}

#[test]
fn collection_failure_exits_one_and_keeps_the_previous_snapshot() {
    let scratch_directory =
        std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("collect-failure");
    let empty_path_directory = scratch_directory.join("empty-path");
    fs::create_dir_all(&empty_path_directory).unwrap();
    let output_path = scratch_directory.join("snapshot.json");
    fs::write(&output_path, "previous snapshot\n").unwrap();

    let command_output = run_git_koi(
        &[
            "collect",
            "octocat",
            "--output",
            output_path.to_str().unwrap(),
        ],
        Some(empty_path_directory.to_str().unwrap()),
    );

    assert_eq!(command_output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&command_output.stderr).contains("gh is not installed"));
    assert!(command_output.stdout.is_empty());
    assert_eq!(
        fs::read_to_string(&output_path).unwrap(),
        "previous snapshot\n"
    );
}

#[cfg(unix)]
#[test]
fn collect_replaces_only_the_requested_snapshot() {
    use git_koi::history::AccountSnapshot;
    use std::os::unix::fs::symlink;
    use std::path::Path;

    let directory = Path::new(env!("CARGO_TARGET_TMPDIR")).join("collect-replacement");
    let _ = fs::remove_dir_all(&directory);
    fs::create_dir(&directory).unwrap();
    let unrelated = directory.join("snapshot.json.tmp");
    let link = directory.join("other.json.tmp");
    fs::write(&unrelated, "keep me").unwrap();
    symlink(&unrelated, &link).unwrap();

    for name in ["snapshot.json", "other.json"] {
        let destination = directory.join(name);
        fs::write(&destination, "old snapshot").unwrap();
        let output = collect_with_fake_gh("collect-replacement-gh")
            .arg("--output")
            .arg(&destination)
            .output()
            .unwrap();

        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(output.stdout.is_empty());
        let snapshot: AccountSnapshot =
            serde_json::from_slice(&fs::read(&destination).unwrap()).unwrap();
        assert_eq!(snapshot.account_id, 1);
        assert!(!destination.is_symlink());
        assert_eq!(fs::read_to_string(&unrelated).unwrap(), "keep me");
        assert_eq!(fs::read_link(&link).unwrap(), unrelated);
    }
    assert_eq!(fs::read_dir(directory).unwrap().count(), 4);
}

#[cfg(unix)]
#[test]
fn collection_exits_quietly_when_standard_output_closes() {
    // Close the reader before starting collect so the write always hits a broken pipe.
    let (reader, writer) = std::io::pipe().unwrap();
    drop(reader);
    let command_output = collect_with_fake_gh("collect-closed-stdout")
        .stdout(writer)
        .output()
        .unwrap();

    assert_eq!(
        String::from_utf8_lossy(&command_output.stderr),
        "",
        "a closed standard output is not an error"
    );
    assert_eq!(command_output.status.code(), Some(0));
}

#[cfg(target_os = "linux")]
#[test]
fn collection_reports_a_full_device_on_standard_output() {
    let full_device = fs::File::options().write(true).open("/dev/full").unwrap();
    let command_output = collect_with_fake_gh("collect-full-stdout")
        .stdout(full_device)
        .output()
        .unwrap();

    let stderr = String::from_utf8_lossy(&command_output.stderr);
    assert_eq!(command_output.status.code(), Some(1), "{stderr}");
    assert!(stderr.contains("standard output"), "{stderr}");
}

#[cfg(unix)]
fn collect_with_fake_gh(directory_name: &str) -> Command {
    use std::os::unix::fs::PermissionsExt;

    // A fake gh that answers for an account created today, which has no complete day
    // yet, so collection succeeds without a calendar to fake.
    let fake_gh_directory = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(directory_name);
    fs::create_dir_all(&fake_gh_directory).unwrap();
    let fake_gh_path = fake_gh_directory.join("gh");
    fs::write(
        &fake_gh_path,
        r#"#!/bin/sh
case "$*" in
  *contributionsCollection*) echo '{"data":{"user":{"contributionsCollection":{"contributionCalendar":{"weeks":[]}}}}}' ;;
  *repositoriesContributedTo*) echo '{"data":{"user":{"repositoriesContributedTo":{"nodes":[],"pageInfo":{"hasNextPage":false,"endCursor":null}}}}}' ;;
  *repositories*) echo '{"data":{"user":{"repositories":{"nodes":[],"pageInfo":{"hasNextPage":false,"endCursor":null}}}}}' ;;
  *) echo "{\"data\":{\"user\":{\"databaseId\":1,\"createdAt\":\"$(date -u +%Y-%m-%dT00:00:00Z)\"}}}" ;;
esac
"#,
    )
    .unwrap();
    fs::set_permissions(&fake_gh_path, fs::Permissions::from_mode(0o755)).unwrap();
    let path_with_fake_gh = format!(
        "{}:{}",
        fake_gh_directory.display(),
        std::env::var("PATH").unwrap_or_default()
    );

    let mut command = Command::new(env!("CARGO_BIN_EXE_git-koi"));
    command
        .args(["collect", LOGIN])
        .env("PATH", path_with_fake_gh);
    command
}

/// Answers queries the way GitHub does for a small synthetic account and records
/// the variables of every request.
struct RecordedGitHub {
    account: Value,
    owned_pages: Vec<Value>,
    contributed_pages: Vec<Value>,
    calendar: fn(NaiveDate, NaiveDate) -> Result<Value, CollectionError>,
    requests: RefCell<Vec<BTreeMap<String, String>>>,
}

impl RecordedGitHub {
    fn new() -> Self {
        Self {
            account: json!({ "databaseId": 4242, "createdAt": "2024-11-20T10:15:00Z" }),
            owned_pages: vec![
                repository_page(
                    vec![
                        repository_node(1, false, Some("Rust")),
                        repository_node(2, false, Some("Python")),
                    ],
                    Some("page-1"),
                ),
                repository_page(vec![repository_node(3, true, Some("Rust"))], None),
            ],
            contributed_pages: vec![repository_page(vec![repository_node(4, false, None)], None)],
            calendar: |from, to| Ok(calendar_response(from, to, |_| true)),
            requests: RefCell::new(Vec::new()),
        }
    }
}

impl GraphqlClient for RecordedGitHub {
    fn run_query(&self, query: &str, variables: &[(&str, &str)]) -> Result<Value, CollectionError> {
        let variables: BTreeMap<String, String> = variables
            .iter()
            .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
            .collect();
        self.requests.borrow_mut().push(variables.clone());
        if query.contains("contributionsCollection") {
            let window_date = |name: &str| date(&variables[name][..10]);
            return (self.calendar)(window_date("from"), window_date("to"));
        }
        let (connection_name, pages) = if query.contains("repositoriesContributedTo") {
            ("repositoriesContributedTo", &self.contributed_pages)
        } else if query.contains("repositories(") {
            ("repositories", &self.owned_pages)
        } else {
            return Ok(json!({ "user": self.account }));
        };
        let page_index = variables.get("cursor").map_or(0, |cursor| {
            cursor.trim_start_matches("page-").parse::<usize>().unwrap()
        });
        Ok(json!({ "user": { connection_name: pages[page_index] } }))
    }
}

fn repository_node(repository_id: u64, is_fork: bool, language: Option<&str>) -> Value {
    let language_color = |name: &str| match name {
        "Rust" => "#dea584",
        "Python" => "#3572A5",
        _ => panic!("no recorded color for {name}"),
    };
    json!({
        "databaseId": repository_id,
        "visibility": "PUBLIC",
        "isFork": is_fork,
        "primaryLanguage": language.map(|name| json!({ "name": name, "color": language_color(name) })),
    })
}

fn repository_page(nodes: Vec<Value>, next_cursor: Option<&str>) -> Value {
    json!({
        "nodes": nodes,
        "pageInfo": { "hasNextPage": next_cursor.is_some(), "endCursor": next_cursor },
    })
}

/// A calendar the way GitHub returns it: whole weeks starting on the Sunday on or before
/// `from`, so the first week can include days before the requested window.
fn calendar_response(from: NaiveDate, to: NaiveDate, keep_day: fn(NaiveDate) -> bool) -> Value {
    let first_sunday = from - Days::new(u64::from(from.weekday().days_since(Weekday::Sun)));
    let calendar_days: Vec<NaiveDate> = first_sunday
        .iter_days()
        .take_while(|day| *day <= to)
        .collect();
    let weeks: Vec<Value> = calendar_days
        .chunks(7)
        .map(|week_days| {
            let contribution_days: Vec<Value> = week_days
                .iter()
                .filter(|day| keep_day(**day))
                .map(|day| json!({ "date": day.to_string(), "contributionCount": synthetic_count(*day) }))
                .collect();
            json!({ "contributionDays": contribution_days })
        })
        .collect();
    json!({ "user": { "contributionsCollection": { "contributionCalendar": { "weeks": weeks } } } })
}

fn synthetic_count(day: NaiveDate) -> u32 {
    day.ordinal() % 4
}

fn date(text: &str) -> NaiveDate {
    NaiveDate::parse_from_str(text, "%Y-%m-%d").unwrap()
}

fn run_git_koi(arguments: &[&str], path_override: Option<&str>) -> std::process::Output {
    let mut git_koi = Command::new(env!("CARGO_BIN_EXE_git-koi"));
    git_koi.args(arguments);
    if let Some(path_override) = path_override {
        git_koi.env("PATH", path_override);
    }
    git_koi.output().unwrap()
}
