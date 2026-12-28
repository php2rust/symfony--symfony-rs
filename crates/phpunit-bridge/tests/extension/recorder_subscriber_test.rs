//! Upstream: symfony/phpunit-bridge Tests/Extension/RecorderSubscriberTest.php

use php2rs_rustfony_phpunit_bridge::extension::RecorderSubscriber;
use rstest::rstest;

#[rstest]
#[case(None, None, None, "/tests/Foo/FooTest/testBar.har")]
#[case(Some(""), None, None, "/tests/Foo/FooTest/testBar.har")]
#[case(None, Some("3"), None, "/tests/Foo/FooTest/testBar@3.har")]
#[case(
    None,
    Some("with spaces/and \"quotes\""),
    None,
    "/tests/Foo/FooTest/testBar@with_spaces_and_quotes_.har"
)]
#[case(Some("my.har"), Some("ignored"), None, "/tests/Foo/my.har")]
#[case(Some("../shared/my.har"), None, None, "/tests/Foo/../shared/my.har")]
#[case(Some("/abs/my.har"), None, None, "/abs/my.har")]
#[case(Some("C:\\records\\my.har"), None, None, "C:\\records\\my.har")]
#[case(Some("C:/records/my.har"), None, None, "C:/records/my.har")]
#[case(
    Some("\\\\server\\share\\my.har"),
    None,
    None,
    "\\\\server\\share\\my.har"
)]
#[case(
    None,
    None,
    Some("/records"),
    "/records/App/Tests/Foo/FooTest/testBar.har"
)]
#[case(
    None,
    Some("first"),
    Some("/records"),
    "/records/App/Tests/Foo/FooTest/testBar@first.har"
)]
#[case(Some("my.har"), None, Some("/records"), "/records/my.har")]
#[case(Some("/abs/my.har"), None, Some("/records"), "/abs/my.har")]
fn testResolveRecordPath(
    #[case] record: Option<&str>,
    #[case] data_set_name: Option<&str>,
    #[case] directory: Option<&str>,
    #[case] expected: &str,
) {
    let path = RecorderSubscriber::resolve_record_path(
        record.map(str::as_bytes),
        b"/tests/Foo",
        "App\\Tests\\Foo\\FooTest",
        "testBar",
        data_set_name.map(str::as_bytes),
        directory.map(str::as_bytes),
    );

    assert_eq!(expected, String::from_utf8(path).unwrap());
}

#[rstest]
#[case("", false)]
#[case("my.har", false)]
#[case("./my.har", false)]
#[case("/abs/my.har", true)]
#[case("\\\\server\\share\\my.har", true)]
#[case("C:\\records\\my.har", true)]
#[case("C:/records/my.har", true)]
fn testIsAbsolutePath(#[case] path: &str, #[case] expected: bool) {
    assert_eq!(
        expected,
        RecorderSubscriber::is_absolute_path(path.as_bytes())
    );
}
