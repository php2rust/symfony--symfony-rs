//! Port of UrlValidatorTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/UrlValidatorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, PhpString, Value};
use php2rs_rustfony_validator::constraints::url::{Url, UrlOptions, UrlValidator};
use php2rs_rustfony_validator::constraints::{Names, Normalizer};
use php2rs_rustfony_validator::exception::{Class, Error};
use php2rs_rustfony_validator::test::ConstraintValidatorTestCase;
use rstest::rstest;

fn test_case() -> ConstraintValidatorTestCase {
    ConstraintValidatorTestCase::new(|| Arc::new(UrlValidator))
}

fn require_tld(require_tld: bool) -> UrlOptions {
    UrlOptions {
        require_tld: Some(require_tld),
        ..UrlOptions::default()
    }
}

fn relative() -> UrlOptions {
    UrlOptions {
        relative_protocol: Some(true),
        ..require_tld(false)
    }
}

fn with_message(options: UrlOptions) -> UrlOptions {
    UrlOptions {
        message: Some("myMessage".to_owned()),
        ..options
    }
}

fn protocols<const N: usize>(protocols: [&str; N], options: UrlOptions) -> UrlOptions {
    UrlOptions {
        protocols: Some(Names::from(protocols)),
        ..options
    }
}

/// `EmailProvider`: `__toString()` returns `''`.
#[derive(Debug)]
struct EmailProvider;

impl PhpObject for EmailProvider {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Validator\\Tests\\Constraints\\EmailProvider"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class.eq_ignore_ascii_case("Stringable")
    }

    fn to_php_string(&self) -> Option<PhpString> {
        Some(PhpString::from(""))
    }
}

fn assert_valid(url: &str, options: UrlOptions) -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::from(url), &Url::new(options))?;
    test.assert_no_violation();
    Ok(())
}

fn assert_invalid(url: &str, options: UrlOptions, message: &str, code: &str) -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::from(url), &Url::new(options))?;
    test.build_violation(message)
        .set_parameter("{{ value }}", format!("\"{url}\"").as_str())
        .set_code(code)
        .assert_raised();
    Ok(())
}

const MESSAGE: &str = "This value is not a valid URL.";
const TLD_MESSAGE: &str = "This URL is missing a top-level domain.";

#[test]
fn testNullIsValid() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::Null, &Url::new(require_tld(true)))?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testEmptyStringIsValid() -> Result<(), Error> {
    assert_valid("", require_tld(true))
}

#[test]
fn testEmptyStringFromObjectIsValid() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(
        &Value::new_object(EmailProvider),
        &Url::new(require_tld(true)),
    )?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testExpectsStringCompatibleType() {
    let mut test = test_case();
    let result = test.validate(
        &Value::new_object(StdClass::from_array(PhpArray::new())),
        &Url::new(require_tld(true)),
    );
    assert!(matches!(
        result,
        Err(ref error) if matches!(error.class, Class::UnexpectedValue(_))
    ));
}

/// Over `getLongUrls()`.
#[rstest]
#[case::path("", "a")]
#[case::path_with_many_segments("", "a/")]
#[case::query("?q=", "a%20")]
#[case::fragment("#", "a%20")]
fn testValidLongUrls(#[case] prefix: &str, #[case] repeated: &str) -> Result<(), Error> {
    let url = format!("https://example.com/{prefix}{}", repeated.repeat(20000));
    assert_valid(&url, require_tld(true))
}

#[test]
fn testValidUrls() -> Result<(), Error> {
    for url in VALID_URLS {
        assert_valid(url, require_tld(false))?;
    }
    Ok(())
}

#[test]
fn testValidUrlsWithNewLine() -> Result<(), Error> {
    for url in VALID_URLS {
        assert_invalid(
            &format!("{url}\n"),
            require_tld(false),
            MESSAGE,
            Url::INVALID_URL_ERROR,
        )?;
    }
    Ok(())
}

#[test]
fn testValidUrlsWithWhitespaces() -> Result<(), Error> {
    for url in VALID_URLS_WITH_WHITESPACES {
        assert_valid(
            url,
            UrlOptions {
                normalizer: Some(Normalizer::trim()),
                ..require_tld(true)
            },
        )?;
    }
    Ok(())
}

#[test]
fn testValidRelativeUrl() -> Result<(), Error> {
    for url in VALID_RELATIVE_URLS.into_iter().chain(VALID_URLS) {
        assert_valid(url, relative())?;
    }
    Ok(())
}

#[test]
fn testValidRelativeUrlWithNewLine() -> Result<(), Error> {
    for url in VALID_RELATIVE_URLS.into_iter().chain(VALID_URLS) {
        assert_invalid(
            &format!("{url}\n"),
            relative(),
            MESSAGE,
            Url::INVALID_URL_ERROR,
        )?;
    }
    Ok(())
}

#[test]
fn testProtocolsWildcardAllowsAnyProtocol() -> Result<(), Error> {
    let valid_urls = [
        "http://example.com",
        "https://example.com",
        "ftp://example.com",
        "custom://example.com",
        "myapp://example.com/path?query=1",
        "git+ssh://git@github.com/repo.git",
        "file://path/to/file",
        "scheme123://example.com",
        "a://example.com",
    ];
    for url in valid_urls {
        assert_valid(url, protocols(["*"], require_tld(false)))?;
    }
    Ok(())
}

#[test]
fn testProtocolsWildcardRejectsInvalidSchemes() -> Result<(), Error> {
    let invalid_urls = [
        "123://example.com",
        "+scheme://example.com",
        "-scheme://example.com",
        ".scheme://example.com",
        "example.com",
        "://example.com",
    ];
    for url in invalid_urls {
        assert_invalid(
            url,
            protocols(["*"], require_tld(true)),
            MESSAGE,
            Url::INVALID_URL_ERROR,
        )?;
    }
    Ok(())
}

#[test]
fn testProtocolsWildcardWithRelativeProtocol() -> Result<(), Error> {
    let options = || {
        protocols(
            ["*"],
            UrlOptions {
                relative_protocol: Some(true),
                ..require_tld(true)
            },
        )
    };
    let constraint = Url::new(options());
    let mut test = test_case();
    test.validate(&Value::from("custom://example.com"), &constraint)?;
    test.assert_no_violation();
    test.validate(&Value::from("//example.com"), &constraint)?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testProtocolsWildcardWithRequireTld() -> Result<(), Error> {
    let constraint = Url::new(protocols(["*"], require_tld(true)));
    let mut test = test_case();
    test.validate(&Value::from("custom://example.com"), &constraint)?;
    test.assert_no_violation();
    test.validate(&Value::from("custom://localhost"), &constraint)?;
    test.build_violation(constraint.tld_message.as_str())
        .set_parameter("{{ value }}", "\"custom://localhost\"")
        .set_code(Url::MISSING_TLD_ERROR)
        .assert_raised();
    Ok(())
}

#[test]
fn testProtocolsSupportsRegexPatterns() -> Result<(), Error> {
    let constraint = Url::new(protocols(["https?", "custom.*"], require_tld(true)));
    let mut test = test_case();
    for url in [
        "http://example.com",
        "https://example.com",
        "custom://example.com",
        "customapp://example.com",
    ] {
        test.validate(&Value::from(url), &constraint)?;
        test.assert_no_violation();
    }
    test.validate(&Value::from("ftp://example.com"), &constraint)?;
    test.build_violation(constraint.message.as_str())
        .set_parameter("{{ value }}", "\"ftp://example.com\"")
        .set_code(Url::INVALID_URL_ERROR)
        .assert_raised();
    Ok(())
}

#[test]
fn testInvalidUrls() -> Result<(), Error> {
    for url in INVALID_URLS {
        assert_invalid(
            url,
            with_message(require_tld(false)),
            "myMessage",
            Url::INVALID_URL_ERROR,
        )?;
    }
    Ok(())
}

#[test]
fn testInvalidRelativeUrl() -> Result<(), Error> {
    for url in INVALID_RELATIVE_URLS.into_iter().chain(INVALID_URLS) {
        assert_invalid(
            url,
            with_message(relative()),
            "myMessage",
            Url::INVALID_URL_ERROR,
        )?;
    }
    Ok(())
}

/// `getValidCustomUrls()`.
const VALID_CUSTOM_URLS: [(&str, bool); 3] = [
    ("ftp://example.com", true),
    ("file://127.0.0.1", false),
    ("git://[::1]/", false),
];

#[test]
fn testCustomProtocolIsValid() -> Result<(), Error> {
    for (url, tld) in VALID_CUSTOM_URLS {
        assert_valid(url, protocols(["ftp", "file", "git"], require_tld(tld)))?;
    }
    Ok(())
}

/// `getUrlsForRequiredTld()`.
const URLS_FOR_REQUIRED_TLD: [(&str, bool, bool); 14] = [
    ("https://aaa", true, false),
    ("https://aaa", false, true),
    ("https://localhost", true, false),
    ("https://localhost", false, true),
    ("http://127.0.0.1", false, true),
    ("http://127.0.0.1", true, false),
    ("http://user.pass@local", false, true),
    ("http://user.pass@local", true, false),
    ("https://example.com", true, true),
    ("https://example.com", false, true),
    ("http://foo/bar.png", false, true),
    ("http://foo/bar.png", true, false),
    ("https://example.com.org", true, true),
    ("https://example.com.org", false, true),
];

#[test]
fn testRequiredTld() -> Result<(), Error> {
    for (url, tld, is_valid) in URLS_FOR_REQUIRED_TLD {
        if is_valid {
            assert_valid(url, require_tld(tld))?;
        } else {
            assert_invalid(url, require_tld(tld), TLD_MESSAGE, Url::MISSING_TLD_ERROR)?;
        }
    }
    Ok(())
}

/// `getValidRelativeUrls()`.
const VALID_RELATIVE_URLS: [&str; 4] = [
    "//example.com",
    "//examp_le.com",
    "//symfony.fake/blog/",
    "//symfony.com/search?type=&q=url+validator",
];

/// `getValidUrls()`.
const VALID_URLS: [&str; 88] = [
    "http://a.pl",
    "http://www.example.com",
    "http://tt.example.com",
    "http://m.example.com",
    "http://m.m.m.example.com",
    "http://example.m.example.com",
    "https://long-string_with+symbols.m.example.com",
    "http://www.example.com.",
    "http://www.example.museum",
    "https://example.com/",
    "https://example.com:80/",
    "http://examp_le.com",
    "http://www.sub_domain.examp_le.com",
    "http://www.example.coop/",
    "http://www.test-example.com/",
    "http://www.symfony.com/",
    "http://symfony.fake/blog/",
    "http://symfony.com/?",
    "http://symfony.com/search?type=&q=url+validator",
    "http://symfony.com/#",
    "http://symfony.com/#?",
    "http://www.symfony.com/doc/current/book/validation.html#supported-constraints",
    "http://very.long.domain.name.com/",
    "http://localhost/",
    "http://myhost123/",
    "http://internal-api",
    "http://internal-api.",
    "http://internal-api/",
    "http://internal-api/path",
    "http://127.0.0.1/",
    "http://127.0.0.1:80/",
    "http://[::1]/",
    "http://[::1]:80/",
    "http://[1:2:3::4:5:6:7]/",
    "http://sãopaulo.com/",
    "http://xn--sopaulo-xwa.com/",
    "http://sãopaulo.com.br/",
    "http://xn--sopaulo-xwa.com.br/",
    "http://пример.испытание/",
    "http://xn--e1afmkfd.xn--80akhbyknj4f/",
    "http://مثال.إختبار/",
    "http://xn--mgbh0fb.xn--kgbechtv/",
    "http://例子.测试/",
    "http://xn--fsqu00a.xn--0zwm56d/",
    "http://例子.測試/",
    "http://xn--fsqu00a.xn--g6w251d/",
    "http://例え.テスト/",
    "http://xn--r8jz45g.xn--zckzah/",
    "http://مثال.آزمایشی/",
    "http://xn--mgbh0fb.xn--hgbk6aj7f53bba/",
    "http://실례.테스트/",
    "http://xn--9n2bp8q.xn--9t4b11yi5a/",
    "http://العربية.idn.icann.org/",
    "http://xn--ogb.idn.icann.org/",
    "http://xn--e1afmkfd.xn--80akhbyknj4f.xn--e1afmkfd/",
    "http://xn--espaa-rta.xn--ca-ol-fsay5a/",
    "http://xn--d1abbgf6aiiy.xn--p1ai/",
    "http://example.xn--p1ai/",
    "http://xn--d1abbgf6aiiy.example.xn--p1ai/",
    "http://☎.com/",
    "http://username:password@symfony.com",
    "http://user.name:password@symfony.com",
    "http://user_name:pass_word@symfony.com",
    "http://username:pass.word@symfony.com",
    "http://user.name:pass.word@symfony.com",
    "http://user-name@symfony.com",
    "http://user_name@symfony.com",
    "http://u%24er:password@symfony.com",
    "http://user:pa%24%24word@symfony.com",
    "http://symfony.com?",
    "http://symfony.com?query=1",
    "http://symfony.com/?query=1",
    "http://symfony.com#",
    "http://symfony.com#fragment",
    "http://symfony.com/#fragment",
    "http://symfony.com/#one_more%20test",
    "http://symfony.com/##fragment",
    "http://symfony.com/#fragment#another",
    "http://user:pass@www.symfony.com:8080/login.php?do=login&style=%23##page-top",
    "http://example.com/exploit.html?hello[0]=test",
    "http://বিডিআইএ.বাংলা",
    "http://www.example.com/คนแซ่ลี้/",
    "http://www.example.com/か/",
    "http://www.example.com/?q=คนแซ่ลี้",
    "http://www.example.com/#คนแซ่ลี้",
    "http://www.example.com/?q=हिन्दी#इतिहास",
    "https://l.o_g~i!n$u's(e)r*n+a,m;e=:p.a_s~s!w$o'r(d)*+,;=secret@ftp.example.com/path/file.tar.gz",
    "https://l(o)g%40in:pa$$+word%20secret@ftp.example.com/path/file.tar.gz",
];

/// `getValidUrlsWithWhitespaces()`.
const VALID_URLS_WITH_WHITESPACES: [&str; 6] = [
    "\u{20}http://www.example.com",
    "\u{09}\u{09}http://www.example.com.",
    "http://symfony.fake/blog/\u{0a}",
    "http://symfony.com/search?type=&q=url+validator\u{0d}\u{0d}",
    "\u{00}https://example.com:80\u{00}",
    "\u{0b}\u{0b}http://username:password@symfony.com\u{0b}\u{0b}",
];

/// `getInvalidRelativeUrls()`.
const INVALID_RELATIVE_URLS: [&str; 14] = [
    "/example.com",
    "//example.com::aa",
    "//example.com:aa",
    "//127.0.0.1:aa/",
    "//[::1",
    "//hello.☎/",
    "//:password@symfony.com",
    "//:password@@symfony.com",
    "//username:passwordsymfony.com",
    "//usern@me:password@symfony.com",
    "//example.com/exploit.html?<script>alert(1);</script>",
    "//example.com/exploit.html?hel lo",
    "//example.com/exploit.html?not_a%hex",
    "//",
];

/// `getInvalidUrls()`.
const INVALID_URLS: [&str; 44] = [
    "example.com",
    "://example.com",
    "http ://example.com",
    "http:/example.com",
    "http://example.com::aa",
    "http://example.com:aa",
    "ftp://example.fr",
    "faked://example.fr",
    "http://127.0.0.1:aa/",
    "ftp://[::1]/",
    "http://[::1",
    "http://☎",
    "http://☎.",
    "http://☎/",
    "http://☎/path",
    "http://hello.☎",
    "http://hello.☎.",
    "http://hello.☎/",
    "http://hello.☎/path",
    "http://:password@symfony.com",
    "http://:password@@symfony.com",
    "http://username:passwordsymfony.com",
    "http://usern@me:password@symfony.com",
    "http://nota%hex:password@symfony.com",
    "http://username:nota%hex@symfony.com",
    "http://example.com/exploit.html?<script>alert(1);</script>",
    "http://example.com/exploit.html?hel lo",
    "http://example.com/exploit.html?not_a%hex",
    "http://",
    "http://www..com",
    "http://www..example.com",
    "http://www..m.example.com",
    "http://.m.example.com",
    "http://wwww.example..com",
    "http://.www.example.com",
    "http://exam<ple.com",
    "http://exam>ple.com",
    "http://exam^ple.com",
    "http://exam`ple.com",
    "http://exam|ple.com",
    "http://www.exam|ple.com/path",
    "http://example.co-",
    "http://example.co-/path",
    "http:///path",
];
