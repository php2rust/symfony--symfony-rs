//! UnsupportedSchemeExceptionTest.php at symfony/translation v8.2.3.
//! Names and assertions are PHPUnit's; the providers' data sets are rstest
//! cases. Upstream mocks `class_exists()` of the bridge factories to
//! `false`; no bridge is ported here, so none exists.
//!
//! Upstream: symfony/translation Tests/Exception/UnsupportedSchemeExceptionTest.php

use php2rs_rustfony_translation::provider::{Dsn, unsupported_scheme_exception};
use rstest::rstest;

#[rstest]
#[case::data_set_0("crowdin", "symfony/crowdin-translation-provider")]
#[case::data_set_1("loco", "symfony/loco-translation-provider")]
#[case::data_set_2("lokalise", "symfony/lokalise-translation-provider")]
#[case::data_set_3("phrase", "symfony/phrase-translation-provider")]
#[case::data_set_4("poeditor", "symfony/po-editor-translation-provider")]
fn testMessageWhereSchemeIsPartOfSchemeToPackageMap(#[case] scheme: &str, #[case] package: &str) {
    let dsn = Dsn::new(format!("{scheme}://localhost")).unwrap();
    assert_eq!(
        String::from_utf8_lossy(unsupported_scheme_exception(&dsn, None, &[]).get_message()),
        format!(
            "Unable to synchronize translations via \"{scheme}\" as the provider is not installed. Try running \"composer require {package}\"."
        )
    );
}

#[rstest]
#[case::data_set_0("The \"somethingElse\" scheme is not supported.", None, &[])]
#[case::data_set_1("The \"somethingElse\" scheme is not supported.", Some("foo"), &[])]
#[case::data_set_2(
    "The \"somethingElse\" scheme is not supported; supported schemes for translation provider \"one\" are: \"one\", \"two\".",
    Some("one"),
    &["one", "two"]
)]
fn testMessageWhereSchemeIsNotPartOfSchemeToPackageMap(
    #[case] expected: &str,
    #[case] name: Option<&str>,
    #[case] supported: &[&str],
) {
    let dsn = Dsn::new("somethingElse://localhost").unwrap();
    assert_eq!(
        unsupported_scheme_exception(&dsn, name, supported).get_message(),
        expected.as_bytes()
    );
}
