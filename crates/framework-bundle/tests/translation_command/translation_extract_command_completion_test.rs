//! Port of Symfony\Bundle\FrameworkBundle\Tests\Command\TranslationExtractCommandCompletionTest.php.
//!
//! Upstream: symfony/framework-bundle Tests/Command/TranslationExtractCommandCompletionTest.php

use php_value::{PhpArray, php_array};
use rstest::{fixture, rstest};
use symfony_console::tester::command_completion_tester::CommandCompletionTester;
use symfony_framework_bundle::command::translation_extract_command::TranslationExtractCommand;

use super::{
    ExtensionPresentBundle, StubExtractor, StubReader, StubWriter, TranslationDir,
    TranslationKernel,
};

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
        vec![ExtensionPresentBundle::bundle()],
    );

    let path = dir.path();
    let command = TranslationExtractCommand::new(writer, loader, extractor, "en")
        .with_default_paths(
            Some(&format!("{path}/translations")),
            Some(&format!("{path}/templates")),
        )
        .with_paths(Vec::new(), Vec::new())
        .with_enabled_locales(vec!["en".to_owned(), "fr".to_owned()])
        .command()
        .unwrap();

    let mut application = kernel.application();
    application.add_command(command).unwrap();

    CommandCompletionTester::new(application.find("translation:extract").unwrap())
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
