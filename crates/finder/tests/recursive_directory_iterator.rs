//! RecursiveDirectoryIteratorTest.php at symfony/finder
//! 56d63a0e663c8369e06d3a53db022426afc9246a. Names and assertions are
//! PHPUnit's. testRewindOnFtp and testSeekOnFtp are network integration
//! tests on PHP's ftp:// wrapper (`n/a` in the manifest).
//!
//! Upstream: symfony/finder Tests/Iterator/RecursiveDirectoryIteratorTest.php

use common::TestResult;
use common::fixture::upstream_tests;
use php2rs_rustfony_finder::iterator::{Flags, RecursiveDirectoryIterator};

use crate::common;

#[test]
fn testTrailingDirectorySeparatorIsStripped() -> TestResult {
    let fixtures_directory = format!("{}/Iterator/../Fixtures/", upstream_tests());
    let mut actual = Vec::new();
    for file in
        RecursiveDirectoryIterator::new(fixtures_directory.as_bytes(), Flags::default(), false)?
    {
        actual.push(String::from_utf8_lossy(file?.get_pathname()).into_owned());
    }
    actual.sort();
    let expected: Vec<String> = [
        ".dot",
        "A",
        "copy",
        "dolor.txt",
        "gitignore",
        "ipsum.txt",
        "lorem.txt",
        "one",
        "r+e.gex[c]a(r)s",
        "with space",
    ]
    .iter()
    .map(|f| format!("{fixtures_directory}{f}"))
    .collect();
    assert_eq!(expected, actual);
    Ok(())
}
