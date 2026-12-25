//! Port of Symfony\Bundle\FrameworkBundle\Tests\Command\TranslationDebugCommandTest.php.
//! The extractor and reader stubs add the test's messages; the kernel is
//! a stub whose `getBundle()` maps `foo` to the translation directory.
//!
//! Upstream: symfony/framework-bundle Tests/Command/TranslationDebugCommandTest.php

use std::sync::Arc;

use php_value::{PhpArray, php_array};
use rstest::{fixture, rstest};
use symfony_console::application::SharedCommand;
use symfony_console::tester::command_completion_tester::CommandCompletionTester;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};
use symfony_dependency_injection::kernel::BundleInterface;
use symfony_framework_bundle::command::translation_debug_command::{
    EXIT_CODE_FALLBACK, EXIT_CODE_GENERAL_ERROR, EXIT_CODE_MISSING, EXIT_CODE_UNUSED,
    TranslationDebugCommand,
};
use symfony_translation::extractor::ExtractorInterface;
use symfony_translation::reader::TranslationReaderInterface;
use symfony_translation::{MessageCatalogue, Translator};

use super::{GetBundle, StubExtractor, StubReader, TranslationDir, TranslationKernel};
use crate::functional_config_bundles::ConfigBundle;

#[fixture]
fn dir() -> TranslationDir {
    TranslationDir::new()
}

/// The arguments of `createCommand()`.
struct Create<'a> {
    extracted_messages: PhpArray,
    loaded_messages: PhpArray,
    kernel: Option<Arc<TranslationKernel>>,
    trans_paths: Vec<String>,
    code_paths: Vec<String>,
    extractor: Option<Arc<dyn ExtractorInterface>>,
    loader: Option<Arc<dyn TranslationReaderInterface>>,
    bundles: Vec<Arc<dyn BundleInterface>>,
    enabled_locales: Vec<String>,
    dir: &'a TranslationDir,
}

impl<'a> Create<'a> {
    fn new(dir: &'a TranslationDir) -> Self {
        Self {
            extracted_messages: PhpArray::new(),
            loaded_messages: PhpArray::new(),
            kernel: None,
            trans_paths: Vec::new(),
            code_paths: Vec::new(),
            extractor: None,
            loader: None,
            bundles: Vec::new(),
            enabled_locales: Vec::new(),
            dir,
        }
    }

    fn messages(mut self, extracted: PhpArray, loaded: PhpArray) -> Self {
        self.extracted_messages = extracted;
        self.loaded_messages = loaded;
        self
    }

    /// `createCommand()`.
    fn command(self) -> SharedCommand {
        let translator = Translator::new("fr", None, None, false, PhpArray::new()).unwrap();
        translator.set_fallback_locales(&["en"]).unwrap();

        let extractor = self
            .extractor
            .unwrap_or_else(|| StubExtractor::shared(vec![("messages", self.extracted_messages)]));
        let loader = self
            .loader
            .unwrap_or_else(|| StubReader::shared(self.loaded_messages));

        let kernel = self.kernel.unwrap_or_else(|| {
            TranslationKernel::new(
                TranslationKernel::default_map(self.dir.path()),
                self.bundles,
            )
        });

        let dir = self.dir.path();
        let command = TranslationDebugCommand::new(Arc::new(translator), loader, extractor)
            .with_default_paths(
                Some(&format!("{dir}/translations")),
                Some(&format!("{dir}/templates")),
            )
            .with_paths(self.trans_paths, self.code_paths)
            .with_enabled_locales(self.enabled_locales)
            .command()
            .unwrap();

        let mut application = kernel.application();
        application.add_command(command).unwrap();

        application.find("debug:translation").unwrap()
    }

    /// `createCommandTester()`.
    fn tester(self) -> CommandTester {
        CommandTester::new(self.command())
    }
}

fn display(tester: &mut CommandTester) -> String {
    tester.get_display(false).unwrap()
}

#[rstest]
fn testDebugMissingMessages(dir: TranslationDir) {
    let mut tester = Create::new(&dir)
        .messages(php_array!["foo" => "foo"], PhpArray::new())
        .tester();
    let res = tester
        .execute(
            php_array!["locale" => "en", "bundle" => "foo"],
            ExecuteOptions::default(),
        )
        .unwrap();

    assert!(display(&mut tester).contains("missing"));
    assert_eq!(EXIT_CODE_MISSING, res);
}

#[rstest]
fn testDebugMissingMessagesWhoseFallbackEqualsTheirId(dir: TranslationDir) {
    let mut create = Create::new(&dir).messages(php_array!["foo" => "foo"], PhpArray::new());
    create.loader = Some(Arc::new(EnglishReader));
    let mut tester = create.tester();
    let res = tester
        .execute(
            php_array!["locale" => "fr", "--only-missing" => true],
            ExecuteOptions::default(),
        )
        .unwrap();

    let display = display(&mut tester);
    assert!(display.contains("missing"), "{display}");
    assert!(!display.contains("fallback"), "{display}");
    assert_eq!(EXIT_CODE_MISSING, res);
}

/// A reader whose English catalogue has the message `foo`.
struct EnglishReader;

impl TranslationReaderInterface for EnglishReader {
    fn read(
        &self,
        _directory: &[u8],
        catalogue: &MessageCatalogue,
    ) -> Result<(), symfony_translation::Error> {
        if catalogue.get_locale().as_bytes() == b"en" {
            catalogue.add(&php_array!["foo" => "foo"], b"messages");
        }
        Ok(())
    }
}

#[rstest]
fn testDebugMessagesWithMarkup(dir: TranslationDir) {
    let mut tester = Create::new(&dir)
        .messages(
            php_array!["<info>key.extracted</info></error>" => "<info>extracted</info></error>"],
            php_array!["<info>key.loaded</info></error>" => "<info>loaded</info></error>"],
        )
        .tester();
    let res = tester
        .execute(php_array!["locale" => "fr"], ExecuteOptions::default())
        .unwrap();

    assert_eq!(
        EXIT_CODE_MISSING | EXIT_CODE_UNUSED | EXIT_CODE_FALLBACK,
        res
    );
    let display = display(&mut tester);
    assert!(
        display.contains("<info>key.extracted</info></error>"),
        "{display}"
    );
    assert!(
        display.contains("<info>key.loaded</info></error>"),
        "{display}"
    );
    assert_eq!(2, display.matches("<info>loaded</info></error>").count());
}

#[rstest]
fn testDebugUnusedMessages(dir: TranslationDir) {
    let mut tester = Create::new(&dir)
        .messages(PhpArray::new(), php_array!["foo" => "foo"])
        .tester();
    let res = tester
        .execute(
            php_array!["locale" => "en", "bundle" => "foo"],
            ExecuteOptions::default(),
        )
        .unwrap();

    assert!(display(&mut tester).contains("unused"));
    assert_eq!(EXIT_CODE_UNUSED, res);
}

#[rstest]
fn testDebugFallbackMessages(dir: TranslationDir) {
    let mut tester = Create::new(&dir)
        .messages(php_array!["foo" => "foo"], php_array!["foo" => "foo"])
        .tester();
    let res = tester
        .execute(
            php_array!["locale" => "fr", "bundle" => "foo"],
            ExecuteOptions::default(),
        )
        .unwrap();

    assert!(display(&mut tester).contains("fallback"));
    assert_eq!(EXIT_CODE_FALLBACK, res);
}

#[rstest]
fn testNoDefinedMessages(dir: TranslationDir) {
    let mut tester = Create::new(&dir).tester();
    let res = tester
        .execute(
            php_array!["locale" => "fr", "bundle" => "test"],
            ExecuteOptions::default(),
        )
        .unwrap();

    assert!(display(&mut tester).contains("No defined or extracted messages for locale \"fr\""));
    assert_eq!(EXIT_CODE_GENERAL_ERROR, res);
}

#[rstest]
fn testDebugDefaultDirectory(dir: TranslationDir) {
    let mut tester = Create::new(&dir)
        .messages(php_array!["foo" => "foo"], php_array!["bar" => "bar"])
        .tester();
    let res = tester
        .execute(php_array!["locale" => "en"], ExecuteOptions::default())
        .unwrap();
    let expected_exit_status = EXIT_CODE_MISSING | EXIT_CODE_UNUSED;

    assert!(display(&mut tester).contains("missing"));
    assert!(display(&mut tester).contains("unused"));
    assert_eq!(expected_exit_status, res);
}

#[test]
fn testDebugDefaultRootDirectory() {
    // setUp()'s directory is removed and a new one made in its place.
    let dir = TranslationDir::new();

    let expected_exit_status = EXIT_CODE_MISSING | EXIT_CODE_UNUSED;

    let path = dir.path().to_owned();
    let mut tester = Create {
        trans_paths: vec![format!("{path}/trans")],
        code_paths: vec![format!("{path}/views")],
        ..Create::new(&dir).messages(php_array!["foo" => "foo"], php_array!["bar" => "bar"])
    }
    .tester();
    let res = tester
        .execute(php_array!["locale" => "en"], ExecuteOptions::default())
        .unwrap();

    assert!(display(&mut tester).contains("missing"));
    assert!(display(&mut tester).contains("unused"));
    assert_eq!(expected_exit_status, res);
}

#[rstest]
fn testDebugCustomDirectory(dir: TranslationDir) {
    let custom_dir = format!("{}/customDir", dir.path());
    std::fs::create_dir_all(format!("{custom_dir}/translations")).unwrap();
    std::fs::create_dir_all(format!("{custom_dir}/templates")).unwrap();
    let kernel = TranslationKernel::new(GetBundle::Throws(custom_dir.clone()), Vec::new());

    let expected_exit_status = EXIT_CODE_MISSING | EXIT_CODE_UNUSED;

    let mut tester = Create {
        kernel: Some(Arc::clone(&kernel)),
        ..Create::new(&dir).messages(php_array!["foo" => "foo"], php_array!["bar" => "bar"])
    }
    .tester();
    let res = tester
        .execute(
            php_array!["locale" => "en", "bundle" => custom_dir.as_str()],
            ExecuteOptions::default(),
        )
        .unwrap();

    assert!(display(&mut tester).contains("missing"));
    assert!(display(&mut tester).contains("unused"));
    assert_eq!(expected_exit_status, res);
    assert_eq!(vec![custom_dir], kernel.get_bundle_calls());
}

#[rstest]
fn testDebugInvalidDirectory(dir: TranslationDir) {
    let kernel = TranslationKernel::new(GetBundle::Throws("dir".to_owned()), Vec::new());

    let mut tester = Create {
        kernel: Some(Arc::clone(&kernel)),
        ..Create::new(&dir)
    }
    .tester();

    let error = tester
        .execute(
            php_array!["locale" => "en", "bundle" => "dir"],
            ExecuteOptions::default(),
        )
        .unwrap_err();

    assert!(error.is_invalid_argument(), "{error:?}");
    assert_eq!(vec!["dir".to_owned()], kernel.get_bundle_calls());
}

#[rstest]
fn testNoErrorWithOnlyMissingOptionAndNoResults(dir: TranslationDir) {
    let mut tester = Create::new(&dir)
        .messages(PhpArray::new(), php_array!["foo" => "foo"])
        .tester();
    let res = tester
        .execute(
            php_array!["locale" => "en", "--only-missing" => true],
            ExecuteOptions::default(),
        )
        .unwrap();

    assert_eq!(0, res);
}

#[rstest]
fn testNoErrorWithOnlyUnusedOptionAndNoResults(dir: TranslationDir) {
    let mut tester = Create::new(&dir)
        .messages(php_array!["foo" => "foo"], PhpArray::new())
        .tester();
    let res = tester
        .execute(
            php_array!["locale" => "en", "--only-unused" => true],
            ExecuteOptions::default(),
        )
        .unwrap();

    assert_eq!(0, res);
}

#[rstest]
#[case::locale(&[""], &["fr", "nl"])]
#[case::bundle(
    &["fr", "--domain", "messages", ""],
    &["ExtensionWithoutConfigTestBundle", "extension_without_config_test"]
)]
#[case::option_domain(&["en", "--domain", ""], &["messages", "validators", "custom_domain"])]
fn testComplete(
    dir: TranslationDir,
    #[case] input: &[&str],
    #[case] expected_suggestions: &[&str],
) {
    let extractor = StubExtractor::shared(vec![
        ("messages", php_array!["foo" => "foo"]),
        ("validators", php_array!["foo" => "foo"]),
        ("custom_domain", php_array!["foo" => "foo"]),
    ]);

    let tester = CommandCompletionTester::new(
        Create {
            extractor: Some(extractor),
            bundles: vec![Arc::new(ConfigBundle::ExtensionWithoutConfig.bundle())],
            enabled_locales: vec!["fr".to_owned(), "nl".to_owned()],
            ..Create::new(&dir)
        }
        .command(),
    );
    let suggestions = tester.complete(input).unwrap();
    assert_eq!(expected_suggestions, suggestions);
}
