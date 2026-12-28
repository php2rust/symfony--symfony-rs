//! Port of Symfony\Component\Translation\Tests\Command\TranslationExtractCommandCompletionTest.php.
//!
//! Upstream: symfony/translation Tests/Command/TranslationExtractCommandCompletionTest.php

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use php2rs_rustfony_translation::command::translation_extract_command::TranslationExtractCommand;
use rstest::{fixture, rstest};
use symfony_console::tester::command_completion_tester::CommandCompletionTester;

use super::{StubBundle, StubExtractor, StubReader, StubWriter, TranslationDir, TranslationKernel};

#[fixture]
fn dir() -> TranslationDir {
    TranslationDir::new()
}

/// `createCommandCompletionTester(['messages' => ['foo' => 'foo']])`.
fn create_command_completion_tester(dir: &TranslationDir) -> CommandCompletionTester {
    let extractor = StubExtractor::shared(vec![("messages", php_array!["foo" => "foo"])]);
    let loader = StubReader::shared(PhpArray::new());
    let writer = StubWriter::new(&[
        "php", "xlf", "po", "mo", "yml", "yaml", "ts", "csv", "ini", "json", "res",
    ]);

    let kernel = TranslationKernel::new(
        TranslationKernel::default_map(dir.path()),
        vec![StubBundle::named(
            "",
            "ExtensionPresentBundle",
            "extension_present",
        )],
    );

    let path = dir.path();
    let command = TranslationExtractCommand::new(kernel.shared(), writer, loader, extractor, "en")
        .with_default_paths(
            Some(&format!("{path}/translations")),
            Some(&format!("{path}/templates")),
        )
        .with_paths(Vec::new(), Vec::new())
        .with_enabled_locales(vec!["en".to_owned(), "fr".to_owned()])
        .command()
        .unwrap();

    CommandCompletionTester::new(super::find(command, "translation:extract"))
}

#[rstest]
#[case::locale(&[""], &["en", "fr"])]
#[case::bundle(&["en", ""], &["ExtensionPresentBundle", "extension_present"])]
#[case::domain_with_locale(&["en", "--domain=m"], &["messages"])]
#[case::domain_without_locale(&["--domain=m"], &[])]
#[case::format(
    &["en", "--format="],
    &["php", "xlf", "po", "mo", "yml", "yaml", "ts", "csv", "ini", "json", "res", "xlf12", "xlf20"]
)]
#[case::sort(&["en", "--sort="], &["asc", "desc"])]
fn testComplete(
    dir: TranslationDir,
    #[case] input: &[&str],
    #[case] expected_suggestions: &[&str],
) {
    let tester = create_command_completion_tester(&dir);

    let suggestions = tester.complete(input).unwrap();

    assert_eq!(expected_suggestions, suggestions);
}
