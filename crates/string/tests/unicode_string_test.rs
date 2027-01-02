//! Port of symfony/string's `UnicodeStringTest`: `AbstractAsciiTestCase`'s and
//! `AbstractUnicodeTestCase`'s tests on `UnicodeString` with
//! `UnicodeStringTest`'s providers (`tests/data/unicode_string_test.json`),
//! and `UnicodeStringTest`'s own tests.
//!
//! Upstream: symfony/string Tests/UnicodeStringTest.php

use crate::common;

ascii_tests!(
    php2rs_rustfony_string::UnicodeString,
    include_str!("data/unicode_string_test.json"),
    normalize: |s: &S, form: i64| -> S { common::UnicodeMethods::normalize_form(s, form) }
);
unicode_tests!();

#[test]
fn testCreateFromString() {
    run_testCreateFromString();
}

#[test]
fn testCreateFromEmptyString() {
    run_testCreateFromEmptyString();
}

#[test]
fn testBytesAt() {
    run_testBytesAt();
}

#[test]
fn testContainsAny() {
    run_testContainsAny();
}

#[test]
fn testContainsAnyIgnoreCase() {
    run_testContainsAnyIgnoreCase();
}

#[test]
fn testUnwrap() {
    run_testUnwrap();
}

#[test]
fn testWordwrap() {
    run_testWordwrap();
}

#[test]
fn testWrap() {
    run_testWrap();
}

#[test]
fn testLength() {
    run_testLength();
}

#[test]
fn testIndexOf() {
    run_testIndexOf();
}

#[test]
fn testIndexOfIgnoreCase() {
    run_testIndexOfIgnoreCase();
}

#[test]
fn testIndexOfLast() {
    run_testIndexOfLast();
}

#[test]
fn testIndexOfLastIgnoreCase() {
    run_testIndexOfLastIgnoreCase();
}

#[test]
fn testSplit() {
    run_testSplit();
}

#[test]
fn testInvalidChunkLength() {
    run_testInvalidChunkLength();
}

#[test]
fn testChunk() {
    run_testChunk();
}

#[test]
fn testLower() {
    run_testLower();
}

#[test]
fn testUpper() {
    run_testUpper();
}

#[test]
fn testTitle() {
    run_testTitle();
}

#[test]
fn testSlice() {
    run_testSlice();
}

#[test]
fn testSplice() {
    run_testSplice();
}

#[test]
fn testAppend() {
    run_testAppend();
}

#[test]
fn testPrepend() {
    run_testPrepend();
}

#[test]
fn testTrim() {
    run_testTrim();
}

#[test]
fn testTrimPrefix() {
    run_testTrimPrefix();
}

#[test]
fn testTrimStart() {
    run_testTrimStart();
}

#[test]
fn testTrimSuffix() {
    run_testTrimSuffix();
}

#[test]
fn testTrimEnd() {
    run_testTrimEnd();
}

#[test]
fn testBeforeAfter() {
    run_testBeforeAfter();
}

#[test]
fn testBeforeAfterIgnoreCase() {
    run_testBeforeAfterIgnoreCase();
}

#[test]
fn testBeforeAfterLast() {
    run_testBeforeAfterLast();
}

#[test]
fn testBeforeAfterLastIgnoreCase() {
    run_testBeforeAfterLastIgnoreCase();
}

#[test]
fn testFolded() {
    run_testFolded();
}

#[test]
fn testReplace() {
    run_testReplace();
}

#[test]
fn testReplaceMatches() {
    run_testReplaceMatches();
}

#[test]
fn testReplaceMatchesForwardsErrorsOfTheCallbackToThePreviousHandler() {
    run_testReplaceMatchesForwardsErrorsOfTheCallbackToThePreviousHandler();
}

#[test]
fn testReplaceMatchesLeavesErrorsOfTheCallbackToPhpWithoutPreviousHandler() {
    run_testReplaceMatchesLeavesErrorsOfTheCallbackToPhpWithoutPreviousHandler();
}

#[test]
fn testReplaceMatchesWithInvalidPattern() {
    run_testReplaceMatchesWithInvalidPattern();
}

#[test]
fn testReplaceIgnoreCase() {
    run_testReplaceIgnoreCase();
}

#[test]
fn testCamel() {
    run_testCamel();
}

#[test]
fn testSnake() {
    run_testSnake();
}

#[test]
fn testKebab() {
    run_testKebab();
}

#[test]
fn testPascal() {
    run_testPascal();
}

#[test]
fn testStartsWith() {
    run_testStartsWith();
}

#[test]
fn testStartsWithIgnoreCase() {
    run_testStartsWithIgnoreCase();
}

#[test]
fn testEndsWith() {
    run_testEndsWith();
}

#[test]
fn testEndsWithIgnoreCase() {
    run_testEndsWithIgnoreCase();
}

#[test]
fn testEnsureStart() {
    run_testEnsureStart();
}

#[test]
fn testEnsureStartIgnoreCase() {
    run_testEnsureStartIgnoreCase();
}

#[test]
fn testEnsureEnd() {
    run_testEnsureEnd();
}

#[test]
fn testEnsureEndIgnoreCase() {
    run_testEnsureEndIgnoreCase();
}

#[test]
fn testCollapseWhitespace() {
    run_testCollapseWhitespace();
}

#[test]
fn testEqualsTo() {
    run_testEqualsTo();
}

#[test]
fn testEqualsToIgnoreCase() {
    run_testEqualsToIgnoreCase();
}

#[test]
fn testIsEmpty() {
    run_testIsEmpty();
}

#[test]
fn testJoin() {
    run_testJoin();
}

#[test]
fn testJoinWithLastGlue() {
    run_testJoinWithLastGlue();
}

#[test]
fn testRepeat() {
    run_testRepeat();
}

#[test]
fn testPadBoth() {
    run_testPadBoth();
}

#[test]
fn testPadEnd() {
    run_testPadEnd();
}

#[test]
fn testPadStart() {
    run_testPadStart();
}

#[test]
fn testTruncate() {
    run_testTruncate();
}

#[test]
fn testToString() {
    run_testToString();
}

#[test]
fn testReverse() {
    run_testReverse();
}

#[test]
fn testWidth() {
    run_testWidth();
}

#[test]
fn testToByteString() {
    run_testToByteString();
}

#[test]
fn testCreateFromStringWithInvalidUtf8Input() {
    run_testCreateFromStringWithInvalidUtf8Input();
}

#[test]
fn testCodePointsAt() {
    run_testCodePointsAt();
}

#[test]
fn testTrimWithInvalidUtf8CharList() {
    run_testTrimWithInvalidUtf8CharList();
}

#[test]
fn testTrimStartWithInvalidUtf8CharList() {
    run_testTrimStartWithInvalidUtf8CharList();
}

#[test]
fn testTrimEndWithInvalidUtf8CharList() {
    run_testTrimEndWithInvalidUtf8CharList();
}

#[test]
fn testAppendInvalidUtf8String() {
    run_testAppendInvalidUtf8String();
}

#[test]
fn testPrependInvalidUtf8String() {
    run_testPrependInvalidUtf8String();
}

#[test]
fn testReplaceWithInvalidUtf8Pattern() {
    run_testReplaceWithInvalidUtf8Pattern();
}

#[test]
fn testReplaceWithInvalidUtf8PatternReplacement() {
    run_testReplaceWithInvalidUtf8PatternReplacement();
}

#[test]
fn testSpliceMultibyte() {
    run_testSpliceMultibyte();
}

use php2rs_rustfony_string::UnicodeString;

#[test]
fn testTrimPrefixNormalization() {
    // "é" in NFC (\xC3\xA9) vs NFD (\x65\xCC\x81); the provider's
    // UnicodeString, array and Stringable rows are the same prefix
    let (nfc, nfd) = ("\u{E9}", "e\u{301}");
    let str = UnicodeString::new(&format!("{nfc}abc"));
    assert_eq!(
        b"abc",
        str.trim_prefix(nfd).unwrap().as_bytes(),
        "nfc_string_nfd_prefix"
    );
    let str = UnicodeString::new(&format!("{nfd}abc"));
    assert_eq!(
        b"abc",
        str.trim_prefix(nfc).unwrap().as_bytes(),
        "nfd_string_nfc_prefix"
    );
    let str = UnicodeString::new(&format!("{nfc}abc"));
    assert_eq!(
        b"abc",
        str.trim_prefix(&UnicodeString::new(nfd))
            .unwrap()
            .as_bytes(),
        "abstract_string"
    );
    assert_eq!(b"abc", str.trim_prefix([nfd]).unwrap().as_bytes(), "array");
    assert_eq!(
        b"abc",
        str.trim_prefix(nfd.to_owned()).unwrap().as_bytes(),
        "stringable"
    );
}

#[test]
fn testTrimSuffixNormalization() {
    let (nfc, nfd) = ("\u{E9}", "e\u{301}");
    let str = UnicodeString::new(&format!("abc{nfd}"));
    assert_eq!(
        b"abc",
        str.trim_suffix(nfd).unwrap().as_bytes(),
        "nfc_string_nfd_prefix"
    );
    let str = UnicodeString::new(&format!("abc{nfc}"));
    assert_eq!(
        b"abc",
        str.trim_suffix(nfc).unwrap().as_bytes(),
        "nfd_string_nfc_prefix"
    );
    let str = UnicodeString::new(&format!("abc{nfd}"));
    assert_eq!(
        b"abc",
        str.trim_suffix(&UnicodeString::new(nfd))
            .unwrap()
            .as_bytes(),
        "abstract_string"
    );
    assert_eq!(b"abc", str.trim_suffix([nfd]).unwrap().as_bytes(), "array");
    assert_eq!(
        b"abc",
        str.trim_suffix(nfd.to_owned()).unwrap().as_bytes(),
        "stringable"
    );
}

#[test]
fn testAscii() {
    run_testAscii();
}

#[test]
fn testAsciiClosureRule() {
    run_testAsciiClosureRule();
}

#[test]
fn testLocaleLower() {
    run_testLocaleLower();
}

#[test]
fn testLocaleUpper() {
    run_testLocaleUpper();
}

#[test]
fn testLocaleTitle() {
    run_testLocaleTitle();
}

#[test]
fn testBeforeAndAfterLastWithMultipleNeedlesAndNegativeOffset() {
    run_testBeforeAndAfterLastWithMultipleNeedlesAndNegativeOffset();
}

#[test]
fn testSnakeWithLongUppercaseRun() {
    run_testSnakeWithLongUppercaseRun();
}

#[test]
fn testEnsureStartAndEndWithManyRepetitions() {
    run_testEnsureStartAndEndWithManyRepetitions();
}

#[test]
fn testReplaceDoesNotSplitGraphemeClustersAfterManyBytes() {
    let dashes = "-".repeat(257);

    let string = UnicodeString::new(&format!("{dashes}q\u{303}-q"));
    assert_eq!(
        format!("{dashes}q\u{303}-X").as_bytes(),
        string.replace(b"q", b"X").unwrap().as_bytes()
    );

    let string = UnicodeString::new(&format!("{dashes}\r\n-\r"));
    assert_eq!(
        format!("{dashes}\r\n-X").as_bytes(),
        string.replace(b"\r", b"X").unwrap().as_bytes()
    );
    assert_eq!(2, string.split_str(b"\r", i64::MAX).unwrap().len());
}

#[test]
fn testReplaceAndSplitDoNotDependOnTheDistanceToNonAsciiChars() {
    let short = UnicodeString::new("a\u{1}bab-\u{E9}");
    let long = UnicodeString::new(&format!("a\u{1}bab{}\u{E9}", "-".repeat(300)));

    let replaced = |string: &UnicodeString| string.replace(b"ab", b"X").unwrap().slice(0, Some(3));
    assert_eq!(replaced(&short).as_bytes(), replaced(&long).as_bytes());
    let count = |string: &UnicodeString| string.split_str(b"ab", i64::MAX).unwrap().len();
    assert_eq!(count(&short), count(&long));
}

#[test]
fn testReplaceAndSplitWithManyMatches() {
    let string = UnicodeString::new(&format!("\u{E9}{}\r\n", "@".repeat(100_000)));

    assert_eq!(
        format!("\u{E9}{}\r\n", " at ".repeat(100_000)).as_bytes(),
        string.replace(b"@", b" at ").unwrap().as_bytes()
    );
    assert_eq!(100_001, string.split_str(b"@", i64::MAX).unwrap().len());

    let string = UnicodeString::new(&"\u{E9}Q".repeat(50000)).ignore_case();

    assert_eq!(
        "\u{E9}-".repeat(50000).as_bytes(),
        string.replace(b"q", b"-").unwrap().as_bytes()
    );
    assert_eq!(50001, string.split_str(b"q", i64::MAX).unwrap().len());
}

#[test]
fn testEnsureStartOnNfdString() {
    let string = UnicodeString::new(&("\u{AC00}".repeat(3) + "x"))
        .normalize(4) // Normalizer::NFD
        .unwrap();

    assert_eq!(
        "\u{AC00}x".as_bytes(),
        string.ensure_start("\u{AC00}").unwrap().as_bytes()
    );
}

#[test]
fn testLowerWithRegexp() {
    run_testLowerWithRegexp();
}

#[test]
fn testUpperWithRegexp() {
    run_testUpperWithRegexp();
}

#[test]
fn testTitleWithRegexp() {
    run_testTitleWithRegexp();
}

#[test]
fn testTitleWithRegexpIgnoresAllWords() {
    run_testTitleWithRegexpIgnoresAllWords();
}

#[test]
fn testCaseWithInvalidRegexp() {
    run_testCaseWithInvalidRegexp();
}

#[test]
fn testLocaleLowerWithRegexp() {
    run_testLocaleLowerWithRegexp();
}

#[test]
fn testLocaleUpperWithRegexp() {
    run_testLocaleUpperWithRegexp();
}

#[test]
fn testLocaleTitleWithRegexp() {
    run_testLocaleTitleWithRegexp();
}

#[test]
fn testTrimPrefixGraphemeClusters() {
    let rows: [(&str, &str, &[&str]); 4] = [
        ("q\u{301}x", "q\u{301}x", &["q"]),
        ("x", "q\u{301}x", &["q\u{301}"]),
        ("\r\nx", "\r\nx", &["\r"]),
        ("x", "\r\nx", &["\r", "\r\n"]),
    ];
    for (expected, string, prefix) in rows {
        for string in [
            UnicodeString::new(string),
            UnicodeString::new(string).ignore_case(),
        ] {
            let trimmed = match prefix {
                [one] => string.trim_prefix(*one),
                many => string.trim_prefix(many),
            };
            assert_eq!(expected, trimmed.unwrap().as_str(), "{prefix:?}");
        }
    }
}

#[test]
fn testTrimSuffixGraphemeClusters() {
    let rows: [(&str, &str, &[&str]); 6] = [
        ("a\r\n", "a\r\n", &["\n"]),
        ("a", "a\r\n", &["\r\n"]),
        ("xq\u{301}", "xq\u{301}", &["\u{301}"]),
        (
            "\u{1F469}\u{200D}\u{2764}\u{FE0F}\u{200D}\u{1F469}",
            "\u{1F469}\u{200D}\u{2764}\u{FE0F}\u{200D}\u{1F469}",
            &["\u{1F469}"],
        ),
        (
            "\u{1F1EB}\u{1F1F7}\u{1F1EB}",
            "\u{1F1EB}\u{1F1F7}\u{1F1EB}",
            &["\u{1F1F7}\u{1F1EB}"],
        ),
        (
            "\u{1F1EB}\u{1F1F7}",
            "\u{1F1EB}\u{1F1F7}\u{1F1EB}",
            &["\u{1F1F7}\u{1F1EB}", "\u{1F1EB}"],
        ),
    ];
    for (expected, string, suffix) in rows {
        for string in [
            UnicodeString::new(string),
            UnicodeString::new(string).ignore_case(),
        ] {
            let trimmed = match suffix {
                [one] => string.trim_suffix(*one),
                many => string.trim_suffix(many),
            };
            assert_eq!(expected, trimmed.unwrap().as_str(), "{suffix:?}");
        }
    }
}

#[test]
fn testResultsAreNormalized() {
    for (name, a) in rows("testResultsAreNormalized") {
        let string = UnicodeString::new(std::str::from_utf8(&a[1].bytes()).unwrap());
        let args = match a.get(3) {
            Some(Arg::Array(pairs)) => pairs.iter().map(|(_, v)| v.clone()).collect(),
            _ => Vec::new(),
        };
        let result = match a[2].bytes().as_slice() {
            b"upper" => string.upper(),
            b"lower" => string.lower(),
            b"title" => string.title(false).unwrap(),
            b"folded" => string.folded_compat(args[0] == Arg::Bool(true)),
            b"reverse" => string.reverse(),
            b"camel" => string.camel().unwrap(),
            b"snake" => string.snake().unwrap(),
            b"repeat" => string.repeat(2).unwrap(),
            b"wordwrap" => string.wordwrap(1, args[1].bytes(), args.len() > 2).unwrap(),
            other => panic!("{other:?}"),
        };
        assert_eq!(a[0].bytes(), result.as_bytes(), "{name}");
    }
}

#[test]
fn testLocaleResultsAreNormalized() {
    for (name, a) in rows("testLocaleResultsAreNormalized") {
        let string = UnicodeString::new(std::str::from_utf8(&a[1].bytes()).unwrap());
        let result = match a[2].bytes().as_slice() {
            b"localeUpper" => string.locale_upper("en"),
            b"localeLower" => string.locale_lower("en"),
            b"localeTitle" => string.locale_title("en"),
            other => panic!("{other:?}"),
        };
        assert_eq!(a[0].bytes(), result.as_bytes(), "{name}");
    }
}
