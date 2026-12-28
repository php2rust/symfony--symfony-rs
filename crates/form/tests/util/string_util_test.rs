//! Port of StringUtilTest.php.
//!
//! Upstream: symfony/form Tests/Util/StringUtilTest.php

use php2rs_compatibility_tools::value::PhpString;
use php2rs_rustfony_form::util::StringUtil;

/// `trimProvider()`.
const TRIM: [(&str, &str); 2] = [(" Foo! ", "Foo!"), ("\u{1F92E}", "\u{1F92E}")];

#[test]
fn testTrim() {
    for (data, expected) in TRIM {
        assert_eq!(
            PhpString::from(expected),
            StringUtil::trim(data.as_bytes()),
            "{data:?}"
        );
    }
}

/// `spaceProvider()`: UCS-2BE code units.
const SPACES: [u32; 27] = [
    // separators
    0x0020, 0x00a0, 0x1680, // 0x180E,
    0x2000, 0x2001, 0x2002, 0x2003, 0x2004, 0x2005, 0x2006, 0x2007, 0x2008, 0x2009, 0x200a, 0x2028,
    0x2029, 0x202f, 0x205f, 0x3000, // controls
    0x0009, 0x000a, 0x000b, 0x000c, 0x000d, 0x0085, // zero width space
    0x200b, // soft hyphen
    0x00ad,
];

#[test]
fn testTrimUtf8Separators() {
    for code in SPACES {
        let symbol = char::from_u32(code).map_or_default(String::from);
        let data = format!("{symbol}ab\ncd{symbol}");
        assert_eq!(
            PhpString::from("ab\ncd"),
            StringUtil::trim(data.as_bytes()),
            "{code:04X}"
        );
    }
}

/// `normalizeNewlinesProvider()`.
const NORMALIZE_NEWLINES: [(&str, &str); 7] = [
    ("Line 1\r\nLine 2", "Line 1\nLine 2"),
    ("Line 1\rLine 2", "Line 1\nLine 2"),
    (
        "Line 1\r\nLine 2\rLine 3\nLine 4",
        "Line 1\nLine 2\nLine 3\nLine 4",
    ),
    ("Line 1\nLine 2", "Line 1\nLine 2"),
    ("", ""),
    ("Single line", "Single line"),
    ("Line 1\r\n\r\n\r\nLine 2", "Line 1\n\n\nLine 2"),
];

#[test]
fn testNormalizeNewlines() {
    for (data, expected) in NORMALIZE_NEWLINES {
        assert_eq!(
            PhpString::from(expected),
            StringUtil::normalize_newlines(data.as_bytes()),
            "{data:?}"
        );
    }
}

/// `fqcnToBlockPrefixProvider()`.
const FQCN_TO_BLOCK_PREFIX: [(&str, &str); 11] = [
    ("TYPE", "type"),
    ("\\Type", "type"),
    ("\\UserType", "user"),
    ("UserType", "user"),
    ("Vendor\\Name\\Space\\Type", "type"),
    ("Vendor\\Name\\Space\\UserForm", "user_form"),
    ("Vendor\\Name\\Space\\UserType", "user"),
    ("Vendor\\Name\\Space\\usertype", "user"),
    ("Symfony\\Component\\Form\\Form", "form"),
    ("Vendor\\Name\\Space\\BarTypeBazType", "bar_type_baz"),
    ("FooBarBazType", "foo_bar_baz"),
];

#[test]
fn testFqcnToBlockPrefix() {
    for (fqcn, expected) in FQCN_TO_BLOCK_PREFIX {
        assert_eq!(
            Some(PhpString::from(expected)),
            StringUtil::fqcn_to_block_prefix(fqcn.as_bytes()),
            "{fqcn}"
        );
    }
}
