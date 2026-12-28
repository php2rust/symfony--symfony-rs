//! `php_file::evaluate_file()`: the paths a configuration file makes from
//! its own place. The expected values are what PHP 8.4 gives for the same
//! file.
//!
//! Upstream: none

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::{env, fs, io, process};

use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::path::{from_path, realpath};
use php2rs_rustfony_var_exporter::php_file::{self, Returned};
use rstest::rstest;

type TestResult = Result<(), Box<dyn std::error::Error>>;

static COUNTER: AtomicUsize = AtomicUsize::new(0);

/// A temporary directory, removed on drop.
struct TempDir(PathBuf);

impl TempDir {
    fn new() -> io::Result<Self> {
        let number = COUNTER.fetch_add(1, Ordering::Relaxed);
        let name = format!("symfony-php-file-test-{}-{number}", process::id());
        let path = env::temp_dir().join(name);
        fs::create_dir_all(&path)?;
        Ok(Self(path))
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// `include` of a file `config/app.php` in a new directory, and that
/// directory.
fn include(
    source: &str,
) -> Result<(Result<Returned, php_file::Unsupported>, String), Box<dyn std::error::Error>> {
    let root = TempDir::new()?;
    let config = root.path().join("config");
    fs::create_dir(&config)?;
    let file = config.join("app.php");
    fs::write(&file, source)?;
    let returned = php_file::evaluate_file(&from_path(&file))?;
    let root = realpath(&from_path(root.path())).ok_or("no real path")?;
    Ok((returned, String::from_utf8(root)?))
}

#[rstest]
#[case::dir("<?php return __DIR__ . '/a';", "ROOT/config/a")]
#[case::lower_case("<?php return __dir__;", "ROOT/config")]
#[case::file("<?php return __FILE__;", "ROOT/config/app.php")]
#[case::strict_types("<?php\n\ndeclare(strict_types=1);\n\nreturn __DIR__;", "ROOT/config")]
#[case::strict_types_with_spaces(
    "<?php declare ( strict_types = 0 ) ; return __DIR__;",
    "ROOT/config"
)]
#[case::dirname("<?php return dirname(__DIR__) . '/a';", "ROOT/a")]
#[case::global_dirname("<?php return \\dirname(__DIR__ . '/x');", "ROOT/config")]
#[case::levels("<?php return dirname(__FILE__, 2);", "ROOT")]
#[case::levels_with_comma("<?php return dirname('a/b/c', 1,);", "a/b")]
#[case::too_many_levels("<?php return dirname('/a/b', 9);", "/")]
fn paths(#[case] source: &str, #[case] expected: &str) -> TestResult {
    let (returned, root) = include(source)?;
    let expected = Value::string(expected.replace("ROOT", &root));
    assert_eq!(returned, Ok(Returned::Value(expected)));
    Ok(())
}

#[rstest]
#[case::ticks("<?php declare(ticks=1); return 1;", 15)]
#[case::zero_levels("<?php return dirname('a', 0);", 28)]
#[case::constant("<?php return DIRECTORY_SEPARATOR;", 14)]
fn refused(#[case] source: &str, #[case] column: usize) -> TestResult {
    let (returned, _) = include(source)?;
    assert_eq!(returned.map_err(|e| (e.line, e.column)), Err((1, column)));
    Ok(())
}

#[test]
fn a_source_without_a_file_has_no_directory() {
    assert!(php_file::evaluate(b"<?php return __DIR__;").is_err());
}

#[test]
fn a_file_that_is_not_there() {
    assert!(php_file::evaluate_file(b"/no/such/file.php").is_err());
}
