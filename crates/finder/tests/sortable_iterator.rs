//! SortableIteratorTest.php at symfony/finder
//! 56d63a0e663c8369e06d3a53db022426afc9246a. Names and assertions are
//! PHPUnit's; the provider's rows (sort constants and a closure) are
//! written out and run in upstream's order on one fixture tree, since the
//! time-based rows change the files the later rows read. As upstream, the
//! accessed- and changed-time rows are not checked on Windows (Windows
//! has no inode change time, and its access times are not updated the
//! same way).
//!
//! Upstream: symfony/finder Tests/Iterator/SortableIteratorTest.php
#![allow(
    clippy::too_many_lines,
    reason = "test code ports PHPUnit tests and helpers as they are"
)]

use std::fs;
use std::sync::Arc;
use std::thread::sleep;
use std::time::Duration;

use common::fixture::{
    FILES, assert_ordered_iterator, assert_ordered_iterator_for_groups, infos, real_fixture,
    remove_dir, symlink, temp_root, to_absolute, touch,
};
use php2rs_rustfony_finder::SplFileInfo;
use php2rs_rustfony_finder::iterator::{Sort, SortableIterator};
use php2rs_rustfony_finder::php::strcmp;

use crate::common;

#[test]
fn testConstructor() {
    let e = Sort::from_int(-255).err();
    assert!(
        e.is_some_and(|e| e.is_instance_of("InvalidArgumentException")),
        "__construct() throws an \\InvalidArgumentException exception if the mode is not valid"
    );
}

fn abs(tmp: &str, files: &[&str]) -> Vec<String> {
    to_absolute(tmp, files)
}

#[test]
fn testAccept() {
    let tmp = real_fixture("SortableIteratorTest", false);
    let sort_by_name = [
        ".bar",
        ".foo",
        ".foo/.bar",
        ".foo/bar",
        ".git",
        "Zephire.php",
        "foo",
        "foo bar",
        "foo/bar.tmp",
        "qux",
        "qux/baz_100_1.py",
        "qux/baz_1_2.py",
        "qux_0_1.php",
        "qux_1000_1.php",
        "qux_1002_0.php",
        "qux_10_2.php",
        "qux_12_0.php",
        "qux_2_0.php",
        "test.php",
        "test.py",
        "toto",
        "toto/.git",
        "toto/foo",
        "zebulon.php",
    ];
    let sort_by_type = [
        ".foo",
        ".git",
        "foo",
        "qux",
        "toto",
        "toto/.git",
        "toto/foo",
        ".bar",
        ".foo/.bar",
        ".foo/bar",
        "Zephire.php",
        "foo bar",
        "foo/bar.tmp",
        "qux/baz_100_1.py",
        "qux/baz_1_2.py",
        "qux_0_1.php",
        "qux_1000_1.php",
        "qux_1002_0.php",
        "qux_10_2.php",
        "qux_12_0.php",
        "qux_2_0.php",
        "test.php",
        "test.py",
        "zebulon.php",
    ];
    let sort_by_accessed_time: Vec<Vec<&str>> = vec![
        // For these two files the access time was set to 2005-10-15
        vec!["foo/bar.tmp", "test.php"],
        // These files were created more or less at the same time
        vec![
            ".git",
            ".foo",
            ".foo/.bar",
            ".foo/bar",
            "test.py",
            "Zephire.php",
            "foo",
            "toto",
            "toto/.git",
            "toto/foo",
            "foo bar",
            "qux",
            "qux/baz_100_1.py",
            "qux/baz_1_2.py",
            "qux_0_1.php",
            "qux_1000_1.php",
            "qux_1002_0.php",
            "qux_10_2.php",
            "qux_12_0.php",
            "qux_2_0.php",
            "zebulon.php",
        ],
        // This file was accessed after sleeping for 1 sec
        vec![".bar"],
    ];
    let same_time = vec![
        ".git",
        ".foo",
        ".foo/.bar",
        ".foo/bar",
        ".bar",
        "Zephire.php",
        "foo",
        "foo/bar.tmp",
        "toto",
        "toto/.git",
        "toto/foo",
        "foo bar",
        "qux",
        "qux/baz_100_1.py",
        "qux/baz_1_2.py",
        "qux_0_1.php",
        "qux_1000_1.php",
        "qux_1002_0.php",
        "qux_10_2.php",
        "qux_12_0.php",
        "qux_2_0.php",
        "zebulon.php",
    ];
    let sort_by_changed_time = vec![same_time.clone(), vec!["test.php"], vec!["test.py"]];
    let sort_by_modified_time = vec![same_time, vec!["test.php"], vec!["test.py"]];
    let sort_by_name_natural = [
        ".bar",
        ".foo",
        ".foo/.bar",
        ".foo/bar",
        ".git",
        "Zephire.php",
        "foo",
        "foo/bar.tmp",
        "foo bar",
        "qux",
        "qux/baz_1_2.py",
        "qux/baz_100_1.py",
        "qux_0_1.php",
        "qux_2_0.php",
        "qux_10_2.php",
        "qux_12_0.php",
        "qux_1000_1.php",
        "qux_1002_0.php",
        "test.php",
        "test.py",
        "toto",
        "toto/.git",
        "toto/foo",
        "zebulon.php",
    ];
    let custom_comparison = sort_by_name;

    let inner = || infos(&to_absolute(&tmp, &FILES));
    let groups = |g: &[Vec<&str>]| g.iter().map(|g| abs(&tmp, g)).collect::<Vec<_>>();
    let write =
        |file: &str| fs::write(format!("{tmp}/{file}"), "foo").unwrap_or_else(|e| panic!("{e}"));

    // SORT_BY_NAME
    assert_ordered_iterator(
        abs(&tmp, &sort_by_name),
        SortableIterator::new(inner(), Sort::Name, false).get_iterator(),
    );
    // SORT_BY_TYPE
    assert_ordered_iterator(
        abs(&tmp, &sort_by_type),
        SortableIterator::new(inner(), Sort::Type, false).get_iterator(),
    );
    // SORT_BY_ACCESSED_TIME
    touch(&format!("{tmp}/.git"), Some(std::time::SystemTime::now()));
    sleep(Duration::from_secs(1));
    touch(&format!("{tmp}/.bar"), Some(std::time::SystemTime::now()));
    if !cfg!(windows) {
        assert_ordered_iterator_for_groups(
            groups(&sort_by_accessed_time),
            SortableIterator::new(inner(), Sort::AccessedTime, false).get_iterator(),
        );
    }
    // SORT_BY_CHANGED_TIME
    sleep(Duration::from_secs(1));
    write("test.php");
    sleep(Duration::from_secs(1));
    write("test.py");
    if !cfg!(windows) {
        assert_ordered_iterator_for_groups(
            groups(&sort_by_changed_time),
            SortableIterator::new(inner(), Sort::ChangedTime, false).get_iterator(),
        );
    }
    // SORT_BY_MODIFIED_TIME
    write("test.php");
    sleep(Duration::from_secs(1));
    write("test.py");
    assert_ordered_iterator_for_groups(
        groups(&sort_by_modified_time),
        SortableIterator::new(inner(), Sort::ModifiedTime, false).get_iterator(),
    );
    // SORT_BY_NAME_NATURAL
    assert_ordered_iterator(
        abs(&tmp, &sort_by_name_natural),
        SortableIterator::new(inner(), Sort::NameNatural, false).get_iterator(),
    );
    // a callback
    let callback = Sort::Callback(Arc::new(|a: &SplFileInfo, b: &SplFileInfo| {
        strcmp(
            &a.get_real_path().unwrap_or_default(),
            &b.get_real_path().unwrap_or_default(),
        )
    }));
    assert_ordered_iterator(
        abs(&tmp, &custom_comparison),
        SortableIterator::new(inner(), callback, false).get_iterator(),
    );
    remove_dir(&tmp);
}

/// Each row: the sort, the reverse order, and the expected keys.
fn provideStableSortModes() -> Vec<(Sort, bool, [&'static str; 5])> {
    let rows = [
        (Sort::Name, ["upper", "lower", "b", "number10", "number2"]),
        (
            Sort::NameNatural,
            ["upper", "lower", "b", "number2", "number10"],
        ),
        (
            Sort::NameCaseInsensitive,
            ["lower", "upper", "b", "number10", "number2"],
        ),
        (
            Sort::NameNaturalCaseInsensitive,
            ["lower", "upper", "b", "number2", "number10"],
        ),
        (
            Sort::Extension,
            ["lower", "upper", "b", "number10", "number2"],
        ),
    ];
    let reversed = [
        ["number2", "number10", "b", "lower", "upper"],
        ["number10", "number2", "b", "lower", "upper"],
        ["number2", "number10", "b", "lower", "upper"],
        ["number10", "number2", "b", "lower", "upper"],
        ["number10", "number2", "lower", "upper", "b"],
    ];
    rows.into_iter()
        .zip(reversed)
        .flat_map(|((sort, keys), reversed)| [(sort.clone(), false, keys), (sort, true, reversed)])
        .collect()
}

/// The iterator gives files without keys: the test finds a key by the
/// file's path name.
#[test]
fn testSortingPreservesKeysAndEqualValueOrder() {
    let tmp = temp_root();
    let files = [
        ("lower", "a.php"),
        ("number10", "file10.txt"),
        ("upper", "A.php"),
        ("number2", "file2.txt"),
        ("b", "b.php"),
    ];
    for (mode, reverse, expected_keys) in provideStableSortModes() {
        // no such files: where the file system ignores case, "a.php" and
        // "A.php" of a real directory are one file
        let paths = files.map(|(_, path)| format!("{tmp}/symfony-finder-no-such-directory/{path}"));
        let sorted: Vec<&str> = SortableIterator::new(infos(&paths), mode.clone(), reverse)
            .get_iterator()
            .map(|f| {
                let f = f.unwrap();
                let name = f.get_filename();
                files.iter().find(|(_, p)| p.as_bytes() == name).unwrap().0
            })
            .collect();
        assert_eq!(expected_keys.to_vec(), sorted, "{mode:?} {reverse}");
    }
}

/// As above, without keys: a file that comes twice is kept twice.
#[test]
fn testSortingPreservesRepeatedIteratorKeys() {
    let tmp = temp_root();
    let [a, b] = ["a.php", "b.php"].map(|f| format!("{tmp}/{f}"));
    assert_ordered_iterator(
        vec![a.clone(), a.clone(), b.clone()],
        SortableIterator::new(infos(&[b, a.clone(), a]), Sort::Name, false).get_iterator(),
    );
}

/// A new, empty directory with the files `a`, `b` and `c`.
fn symlink_dir(name: &str) -> String {
    let tmp = format!("{}/symfony_finder_sort_{name}", temp_root());
    remove_dir(&tmp);
    fs::create_dir(&tmp).unwrap_or_else(|e| panic!("mkdir {tmp}: {e}"));
    for file in ["a", "b", "c"] {
        touch(&format!("{tmp}/{file}"), None);
    }
    tmp
}

#[test]
fn testRepeatedIterationReadsCurrentSymlinkTarget() {
    let tmp = symlink_dir("repeated");
    let path = |f: &str| format!("{tmp}/{f}");
    let link = path("link");
    if symlink(&path("a"), &link).is_none() {
        return;
    }
    let files = [link.clone(), path("b")];
    let iterator = || SortableIterator::new(infos(&files), Sort::Name, false).get_iterator();
    assert_ordered_iterator(vec![link.clone(), path("b")], iterator());

    fs::remove_file(&link).unwrap_or_else(|e| panic!("{e}"));
    assert!(symlink(&path("c"), &link).is_some());
    assert_ordered_iterator(vec![path("b"), link], iterator());
    remove_dir(&tmp);
}

#[test]
fn testSortingObservesSymlinkChangedByInputIterator() {
    let tmp = symlink_dir("input");
    let path = |f: &str| format!("{tmp}/{f}");
    let (link, b, c) = (path("link"), path("b"), path("c"));
    if symlink(&path("a"), &link).is_none() {
        return;
    }
    let expected = vec![b.clone(), link.clone()];
    let mut step = 0;
    let files = std::iter::from_fn(move || {
        step += 1;
        let file = match step {
            1 => &link,
            2 => {
                fs::remove_file(&link).unwrap_or_else(|e| panic!("{e}"));
                assert!(symlink(&c, &link).is_some());
                &b
            }
            _ => return None,
        };
        Some(Ok(SplFileInfo::from_path(file.as_bytes().to_vec())))
    });
    assert_ordered_iterator(
        expected,
        SortableIterator::new(files, Sort::Name, false).get_iterator(),
    );
    remove_dir(&tmp);
}
