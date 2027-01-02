//! TranslationPushCommandTest.php at symfony/translation v8.2.2. Names and
//! assertions are PHPUnit's; the provider is a recording mock
//! (`translation_provider_test_case::MockProvider`), and `->with($bag)`
//! compares the bag a call got as PHPUnit's object equality does.
//!
//! Upstream: symfony/translation Tests/Command/TranslationPushCommandTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::test_support::assert::assert_string_contains_string;
use php2rs_compatibility_tools::value::vectors::phpunit_equals;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_translation::XliffFileLoader;
use php2rs_rustfony_translation::command::translation_push_command::TranslationPushCommand;
use php2rs_rustfony_translation::provider::{ProviderInterface, TranslationProviderCollection};
use php2rs_rustfony_translation::reader::TranslationReader;
use php2rs_rustfony_translation::translator_bag::TranslatorBag;
use rstest::rstest;
use symfony_console::ConsoleError;
use symfony_console::application::{Application, SharedCommand};
use symfony_console::command::command::Command;
use symfony_console::tester::command_completion_tester::CommandCompletionTester;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};

use crate::translation_provider_test_case::{
    MockProvider, TestCase, array_load, assert_bag_equals, bag, list, provider_collection,
    xliff_load,
};

type R = Result<(), ConsoleError>;

fn reader() -> Arc<TranslationReader> {
    let mut reader = TranslationReader::new();
    reader.add_loader("xlf", Arc::new(XliffFileLoader::default()));
    Arc::new(reader)
}

/// `createCommand($provider, $locales, $domains, $providerNames)`.
fn create_command(
    t: &TestCase,
    provider: &Arc<MockProvider>,
    locales: &[&str],
    domains: &[&str],
    provider_names: &[&str],
) -> Result<Command, ConsoleError> {
    TranslationPushCommand::command(
        provider_collection(provider, provider_names, locales, domains),
        reader(),
        vec![t.translations()],
        locales,
    )
}

/// `createCommandTester($provider, $locales, $domains)`.
fn create_command_tester(
    t: &TestCase,
    provider: &Arc<MockProvider>,
    locales: &[&str],
    domains: &[&str],
) -> Result<CommandTester, ConsoleError> {
    tester(create_command(t, provider, locales, domains, &["loco"])?)
}

fn tester(command: Command) -> Result<CommandTester, ConsoleError> {
    let mut application = Application::default();
    application.add_command(command)?;
    Ok(CommandTester::new(application.find("translation:push")?))
}

/// `$tester->execute([...])`, then `trim($tester->getDisplay())`.
fn execute(tester: &mut CommandTester, input: &[(&str, Value)]) -> Result<String, ConsoleError> {
    let input: PhpArray = input
        .iter()
        .map(|(key, value)| (Key::from(*key), value.clone()))
        .collect();
    tester.execute(input, ExecuteOptions::default())?;
    Ok(tester.get_display(false)?.trim().to_owned())
}

fn strings(values: &[&str]) -> Value {
    Value::Array(list(values))
}

/// `->with($domains, $locales)` for each `read()` call.
fn assert_reads(provider: &MockProvider, times: usize, domains: &[&str], locales: &[&str]) {
    let reads = provider.reads();
    assert_eq!(times, reads.len(), "read() calls");
    for (read_domains, read_locales) in reads {
        assert!(phpunit_equals(
            &Value::Array(list(domains)),
            &Value::Array(read_domains)
        ));
        assert!(phpunit_equals(
            &Value::Array(list(locales)),
            &Value::Array(read_locales)
        ));
    }
}

/// `->expects($this->once())->method('write')->with($bag)`.
fn assert_written_once(provider: &MockProvider, expected: &TranslatorBag) {
    let writes = provider.writes();
    assert_eq!(1, writes.len(), "write() calls");
    assert_bag_equals(expected, &writes[0]);
}

/// `->expects($this->once())->method('delete')->with($bag)`.
fn assert_deleted_once(provider: &MockProvider, expected: &TranslatorBag) {
    let deletes = provider.deletes();
    assert_eq!(1, deletes.len(), "delete() calls");
    assert_bag_equals(expected, &deletes[0]);
}

#[test]
fn testPushNewMessages() -> R {
    let t = TestCase::set_up();
    let locales = ["en", "fr"];
    let domains = ["messages"];

    // Simulate existing messages on Provider
    let provider_read_translator_bag = bag(vec![
        array_load(&[("note", "NOTE")], "en", "messages"),
        array_load(&[("note", "NOTE")], "fr", "messages"),
    ]);

    // Create local files, with a new message
    let filename_en = t.create_file(
        &[("note", "NOTE"), ("new.foo", "newFoo")],
        "en",
        "messages.%locale%.xlf",
    );
    let filename_fr = t.create_file(
        &[("note", "NOTE"), ("new.foo", "nouveauFoo")],
        "fr",
        "messages.%locale%.xlf",
    );
    let local_translator_bag = bag(vec![
        xliff_load(&filename_en, "en", "messages"),
        xliff_load(&filename_fr, "fr", "messages"),
    ]);
    let expected_write = local_translator_bag
        .diff(&provider_read_translator_bag)
        .map_err(|e| ConsoleError::Thrown(e.to_thrown()))?;

    let provider = MockProvider::new();
    provider.will_read(provider_read_translator_bag);

    let mut tester = create_command_tester(&t, &provider, &locales, &domains)?;
    let display = execute(
        &mut tester,
        &[
            ("--locales", strings(&["en", "fr"])),
            ("--domains", strings(&["messages"])),
        ],
    )?;

    assert_reads(&provider, 1, &domains, &locales);
    assert_written_once(&provider, &expected_write);
    assert_eq!(1, provider.to_string_calls());
    assert_string_contains_string(
        "[OK] New local translations has been sent to \"null\" (for \"en, fr\" locale(s), and \"messages\" domain(s)).",
        &display,
    );
    Ok(())
}

#[test]
fn testPushNewIntlIcuMessages() -> R {
    let t = TestCase::set_up();
    let locales = ["en", "fr"];
    let domains = ["messages"];

    // Simulate existing messages on Provider
    let provider_read_translator_bag = bag(vec![
        array_load(&[("note", "NOTE")], "en", "messages"),
        array_load(&[("note", "NOTE")], "fr", "messages"),
    ]);

    // Create local files, with a new message
    let filename_en = t.create_file(
        &[("note", "NOTE"), ("new.foo", "newFooIntlIcu")],
        "en",
        "messages+intl-icu.%locale%.xlf",
    );
    let filename_fr = t.create_file(
        &[("note", "NOTE"), ("new.foo", "nouveauFooIntlIcu")],
        "fr",
        "messages+intl-icu.%locale%.xlf",
    );
    let local_translator_bag = bag(vec![
        xliff_load(&filename_en, "en", "messages"),
        xliff_load(&filename_fr, "fr", "messages"),
    ]);
    let expected_write = local_translator_bag
        .diff(&provider_read_translator_bag)
        .map_err(|e| ConsoleError::Thrown(e.to_thrown()))?;

    let provider = MockProvider::new();
    provider.will_read(provider_read_translator_bag);

    let mut tester = create_command_tester(&t, &provider, &locales, &domains)?;
    let display = execute(
        &mut tester,
        &[
            ("--locales", strings(&["en", "fr"])),
            ("--domains", strings(&["messages"])),
        ],
    )?;

    assert_reads(&provider, 1, &domains, &locales);
    assert_written_once(&provider, &expected_write);
    assert_eq!(1, provider.to_string_calls());
    assert_string_contains_string(
        "[OK] New local translations has been sent to \"null\" (for \"en, fr\" locale(s), and \"messages\" domain(s)).",
        &display,
    );
    Ok(())
}

#[test]
fn testPushForceMessages() -> R {
    let t = TestCase::set_up();
    let filename_messages_en = t.create_file(
        &[("note", "NOTE UPDATED"), ("new.foo", "newFoo")],
        "en",
        "messages.%locale%.xlf",
    );
    let filename_messages_fr = t.create_file(
        &[("note", "NOTE MISE À JOUR"), ("new.foo", "nouveauFoo")],
        "fr",
        "messages.%locale%.xlf",
    );
    let filename_validators_en = t.create_file(
        &[("foo.error", "Wrong value"), ("bar.success", "Form valid!")],
        "en",
        "validators.%locale%.xlf",
    );
    let filename_validators_fr = t.create_file(
        &[
            ("foo.error", "Valeur erronée"),
            ("bar.success", "Formulaire valide !"),
        ],
        "fr",
        "validators.%locale%.xlf",
    );
    let locales = ["en", "fr"];
    let domains = ["messages", "validators"];

    let local_translator_bag = bag(vec![
        xliff_load(&filename_messages_en, "en", "messages"),
        xliff_load(&filename_messages_fr, "fr", "messages"),
        xliff_load(&filename_validators_en, "en", "validators"),
        xliff_load(&filename_validators_fr, "fr", "validators"),
    ]);

    let provider = MockProvider::new();

    let mut tester = create_command_tester(&t, &provider, &locales, &domains)?;
    let display = execute(
        &mut tester,
        &[
            ("--locales", strings(&locales)),
            ("--domains", strings(&domains)),
            ("--force", Value::Bool(true)),
        ],
    )?;

    assert_written_once(&provider, &local_translator_bag);
    assert_eq!(1, provider.to_string_calls());
    assert_string_contains_string(
        "[OK] All local translations has been sent to \"null\" (for \"en, fr\" locale(s), and \"messages, validators\" domain(s)).",
        &display,
    );
    Ok(())
}

#[test]
fn testDeleteMissingMessages() -> R {
    let t = TestCase::set_up();
    let locales = ["en", "fr"];
    let domains = ["messages"];

    // Simulate existing messages on Provider.
    let provider_read_translator_bag = bag(vec![
        array_load(
            &[("note", "NOTE"), ("obsolete.foo", "obsoleteFoo")],
            "en",
            "messages",
        ),
        array_load(
            &[("note", "NOTE"), ("obsolete.foo", "obsolèteFoo")],
            "fr",
            "messages",
        ),
    ]);

    // Create local bag, with a missing message.
    let local_translator_bag = bag(vec![
        xliff_load(
            &t.create_file(&[("note", "NOTE")], "en", "messages.%locale%.xlf"),
            "en",
            "messages",
        ),
        xliff_load(
            &t.create_file(&[("note", "NOTE")], "fr", "messages.%locale%.xlf"),
            "fr",
            "messages",
        ),
    ]);

    let thrown = |e: php2rs_rustfony_translation::Error| ConsoleError::Thrown(e.to_thrown());
    let missing_translator_bag = provider_read_translator_bag
        .diff(&local_translator_bag)
        .map_err(thrown)?;

    let provider = MockProvider::new();
    provider.will_read(provider_read_translator_bag);

    // Read provider translations again, after missing translations deletion,
    // to avoid push freshly deleted translations.
    let provider_read_translator_bag = bag(vec![
        array_load(&[("note", "NOTE")], "en", "messages"),
        array_load(&[("note", "NOTE")], "fr", "messages"),
    ]);
    let expected_write = local_translator_bag
        .diff(&provider_read_translator_bag)
        .map_err(thrown)?;
    provider.will_read(provider_read_translator_bag);

    let mut tester = create_command_tester(&t, &provider, &locales, &domains)?;
    let display = execute(
        &mut tester,
        &[
            ("--locales", strings(&["en", "fr"])),
            ("--domains", strings(&["messages"])),
            ("--delete-missing", Value::Bool(true)),
        ],
    )?;

    assert_reads(&provider, 2, &domains, &locales);
    assert_deleted_once(&provider, &missing_translator_bag);
    assert_written_once(&provider, &expected_write);
    assert_eq!(2, provider.to_string_calls());
    assert_string_contains_string(
        "[OK] Missing translations on \"null\" has been deleted (for \"en, fr\" locale(s), and \"messages\" domain(s)).",
        &display,
    );
    assert_string_contains_string(
        "[OK] New local translations has been sent to \"null\" (for \"en, fr\" locale(s), and \"messages\" domain(s)).",
        &display,
    );
    Ok(())
}

#[test]
fn testPushForceAndDeleteMissingMessages() -> R {
    let t = TestCase::set_up();
    let locales = ["en", "fr"];
    let domains = ["messages"];

    // Simulate existing messages on Provider.
    let provider_read_translator_bag = bag(vec![
        array_load(
            &[("note", "NOTE"), ("obsolete.foo", "obsoleteFoo")],
            "en",
            "messages",
        ),
        array_load(
            &[("note", "NOTE"), ("obsolete.foo", "obsolèteFoo")],
            "fr",
            "messages",
        ),
    ]);

    // Create local bag, with a missing message, an updated one and a new one.
    let local_translator_bag = bag(vec![
        xliff_load(
            &t.create_file(
                &[("note", "NOTE UPDATED"), ("note2", "NOTE 2")],
                "en",
                "messages.%locale%.xlf",
            ),
            "en",
            "messages",
        ),
        xliff_load(
            &t.create_file(
                &[("note", "NOTE MISE À JOUR"), ("note2", "NOTE 2")],
                "fr",
                "messages.%locale%.xlf",
            ),
            "fr",
            "messages",
        ),
    ]);

    let thrown = |e: php2rs_rustfony_translation::Error| ConsoleError::Thrown(e.to_thrown());
    let missing_translator_bag = provider_read_translator_bag
        .diff(&local_translator_bag)
        .map_err(thrown)?;

    let provider = MockProvider::new();
    provider.will_read(provider_read_translator_bag);

    // Read provider translations again, after missing translations deletion,
    // to avoid push freshly deleted translations.
    let provider_read_translator_bag = bag(vec![
        array_load(&[("note", "NOTE")], "en", "messages"),
        array_load(&[("note", "NOTE")], "fr", "messages"),
    ]);

    let translation_bag_to_write = local_translator_bag
        .diff(&provider_read_translator_bag)
        .map_err(thrown)?;
    translation_bag_to_write
        .add_bag(
            &local_translator_bag
                .intersect(&provider_read_translator_bag)
                .map_err(thrown)?,
        )
        .map_err(thrown)?;
    provider.will_read(provider_read_translator_bag);

    let mut tester = create_command_tester(&t, &provider, &locales, &domains)?;
    let display = execute(
        &mut tester,
        &[
            ("--locales", strings(&["en", "fr"])),
            ("--domains", strings(&["messages"])),
            ("--force", Value::Bool(true)),
            ("--delete-missing", Value::Bool(true)),
        ],
    )?;

    assert_reads(&provider, 2, &domains, &locales);
    assert_deleted_once(&provider, &missing_translator_bag);
    assert_written_once(&provider, &translation_bag_to_write);
    assert_eq!(2, provider.to_string_calls());
    assert_string_contains_string(
        "[OK] Missing translations on \"null\" has been deleted (for \"en, fr\" locale(s), and \"messages\" domain(s)).",
        &display,
    );
    assert_string_contains_string(
        "[OK] All local translations has been sent to \"null\" (for \"en, fr\" locale(s), and \"messages\" domain(s)).",
        &display,
    );
    Ok(())
}

#[test]
fn testPushWithProviderDomains() -> R {
    let t = TestCase::set_up();
    let locales = ["en", "fr"];

    // Simulate existing messages on Provider
    let provider_read_translator_bag = bag(vec![
        array_load(&[("note", "NOTE")], "en", "messages"),
        array_load(&[("note", "NOTE")], "fr", "messages"),
    ]);

    // A mock of FilteringProvider: getDomains() returns [].
    let provider = MockProvider::filtering(&[]);

    let filename_messages_en = t.create_file(
        &[("note", "NOTE"), ("new.foo", "newFoo")],
        "en",
        "messages.%locale%.xlf",
    );
    let filename_messages_fr = t.create_file(
        &[("note", "NOTE"), ("new.foo", "nouveauFoo")],
        "fr",
        "messages.%locale%.xlf",
    );
    let filename_validators_fr = t.create_file(
        &[
            ("foo.error", "Valeur erronée"),
            ("bar.success", "Formulaire valide !"),
        ],
        "fr",
        "validators.%locale%.xlf",
    );
    let local_translator_bag = bag(vec![
        xliff_load(&filename_messages_en, "en", "messages"),
        xliff_load(&filename_messages_fr, "fr", "messages"),
        xliff_load(&filename_validators_fr, "fr", "validators"),
    ]);
    let expected_write = local_translator_bag
        .diff(&provider_read_translator_bag)
        .map_err(|e| ConsoleError::Thrown(e.to_thrown()))?;
    provider.will_read(provider_read_translator_bag);

    let mock: Arc<dyn ProviderInterface> = provider.clone();
    let command = TranslationPushCommand::command(
        TranslationProviderCollection::new([(Key::from("loco"), mock)]),
        reader(),
        vec![t.translations()],
        &locales,
    )?;

    let mut tester = tester(command)?;
    let display = execute(&mut tester, &[("--locales", strings(&["en", "fr"]))])?;

    // ->with($this->equalToCanonicalizing(['messages', 'validators']), $locales)
    let reads = provider.reads();
    assert_eq!(1, reads.len(), "read() calls");
    let mut read_domains: Vec<String> = reads[0]
        .0
        .values()
        .map(|d| {
            d.to_php_string()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    read_domains.sort();
    assert_eq!(vec!["messages", "validators"], read_domains);
    assert!(phpunit_equals(
        &Value::Array(list(&locales)),
        &Value::Array(reads[0].1.clone())
    ));
    assert_written_once(&provider, &expected_write);
    assert_eq!(1, provider.to_string_calls());
    assert_string_contains_string(
        "[OK] New local translations has been sent to \"null\" (for \"en, fr\" locale(s), and \"messages, validators\" domain(s)).",
        &display,
    );
    Ok(())
}

#[rstest]
#[case::provider(&[""], &["loco", "crowdin", "lokalise"])]
#[case::domains(&["loco", "--domains"], &["messages", "validators"])]
#[case::locales(&["loco", "--locales"], &["en", "fr", "it"])]
fn testComplete(#[case] input: &[&str], #[case] expected_suggestions: &[&str]) -> R {
    let t = TestCase::set_up();
    let mut application = Application::default();
    application.add_command(create_command(
        &t,
        &MockProvider::new(),
        &["en", "fr", "it"],
        &["messages", "validators"],
        &["loco", "crowdin", "lokalise"],
    )?)?;

    let command: SharedCommand = application.get("translation:push")?;
    let tester = CommandCompletionTester::new(command);
    assert_eq!(expected_suggestions, tester.complete(input)?.as_slice());
    Ok(())
}

#[test]
fn testMissingDirectoryDoesNotDeleteRemoteTranslations() -> R {
    let t = TestCase::set_up();
    std::fs::remove_dir_all(t.translations()).unwrap();
    let provider = MockProvider::new();

    let mut tester = create_command_tester(&t, &provider, &["en", "fr"], &["messages"])?;
    let input = [(Key::from("--delete-missing"), Value::Bool(true))];
    assert_eq!(
        1,
        tester.execute(input.into_iter().collect(), ExecuteOptions::default())?
    );
    assert_eq!(0, provider.deletes().len());
    Ok(())
}

#[test]
fn testPushMessagesWithSameTextAsIntlIcuMessages() -> R {
    let t = TestCase::set_up();
    t.create_file(&[("foo", "same")], "en", "messages.%locale%.xlf");
    t.create_file(&[("bar", "same")], "en", "messages+intl-icu.%locale%.xlf");

    let provider = MockProvider::new();

    let mut tester = create_command_tester(&t, &provider, &["en", "fr"], &["messages"])?;
    execute(
        &mut tester,
        &[
            ("--force", Value::Bool(true)),
            ("--domains", strings(&["messages"])),
        ],
    )?;

    let writes = provider.written_messages();
    assert_eq!(1, writes.len());
    assert_eq!(
        Some(&php_array!["messages" => php_array!["bar" => "same", "foo" => "same"]]),
        writes[0].get("en")
    );
    Ok(())
}
