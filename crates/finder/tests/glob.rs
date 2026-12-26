//! GlobTest.php at symfony/finder
//! 56d63a0e663c8369e06d3a53db022426afc9246a. Names and assertions are
//! PHPUnit's; `preg_match` is pcre.rs.
//!
//! Upstream: symfony/finder Tests/GlobTest.php

use common::TestResult;
use php2rs_rustfony_finder::Glob;
use php2rs_rustfony_finder::pcre::Pcre;

use crate::common;

fn to_regex(glob: &str) -> String {
    to_regex_with(glob, true, true, Some(b'#'))
}

#[expect(
    clippy::fn_params_excessive_bools,
    reason = "forwards Glob::toRegex()'s flags"
)]
fn to_regex_with(glob: &str, dot: bool, slash: bool, delimiter: Option<u8>) -> String {
    String::from_utf8_lossy(&Glob::to_regex(glob.as_bytes(), dot, slash, delimiter)).into_owned()
}

fn preg_match(regex: &str, subject: &str) -> Result<i32, Box<dyn std::error::Error + Send + Sync>> {
    Ok(i32::from(
        Pcre::new(regex.as_bytes())?.is_match(subject.as_bytes())?,
    ))
}

#[test]
fn testGlobToRegexDelimiters() -> TestResult {
    assert_eq!(r"#^(?=[^\.])\#$#", to_regex("#"));
    assert_eq!(r"#^\.[^/]*$#", to_regex(".*"));
    assert_eq!(r"^\.[^/]*$", to_regex_with(".*", true, true, None));
    assert_eq!(r"/^\.[^\/]*$/", to_regex_with(".*", true, true, Some(b'/')));

    for delimiter in ['/', '#', '~'] {
        let regex = |glob: &str| to_regex_with(glob, true, true, u8::try_from(delimiter).ok());
        assert_eq!(1, preg_match(&regex("*.php"), "a.php")?);
        assert_eq!(0, preg_match(&regex("*.php"), "a/b.php")?);
        assert_eq!(1, preg_match(&regex("?.php"), "a.php")?);
        assert_eq!(0, preg_match(&regex("?.php"), "/.php")?);
        assert_eq!(1, preg_match(&regex("**/*.php"), "a/b.php")?);
        let glob = format!("a{delimiter}[bc]");
        assert_eq!(1, preg_match(&regex(&glob), &format!("a{delimiter}c"))?);
    }
    Ok(())
}

#[test]
fn testGlobToRegexBracketExpressions() -> TestResult {
    let regex = to_regex("a[*?]");
    assert_eq!(1, preg_match(&regex, "a*")?);
    assert_eq!(1, preg_match(&regex, "a?")?);
    assert_eq!(0, preg_match(&regex, "ab")?);
    assert_eq!(0, preg_match(&regex, "a]")?);

    let regex = to_regex(r"[a\-c]");
    assert_eq!(1, preg_match(&regex, "-")?);
    assert_eq!(1, preg_match(&regex, "c")?);
    assert_eq!(0, preg_match(&regex, "b")?);

    assert_eq!(r"#^(?=[^\.])file[0-9]\.txt$#", to_regex("file[0-9].txt"));
    assert_eq!(r"#^(?=[^\.])[[:alpha:]]$#", to_regex("[[:alpha:]]"));
    Ok(())
}

#[test]
fn testGlobToRegexDoubleStarMatchesRootFiles() -> TestResult {
    let regex = to_regex("**/*.txt");
    assert_eq!(1, preg_match(&regex, "file.txt")?);
    assert_eq!(1, preg_match(&regex, "foo/file.txt")?);
    assert_eq!(1, preg_match(&regex, "foo/bar/baz.txt")?);
    assert_eq!(1, preg_match(&regex, "/foo/bar.txt")?);
    assert_eq!(0, preg_match(&regex, "./foo/bar.txt")?);
    assert_eq!(0, preg_match(&regex, "foo/.bar/bar.txt")?);
    assert_eq!(0, preg_match(&regex, ".file.txt")?);
    assert_eq!(0, preg_match(&regex, "foo/bar/baz.php")?);

    let regex = to_regex_with("**/*.txt", false, true, Some(b'#'));
    assert_eq!(1, preg_match(&regex, "./foo/bar.txt")?);
    assert_eq!(1, preg_match(&regex, "foo/.bar/bar.txt")?);
    assert_eq!(1, preg_match(&regex, ".file.txt")?);
    Ok(())
}

#[test]
fn testGlobToRegexMergesConsecutiveStarsWhenWildcardsCrossSlashes() {
    assert_eq!(
        r"#^(?=[^\.])/?(?=[^\.]).*/(?=[^\.])controllers\.json$#",
        to_regex_with("**/controllers.json", true, false, Some(b'#'))
    );
    assert_eq!(
        r"#^(?=[^\.])foo/(?=[^\.]).*/(?=[^\.])bar$#",
        to_regex_with("foo/**/bar", true, false, Some(b'#'))
    );
    assert_eq!(
        r"#^(?=[^\.]).*$#",
        to_regex_with("**", true, false, Some(b'#'))
    );
    assert_eq!(
        r"#^(?=[^\.])a\*.*$#",
        to_regex_with(r"a\**", true, false, Some(b'#'))
    );
}

#[test]
fn testGlobToRegexEscapedBrackets() -> TestResult {
    let regex = to_regex(r"file\[1\].txt");
    assert_eq!(r"#^(?=[^\.])file\[1\]\.txt$#", regex);
    assert_eq!(1, preg_match(&regex, "file[1].txt")?);
    assert_eq!(0, preg_match(&regex, "file1.txt")?);
    assert_eq!(1, preg_match(&to_regex(r"a\[b"), "a[b")?);
    assert_eq!(1, preg_match(&to_regex("file[0-9].txt"), "file1.txt")?);

    let regex = to_regex(r"[a\]]");
    assert_eq!(1, preg_match(&regex, "]")?);
    assert_eq!(0, preg_match(&regex, "a]")?);
    Ok(())
}

#[test]
fn testGlobToRegexUnclosedBrackets() -> TestResult {
    assert_eq!(r"#^(?=[^\.])a\[b$#", to_regex("a[b"));
    assert_eq!(r"#^(?=[^\.])\[]$#", to_regex("[]"));
    assert_eq!(r"#^(?=[^\.])\[a\]$#", to_regex(r"[a\]"));
    assert_eq!(r"#^(?=[^\.])\[a\[b$#", to_regex("[a[b"));
    assert_eq!(r"#^(?=[^\.])\[[^/]*\.txt$#", to_regex("[*.txt"));
    assert_eq!(1, preg_match(&to_regex("a[b"), "a[b")?);
    assert_eq!(1, preg_match(&to_regex("[]"), "[]")?);
    assert_eq!(1, preg_match(&to_regex("[*.txt"), "[foo.txt")?);
    assert_eq!(0, preg_match(&to_regex("[*.txt"), "^.txt")?);
    assert_eq!(r"#^(?=[^\.])[]]$#", to_regex("[]]"));
    assert_eq!(r"#^(?=[^\.])[a[]$#", to_regex("[a[]"));
    Ok(())
}

#[test]
fn testGlobToRegexBracketsAfterAnUnclosedOne() -> TestResult {
    let regex = to_regex("[[:alpha:]");
    assert_eq!(r"#^(?=[^\.])\[[\:alpha\:]$#", regex);
    assert_eq!(1, preg_match(&regex, "[:")?);
    assert_eq!(1, preg_match(&regex, "[a")?);
    assert_eq!(0, preg_match(&regex, "[z")?);
    assert_eq!(0, preg_match(&regex, "[[:alpha:]")?);

    let regex = to_regex("[[:alpha:]/]");
    assert_eq!(r"#^(?=[^\.])\[[\:alpha\:]/(?=[^\.])]$#", regex);
    assert_eq!(1, preg_match(&regex, "[a/]")?);
    assert_eq!(0, preg_match(&regex, "[z/]")?);
    Ok(())
}

#[test]
fn testGlobToRegexBracketWithSlash() -> TestResult {
    for (glob, subject, expected) in [
        ("a[/]b", "a[/]b", 1),
        ("a[/]b", "a/b", 0),
        ("[/]", "[/]", 1),
        ("[a/b]", "[a/b]", 1),
        ("x[y/z]w", "x[y/z]w", 1),
        ("x[y/z]w", "xzw", 0),
        ("[a[/]", "[a[/]", 1),
        ("[a/b][c]", "[a/b]c", 1),
        ("[a/b][c]", "[a/b]d", 0),
        ("[*/]x", "[foo/]x", 1),
        ("[*/]x", "[foo/bar/]x", 0),
    ] {
        assert_eq!(expected, preg_match(&to_regex(glob), subject)?, "{glob}");
    }
    Ok(())
}

#[test]
fn testGlobToRegexColonsAreNotAPosixClass() -> TestResult {
    let regex = to_regex("[:alpha:]");
    assert_eq!(r"#^(?=[^\.])[\:alpha\:]$#", regex);
    assert_eq!(1, preg_match(&regex, ":")?);
    assert_eq!(1, preg_match(&regex, "a")?);
    assert_eq!(0, preg_match(&regex, "z")?);

    let regex = to_regex("[[:alpha:]]");
    assert_eq!(r"#^(?=[^\.])[[:alpha:]]$#", regex);
    assert_eq!(1, preg_match(&regex, "z")?);
    assert_eq!(0, preg_match(&regex, ":")?);
    Ok(())
}

#[test]
fn testGlobToRegexBracketExpressionPcreRejects() -> TestResult {
    let regex = to_regex("[[-?]");
    assert_eq!(r"#^(?=[^\.])(?!)$#", regex);
    for subject in ["[", "?", "[[-?]"] {
        assert_eq!(0, preg_match(&regex, subject)?);
    }
    Ok(())
}

#[test]
fn testGlobToRegexUnclosedCurlies() -> TestResult {
    assert_eq!(r"#^(?=[^\.])a\{b$#", to_regex("a{b"));
    assert_eq!(r"#^(?=[^\.])\{a,b$#", to_regex("{a,b"));
    assert_eq!(r"#^(?=[^\.])\{a,(b|c)$#", to_regex("{a,{b,c}"));
    assert_eq!(r"#^(?=[^\.])\{a(b|c)$#", to_regex("{a{b,c}"));
    assert_eq!(r"#^(?=[^\.])\{(a)$#", to_regex("{{a}"));
    assert_eq!(r"#^(?=[^\.])\{[^/]*$#", to_regex("{*"));
    assert_eq!(1, preg_match(&to_regex("a{b"), "a{b")?);
    assert_eq!(1, preg_match(&to_regex("{a,{b,c}"), "{a,c")?);
    assert_eq!(r"#^(?=[^\.])(a|b)}$#", to_regex("{a,b}}"));
    assert_eq!(r"#^(?=[^\.])a,b$#", to_regex("a,b"));
    Ok(())
}

#[test]
fn testGlobToRegexCurliesInsideBrackets() -> TestResult {
    assert_eq!(r"#^(?=[^\.])[{]$#", to_regex("[{]"));
    assert_eq!(r"#^(?=[^\.])[{}]$#", to_regex("[{}]"));
    assert_eq!(r"#^(?=[^\.])(a|[{])$#", to_regex("{a,[{]}"));
    assert_eq!(r"#^(?=[^\.])([a{]a)$#", to_regex("{[a{]a}"));
    assert_eq!(r"#^(?=[^\.])(a|[,])$#", to_regex("{a,[,]}"));
    assert_eq!(r"#^(?=[^\.])(a|\[b)$#", to_regex("{a,[b}"));
    assert_eq!(1, preg_match(&to_regex("[{}]"), "}")?);
    assert_eq!(0, preg_match(&to_regex("[{}]"), "(")?);
    assert_eq!(1, preg_match(&to_regex("[{-}]"), "|")?);
    Ok(())
}

#[test]
fn testGlobToRegexNegatedBracketExpressions() -> TestResult {
    for glob in ["[!a].php", "[^a].php"] {
        let regex = to_regex(glob);
        for (expected, subject) in [(1, "b.php"), (1, "!.php"), (1, "^.php"), (0, "a.php")] {
            assert_eq!(expected, preg_match(&regex, subject)?, "{glob} {subject}");
        }
    }

    let regex = to_regex("a[!b]c");
    assert_eq!(1, preg_match(&regex, "a-c")?);
    assert_eq!(0, preg_match(&regex, "abc")?);
    assert_eq!(0, preg_match(&regex, "a/c")?);
    let regex = to_regex_with("a[!b]c", true, false, Some(b'#'));
    assert_eq!(1, preg_match(&regex, "a/c")?);

    let regex = to_regex("[!]a-]");
    for (expected, subject) in [(1, "b"), (0, "]"), (0, "a"), (0, "-")] {
        assert_eq!(expected, preg_match(&regex, subject)?, "{subject}");
    }

    assert_eq!(1, preg_match(&to_regex("[!]"), "[!]")?);
    assert_eq!(0, preg_match(&to_regex("[!]"), "!")?);
    assert_eq!(0, preg_match(&to_regex("[^]"), "^")?);
    assert_eq!(1, preg_match(&to_regex(r"[\!a]"), "!")?);
    assert_eq!(
        r"/^(?!\/)[^a-c]$/",
        to_regex_with("[!a-c]", false, true, Some(b'/'))
    );
    assert_eq!(
        r"#^[^\^]$#",
        to_regex_with("[^^]", false, false, Some(b'#'))
    );
    Ok(())
}
