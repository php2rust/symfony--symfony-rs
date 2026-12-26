//! `GitlabCiReporterTest` of symfony/console 8.2, with upstream's names and
//! assertions.
//!
//! Upstream: none

use php2rs_rustfony_console::ConsoleError;
use php2rs_rustfony_console::ci::gitlab_ci_reporter::GitlabCiReporter;
use php2rs_rustfony_console::env::{getenv, putenv};
use php2rs_rustfony_console::output::output::{BufferedOutput, VERBOSITY_NORMAL};
use serde_json::{Value as Json, json};

type R = Result<(), Box<dyn std::error::Error>>;

/// The report of what the function logs.
fn report(
    check_name: &str,
    decorated: bool,
    log: impl FnOnce(&mut GitlabCiReporter<'_>),
) -> Result<Json, Box<dyn std::error::Error>> {
    let mut buffer = BufferedOutput::new(Some(VERBOSITY_NORMAL), decorated, None);
    let mut reporter = GitlabCiReporter::with_check_name(&mut buffer, check_name);
    log(&mut reporter);
    reporter.write()?;
    Ok(serde_json::from_str(&buffer.fetch())?)
}

#[test]
fn testIsGitlabCiEnvironment() {
    let prev = getenv("GITLAB_CI");
    putenv("GITLAB_CI", None);

    assert!(!GitlabCiReporter::is_gitlab_ci_environment());
    putenv("GITLAB_CI", Some("true"));
    assert!(GitlabCiReporter::is_gitlab_ci_environment());

    putenv("GITLAB_CI", prev.as_deref().filter(|p| !p.is_empty()));
}

#[test]
fn testEmptyReport() -> Result<(), ConsoleError> {
    let mut buffer = BufferedOutput::new(None, false, None);
    GitlabCiReporter::new(&mut buffer).write()?;

    assert_eq!("[]", buffer.fetch().trim());
    Ok(())
}

#[test]
fn testCollectsIssuesAndEmitsCodeClimateJson() -> R {
    let report = report("yaml-lint", false, |reporter| {
        reporter.error(b"Unable to parse", Some(b"config/services.yaml"), Some(12));
        reporter.warning(b"Looks suspicious", Some(b"config/routes.yaml"), Some(3));
        reporter.info(b"Just a note", None, None);
    })?;
    assert_eq!(Some(3), report.as_array().map(Vec::len));

    assert_eq!("Unable to parse", report[0]["description"]);
    assert_eq!("yaml-lint", report[0]["check_name"]);
    assert_eq!("major", report[0]["severity"]);
    assert_eq!("config/services.yaml", report[0]["location"]["path"]);
    assert_eq!(12, report[0]["location"]["lines"]["begin"]);
    assert_eq!(Some(16), report[0]["fingerprint"].as_str().map(str::len));

    assert_eq!("minor", report[1]["severity"]);
    assert_eq!("config/routes.yaml", report[1]["location"]["path"]);
    assert_eq!(3, report[1]["location"]["lines"]["begin"]);

    assert_eq!("info", report[2]["severity"]);
    assert_eq!("", report[2]["location"]["path"]);
    assert_eq!(1, report[2]["location"]["lines"]["begin"]);
    Ok(())
}

#[test]
fn testFingerprintIsStableAndUnique() -> R {
    let report = report("lint", false, |reporter| {
        reporter.error(b"Same error", Some(b"a.yaml"), Some(1));
        reporter.error(b"Same error", Some(b"a.yaml"), Some(1));
        reporter.error(b"Same error", Some(b"b.yaml"), Some(1));
    })?;

    assert_eq!(report[0]["fingerprint"], report[1]["fingerprint"]);
    assert_ne!(report[0]["fingerprint"], report[2]["fingerprint"]);
    Ok(())
}

#[test]
fn testMarkupIsWrittenAsIs() -> R {
    let report = report("lint", true, |reporter| {
        reporter.error(
            b"An <comment>error</comment>",
            Some(b"config/<info>services.yaml"),
            Some(1),
        );
    })?;

    assert_eq!("An <comment>error</comment>", report[0]["description"]);
    assert_eq!("config/<info>services.yaml", report[0]["location"]["path"]);
    Ok(())
}

#[test]
fn testInvalidUtf8IsReplaced() -> R {
    let report = report("lint", false, |reporter| {
        reporter.error(b"An error in \"\xFF\"", Some(b"config/\xFF.yaml"), Some(1));
    })?;

    assert_eq!("An error in \"\u{FFFD}\"", report[0]["description"]);
    assert_eq!("config/\u{FFFD}.yaml", report[0]["location"]["path"]);
    Ok(())
}

/// Upstream changes to the directory of its test; here the project is the
/// directory above the working directory of the tests, which is the crate.
#[test]
fn testPathIsRelativeToTheProjectDir() -> R {
    let crate_dir = env!("CARGO_MANIFEST_DIR").replace('\\', "/");
    let (project, name) = crate_dir.rsplit_once('/').ok_or("no parent")?;
    let file = format!("{crate_dir}/Cargo.toml");
    let dot_dot = format!("../{name}/Cargo.toml");
    let outside = format!("{project}/../Cargo.toml");
    let previous = getenv("CI_PROJECT_DIR");
    putenv("CI_PROJECT_DIR", Some(project));

    let report = report("lint", false, |reporter| {
        for path in [
            file.as_str(),
            "Cargo.toml",
            "./Cargo.toml",
            &dot_dot,
            &outside,
            "config/services.yaml",
        ] {
            reporter.error(b"Error", Some(path.as_bytes()), Some(1));
        }
        reporter.info(b"No file", None, None);
    });
    putenv("CI_PROJECT_DIR", previous.as_deref());

    let report = report?;
    let paths: Vec<&Json> = report
        .as_array()
        .ok_or("no array")?
        .iter()
        .map(|issue| &issue["location"]["path"])
        .collect();
    let relative = json!(format!("{name}/Cargo.toml"));
    assert_eq!(
        vec![
            &relative,
            &relative,
            &relative,
            &relative,
            &json!(outside),
            &json!("config/services.yaml"),
            &json!(""),
        ],
        paths
    );
    Ok(())
}

#[test]
fn testPathIsRelativeToTheWorkingDirectoryOutsideGitlab() -> R {
    let file = format!(
        "{}/src/lib.rs",
        env!("CARGO_MANIFEST_DIR").replace('\\', "/")
    );
    let previous = getenv("CI_PROJECT_DIR");
    putenv("CI_PROJECT_DIR", None);

    let report = report("lint", false, |reporter| {
        reporter.error(b"Absolute", Some(file.as_bytes()), Some(1));
        reporter.error(b"Dot slash", Some(b"./src/lib.rs"), Some(1));
    });
    putenv("CI_PROJECT_DIR", previous.as_deref());

    let report = report?;
    assert_eq!("src/lib.rs", report[0]["location"]["path"]);
    assert_eq!("src/lib.rs", report[1]["location"]["path"]);
    Ok(())
}
