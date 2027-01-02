//! Port of Symfony\Component\Translation\Tests\Command\TranslationExtractCommandTest.php.
//! The extractor and reader stubs add the test's messages; the writer
//! stub records the message ids of each `write()`, which the test then
//! compares (PHPUnit asserts them in the stub's callback). The private
//! methods the test calls by reflection are public functions, and the
//! `MessageCatalogueInterface` mock is a [`NoFillCatalogue`].
//!
//! Upstream: symfony/translation Tests/Command/TranslationExtractCommandTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_translation::command::translation_extract_command::{
    NoFillCatalogue, TranslationExtractCommand, filter_duplicate_trans_paths,
    remove_no_fill_translations,
};
use php2rs_rustfony_translation::reader::TranslationReaderInterface;
use php2rs_rustfony_translation::{Error, MessageCatalogue};
use rstest::{fixture, rstest};
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};

use super::{StubExtractor, StubReader, StubWriter, TranslationDir, TranslationKernel};

#[fixture]
fn dir() -> TranslationDir {
    TranslationDir::new()
}

/// A command tester and its writer stub.
struct Extract {
    command: CommandTester,
    writer: Arc<StubWriter>,
    writer_messages: Option<Vec<&'static str>>,
}

impl Extract {
    fn execute(&mut self, input: &PhpArray) {
        let mut input_with_command = php_array!["command" => "translation:extract"];
        for (key, value) in input.iter() {
            input_with_command.insert(key.clone(), value.clone());
        }
        self.command
            .execute(input_with_command, ExecuteOptions::default())
            .unwrap();

        // $this->assertSame($writerMessages, array_keys($catalogue->all()['messages']))
        if let Some(writer_messages) = &self.writer_messages {
            for written in self.writer.written() {
                assert_eq!(writer_messages, &written);
            }
        }
    }

    fn display(&mut self) -> String {
        self.command.get_display(false).unwrap()
    }

    /// `preg_replace('/\s+/', '', $tester->getDisplay())`.
    fn display_without_spaces(&mut self) -> String {
        self.display()
            .chars()
            .filter(|c| !c.is_ascii_whitespace())
            .collect()
    }
}

/// `createCommandTester()`.
fn create_command(
    dir: &TranslationDir,
    extracted_messages: Vec<(&'static str, PhpArray)>,
    trans_paths: Vec<String>,
    code_paths: Vec<String>,
    writer_messages: Option<Vec<&'static str>>,
) -> Extract {
    create_command_with_reader(
        dir,
        extracted_messages,
        StubReader::shared(PhpArray::new()),
        trans_paths,
        code_paths,
        writer_messages,
    )
}

/// `createCommandTester()` with `$loadedMessages`.
fn create_command_with_reader(
    dir: &TranslationDir,
    extracted_messages: Vec<(&'static str, PhpArray)>,
    loader: Arc<dyn TranslationReaderInterface>,
    trans_paths: Vec<String>,
    code_paths: Vec<String>,
    writer_messages: Option<Vec<&'static str>>,
) -> Extract {
    let extractor = StubExtractor::shared(extracted_messages);
    let writer = StubWriter::new(&["xlf", "yml", "yaml"]);

    let kernel = TranslationKernel::new(TranslationKernel::default_map(dir.path()), Vec::new());

    let path = dir.path();
    let command = TranslationExtractCommand::new(
        kernel.shared(),
        Arc::clone(&writer) as Arc<_>,
        loader,
        extractor,
        "en",
    )
    .with_default_paths(
        Some(&format!("{path}/translations")),
        Some(&format!("{path}/templates")),
    )
    .with_paths(trans_paths, code_paths)
    .command()
    .unwrap();

    Extract {
        command: CommandTester::new(super::find(command, "translation:extract")),
        writer,
        writer_messages,
    }
}

fn tester(dir: &TranslationDir, extracted_messages: Vec<(&'static str, PhpArray)>) -> Extract {
    create_command(dir, extracted_messages, Vec::new(), Vec::new(), None)
}

fn foo_test_bar() -> Vec<(&'static str, PhpArray)> {
    vec![(
        "messages",
        php_array!["foo" => "foo", "test" => "test", "bar" => "bar"],
    )]
}

#[rstest]
fn testDumpMessagesAndClean(dir: TranslationDir) {
    let mut tester = tester(&dir, vec![("messages", php_array!["foo" => "foo"])]);
    tester.execute(&php_array![
        "locale" => "en", "bundle" => "foo", "--dump-messages" => true, "--clean" => true,
    ]);
    assert!(tester.display().contains("foo"));
    assert!(
        tester
            .display()
            .contains("1 message was successfully extracted")
    );
}

#[rstest]
fn testDumpMessagesAsTreeAndClean(dir: TranslationDir) {
    let mut tester = tester(&dir, vec![("messages", php_array!["foo" => "foo"])]);
    tester.execute(&php_array![
        "locale" => "en", "bundle" => "foo", "--dump-messages" => true, "--clean" => true,
        "--as-tree" => 1,
    ]);
    assert!(tester.display().contains("foo"));
    assert!(
        tester
            .display()
            .contains("1 message was successfully extracted")
    );
}

#[rstest]
fn testDumpSortedMessagesAndClean(dir: TranslationDir) {
    let mut tester = tester(&dir, foo_test_bar());
    tester.execute(&php_array![
        "locale" => "en", "bundle" => "foo", "--dump-messages" => true, "--clean" => true,
        "--sort" => "asc",
    ]);
    assert!(tester.display_without_spaces().contains("*bar*foo*test"));
    assert!(
        tester
            .display()
            .contains("3 messages were successfully extracted")
    );
}

#[rstest]
fn testDumpReverseSortedMessagesAndClean(dir: TranslationDir) {
    let mut tester = tester(&dir, foo_test_bar());
    tester.execute(&php_array![
        "locale" => "en", "bundle" => "foo", "--dump-messages" => true, "--clean" => true,
        "--sort" => "desc",
    ]);
    assert!(tester.display_without_spaces().contains("*test*foo*bar"));
    assert!(
        tester
            .display()
            .contains("3 messages were successfully extracted")
    );
}

#[rstest]
fn testDumpSortWithoutValueAndClean(dir: TranslationDir) {
    let mut tester = tester(&dir, foo_test_bar());
    // `'--sort'` is the list key 0: the input has a value "--sort".
    let mut input = php_array![
        "locale" => "en", "bundle" => "foo", "--dump-messages" => true, "--clean" => true,
    ];
    input.push(Value::from("--sort")).unwrap();
    tester.execute(&input);
    assert!(tester.display_without_spaces().contains("*bar*foo*test"));
    assert!(
        tester
            .display()
            .contains("3 messages were successfully extracted")
    );
}

#[rstest]
fn testDumpWrongSortAndClean(dir: TranslationDir) {
    let mut tester = tester(&dir, foo_test_bar());
    tester.execute(&php_array![
        "locale" => "en", "bundle" => "foo", "--dump-messages" => true, "--clean" => true,
        "--sort" => "test",
    ]);
    assert!(tester.display().contains("[ERROR] Wrong sort order"));
}

#[rstest]
fn testDumpMessagesAndCleanInRootDirectory(dir: TranslationDir) {
    let path = dir.path().to_owned();
    let mut tester = create_command(
        &dir,
        vec![("messages", php_array!["foo" => "foo"])],
        vec![format!("{path}/trans")],
        vec![format!("{path}/views")],
        None,
    );
    tester.execute(&php_array![
        "locale" => "en", "--dump-messages" => true, "--clean" => true,
    ]);
    assert!(tester.display().contains("foo"));
    assert!(
        tester
            .display()
            .contains("1 message was successfully extracted")
    );
}

#[rstest]
fn testDumpTwoMessagesAndClean(dir: TranslationDir) {
    let mut tester = tester(
        &dir,
        vec![("messages", php_array!["foo" => "foo", "bar" => "bar"])],
    );
    tester.execute(&php_array![
        "locale" => "en", "bundle" => "foo", "--dump-messages" => true, "--clean" => true,
    ]);
    assert!(tester.display().contains("foo"));
    assert!(tester.display().contains("bar"));
    assert!(
        tester
            .display()
            .contains("2 messages were successfully extracted")
    );
}

#[rstest]
fn testDumpMessagesForSpecificDomain(dir: TranslationDir) {
    let mut tester = tester(
        &dir,
        vec![
            ("messages", php_array!["foo" => "foo"]),
            ("mydomain", php_array!["bar" => "bar"]),
        ],
    );
    tester.execute(&php_array![
        "locale" => "en", "bundle" => "foo", "--dump-messages" => true, "--clean" => true,
        "--domain" => "mydomain",
    ]);
    assert!(tester.display().contains("bar"));
    assert!(
        tester
            .display()
            .contains("1 message was successfully extracted")
    );
}

/// `testWrite*Messages`: write with `--force` (and `--sort`).
fn write(dir: &TranslationDir, sort: Option<&str>, writer_messages: Vec<&'static str>) {
    let mut tester = create_command(
        dir,
        foo_test_bar(),
        Vec::new(),
        Vec::new(),
        Some(writer_messages),
    );
    let mut input = php_array!["locale" => "en", "bundle" => "foo", "--force" => true];
    if let Some(sort) = sort {
        input.insert(
            php2rs_compatibility_tools::value::array::Key::from("--sort"),
            Value::from(sort),
        );
    }
    tester.execute(&input);
    assert!(
        tester
            .display()
            .contains("Translation files were successfully updated.")
    );
    assert_ne!(0, tester.writer.written().len());
}

#[rstest]
fn testWriteMessages(dir: TranslationDir) {
    write(&dir, None, vec!["foo", "test", "bar"]);
}

#[rstest]
fn testWriteSortMessages(dir: TranslationDir) {
    write(&dir, Some("asc"), vec!["bar", "foo", "test"]);
}

#[rstest]
fn testWriteReverseSortedMessages(dir: TranslationDir) {
    write(&dir, Some("desc"), vec!["test", "foo", "bar"]);
}

#[rstest]
fn testWriteMessagesInRootDirectory(dir: TranslationDir) {
    let mut tester = tester(&dir, vec![("messages", php_array!["foo" => "foo"])]);
    tester.execute(&php_array!["locale" => "en", "--force" => true]);
    assert!(
        tester
            .display()
            .contains("Translation files were successfully updated.")
    );
}

#[rstest]
fn testWriteMessagesForSpecificDomain(dir: TranslationDir) {
    let mut tester = tester(
        &dir,
        vec![
            ("messages", php_array!["foo" => "foo"]),
            ("mydomain", php_array!["bar" => "bar"]),
        ],
    );
    tester.execute(&php_array![
        "locale" => "en", "bundle" => "foo", "--force" => true, "--domain" => "mydomain",
    ]);
    assert!(
        tester
            .display()
            .contains("Translation files were successfully updated.")
    );
}

/// The reader stub with the messages of more than one domain.
struct LoadedMessages(Vec<(&'static str, PhpArray)>);

impl TranslationReaderInterface for LoadedMessages {
    fn read(&self, _directory: &[u8], catalogue: &MessageCatalogue) -> Result<(), Error> {
        for (domain, messages) in &self.0 {
            catalogue.add(messages, domain.as_bytes());
        }
        Ok(())
    }
}

#[rstest]
#[case::sort(php_array!["--sort" => "asc"])]
#[case::domain(php_array!["--domain" => "messages"])]
fn testWriteMessagesWithSameTextAsIntlIcuMessages(dir: TranslationDir, #[case] options: PhpArray) {
    let mut tester = create_command_with_reader(
        &dir,
        Vec::new(),
        Arc::new(LoadedMessages(vec![
            ("messages", php_array!["foo" => "same"]),
            ("messages+intl-icu", php_array!["bar" => "same"]),
        ])),
        Vec::new(),
        Vec::new(),
        Some(vec!["bar", "foo"]),
    );
    let mut input = php_array!["locale" => "en", "bundle" => "foo", "--force" => true];
    input.union(&options);
    tester.execute(&input);
    assert!(
        tester
            .display()
            .contains("Translation files were successfully updated.")
    );
}

#[rstest]
fn testFilterDuplicateTransPaths(dir: TranslationDir) {
    let path = dir.path();
    let trans_paths = vec![
        format!("{path}/a/test/folder/with/a/subfolder"),
        format!("{path}/a/test/folder/"),
        format!("{path}/a/test/folder/with/a/subfolder/and/a/file.txt"),
        format!("{path}/a/different/test/folder"),
    ];

    for trans_path in &trans_paths {
        if std::fs::canonicalize(trans_path).is_ok() {
            continue;
        }

        // preg_match('/\.[a-z]+$/', $transPath)
        let is_file = trans_path
            .rsplit_once('.')
            .is_some_and(|(_, ext)| !ext.is_empty() && ext.bytes().all(|b| b.is_ascii_lowercase()));
        if is_file {
            let parent = std::path::Path::new(trans_path).parent().unwrap();
            std::fs::create_dir_all(parent).unwrap();
            std::fs::write(trans_path, b"").unwrap();
        } else {
            std::fs::create_dir_all(trans_path).unwrap();
        }
    }

    let filtered_trans_paths = filter_duplicate_trans_paths(&trans_paths);

    let realpath = |p: String| {
        String::from_utf8(php2rs_compatibility_tools::value::path::realpath(p.as_bytes()).unwrap())
            .unwrap()
    };
    let expected_paths = vec![
        realpath(format!("{path}/a/different/test/folder")),
        realpath(format!("{path}/a/test/folder")),
    ];

    assert_eq!(expected_paths, filtered_trans_paths);
}

/// `$this->createMock(MessageCatalogueInterface::class)`: `getDomains()`
/// and `all()` return the test's messages, `set()` calls are recorded.
struct MockCatalogue {
    messages: Vec<(&'static str, PhpArray)>,
    calls: Mutex<Vec<(String, String, String)>>,
}

impl MockCatalogue {
    fn new(messages: Vec<(&'static str, PhpArray)>) -> Self {
        Self {
            messages,
            calls: Mutex::new(Vec::new()),
        }
    }

    fn calls(&self) -> Vec<(String, String, String)> {
        self.calls.lock().unwrap().clone()
    }
}

impl NoFillCatalogue for MockCatalogue {
    fn domains(&self) -> Vec<Vec<u8>> {
        self.messages
            .iter()
            .map(|(domain, _)| domain.as_bytes().to_vec())
            .collect()
    }

    fn messages(&self, domain: &[u8]) -> PhpArray {
        self.messages
            .iter()
            .find(|(d, _)| d.as_bytes() == domain)
            .map_or_else(PhpArray::new, |(_, messages)| messages.clone())
    }

    fn set_message(&self, id: &[u8], translation: &[u8], domain: &[u8]) {
        let text = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
        self.calls
            .lock()
            .unwrap()
            .push((text(id), text(translation), text(domain)));
    }
}

#[rstest]
#[case(0, php_array![])]
#[case(0, php_array!["foo" => "foo", "bar" => "bar", "baz" => "baz"])]
#[case(0, php_array!["foo" => "\0foo"])]
#[case(0, php_array!["foo" => "foo\0NoFill\0"])]
#[case(0, php_array!["foo" => "f\0NoFill\x000"])]
#[case(0, php_array!["foo" => "foo", "bar" => "bar"])]
#[case(1, php_array!["foo" => "\0NoFill\0foo"])]
#[case(1, php_array!["foo" => "\0NoFill\0foo", "bar" => "bar"])]
#[case(1, php_array!["foo" => "foo", "bar" => "\0NoFill\0bar"])]
#[case(2, php_array!["foo" => "\0NoFill\0foo", "bar" => "\0NoFill\0bar"])]
#[case(3, php_array!["foo" => "\0NoFill\0foo", "bar" => "\0NoFill\0bar", "baz" => "\0NoFill\0baz"])]
fn testRemoveNoFillTranslationsMethod(#[case] no_fill_counter: usize, #[case] messages: PhpArray) {
    // Preparing mock
    let operation = MockCatalogue::new(vec![("messages", messages)]);

    // Calling private method
    remove_no_fill_translations(&operation);

    assert_eq!(no_fill_counter, operation.calls().len());
}

#[test]
fn testRemoveNoFillTranslationsAcrossAllDomains() {
    let operation = MockCatalogue::new(vec![
        ("messages", php_array!["greeting" => "\0NoFill\0Hello"]),
        ("validators", php_array!["err" => "plain error"]),
        (
            "validators+intl-icu",
            php_array!["desc" => "\0NoFill\0Description is mandatory"],
        ),
    ]);

    remove_no_fill_translations(&operation);

    let call = |id: &str, domain: &str| (id.to_owned(), String::new(), domain.to_owned());
    assert_eq!(
        vec![
            call("greeting", "messages"),
            call("desc", "validators+intl-icu"),
        ],
        operation.calls()
    );
}
