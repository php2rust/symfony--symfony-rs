//! TranslationPullCommandTest.php at symfony/translation v8.2.3. Names and
//! assertions are PHPUnit's; the provider is a recording mock
//! (`translation_provider_test_case::MockProvider`).
//!
//! Upstream: symfony/translation Tests/Command/TranslationPullCommandTest.php

use std::path::Path;
use std::sync::Arc;

use php2rs_compatibility_tools::test_support::assert::assert_string_contains_string;
use php2rs_compatibility_tools::value::vectors::phpunit_equals;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_translation::command::translation_pull_command::TranslationPullCommand;
use php2rs_rustfony_translation::dumper::xliff_file_dumper::XliffFileDumper;
use php2rs_rustfony_translation::dumper::yaml_file_dumper::YamlFileDumper;
use php2rs_rustfony_translation::provider::{ProviderInterface, TranslationProviderCollection};
use php2rs_rustfony_translation::reader::TranslationReader;
use php2rs_rustfony_translation::writer::TranslationWriter;
use php2rs_rustfony_translation::{XliffFileLoader, YamlFileLoader};
use rstest::rstest;
use symfony_console::ConsoleError;
use symfony_console::application::{Application, SharedCommand};
use symfony_console::tester::command_completion_tester::CommandCompletionTester;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};

use crate::translation_provider_test_case::{
    MockProvider, TestCase, array_load, assert_xml_string_equals_xml_string, bag, list,
    provider_collection,
};

type R = Result<(), ConsoleError>;

/// `createCommand($provider, $locales, $domains, $defaultLocale,
/// $providerNames)`.
fn create_command(
    t: &TestCase,
    provider: &Arc<MockProvider>,
    locales: &[&str],
    domains: &[&str],
    default_locale: &str,
    provider_names: &[&str],
) -> Result<symfony_console::command::command::Command, ConsoleError> {
    let mut writer = TranslationWriter::new();
    writer.add_dumper("xlf", Arc::new(XliffFileDumper::new("xlf")));
    writer.add_dumper("yml", Arc::new(YamlFileDumper::new("yml")));

    let mut reader = TranslationReader::new();
    reader.add_loader("xlf", Arc::new(XliffFileLoader::default()));
    reader.add_loader("yml", Arc::new(YamlFileLoader::new()));

    TranslationPullCommand::command(
        provider_collection(provider, provider_names, locales, domains),
        Arc::new(writer),
        Arc::new(reader),
        default_locale,
        vec![t.translations()],
        locales,
    )
}

/// `createCommandTester($provider, $locales, $domains, $defaultLocale)`.
fn create_command_tester(
    t: &TestCase,
    provider: &Arc<MockProvider>,
    locales: &[&str],
    domains: &[&str],
    default_locale: &str,
) -> Result<CommandTester, ConsoleError> {
    let command = create_command(t, provider, locales, domains, default_locale, &["loco"])?;
    let mut application = Application::default();
    application.add_command(command)?;
    Ok(CommandTester::new(application.find("translation:pull")?))
}

/// `$tester->execute([...])`.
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

/// `->expects($this->once())->method('read')->with($domains, $locales)`
/// and `->expects($this->once())->method('__toString')`.
fn assert_read_once(provider: &MockProvider, domains: &[&str], locales: &[&str]) {
    let reads = provider.reads();
    assert_eq!(1, reads.len(), "read() calls");
    assert!(phpunit_equals(
        &Value::Array(list(domains)),
        &Value::Array(reads[0].0.clone())
    ));
    assert!(phpunit_equals(
        &Value::Array(list(locales)),
        &Value::Array(reads[0].1.clone())
    ));
    assert_eq!(1, provider.to_string_calls(), "__toString() calls");
}

fn contents(filename: &Path) -> Vec<u8> {
    std::fs::read(filename).expect("read the written file")
}

fn assert_file_equals(expected: &str, filename: &Path) {
    assert_eq!(expected, String::from_utf8_lossy(&contents(filename)));
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "upstream's test with its four expected documents"
)]
fn testPullNewXlf12Messages() -> R {
    let t = TestCase::set_up();
    let filename_en = t.create_file(&[("note", "NOTE")], "en", "messages.%locale%.xlf");
    let filename_en_icu = t.create_file(
        &[("say_hello", "Welcome, {firstname}!")],
        "en",
        "messages+intl-icu.%locale%.xlf",
    );
    let filename_fr = t.create_file(&[("note", "NOTE")], "fr", "messages.%locale%.xlf");
    let filename_fr_icu = t.create_file(
        &[("say_hello", "Bonjour, {firstname}!")],
        "fr",
        "messages+intl-icu.%locale%.xlf",
    );
    let locales = ["en", "fr"];
    let domains = ["messages", "messages+intl-icu"];

    let provider = MockProvider::new();
    provider.will_read(bag(vec![
        array_load(&[("note", "NOTE"), ("new.foo", "newFoo")], "en", "messages"),
        array_load(
            &[("say_hello", "Welcome, {firstname}!")],
            "en",
            "messages+intl-icu",
        ),
        array_load(
            &[("note", "NOTE"), ("new.foo", "nouveauFoo")],
            "fr",
            "messages",
        ),
        array_load(
            &[("say_hello", "Bonjour, {firstname}!")],
            "fr",
            "messages+intl-icu",
        ),
    ]));

    let mut tester = create_command_tester(&t, &provider, &locales, &domains, "en")?;
    let display = execute(
        &mut tester,
        &[
            ("--locales", strings(&["en", "fr"])),
            ("--domains", strings(&["messages", "messages+intl-icu"])),
        ],
    )?;

    assert_read_once(&provider, &domains, &locales);
    assert_string_contains_string(
        "[OK] New translations from \"null\" has been written locally (for \"en, fr\" locale(s), and \"messages, messages+intl-icu\"",
        &display,
    );
    let expected: [&str; 4] = [
        r#"<?xml version="1.0"?>
<xliff version="1.2" xmlns="urn:oasis:names:tc:xliff:document:1.2">
    <file source-language="en" target-language="en" datatype="plaintext" original="file.ext">
        <header>
            <tool tool-id="symfony" tool-name="Symfony"/>
        </header>
        <body>
            <trans-unit id="5pyqChA" resname="new.foo">
                <source>new.foo</source>
                <target>newFoo</target>
            </trans-unit>
            <trans-unit id=".DOalbi" resname="note">
                <source>note</source>
                <target>NOTE</target>
            </trans-unit>
        </body>
    </file>
</xliff>"#,
        r#"<?xml version="1.0"?>
<xliff version="1.2" xmlns="urn:oasis:names:tc:xliff:document:1.2">
    <file source-language="en" target-language="en" datatype="plaintext" original="file.ext">
        <header>
            <tool tool-id="symfony" tool-name="Symfony"/>
        </header>
        <body>
            <trans-unit id="Shv46xh" resname="say_hello">
                <source>say_hello</source>
                <target>Welcome, {firstname}!</target>
            </trans-unit>
        </body>
    </file>
</xliff>"#,
        r#"<?xml version="1.0"?>
<xliff version="1.2" xmlns="urn:oasis:names:tc:xliff:document:1.2">
    <file source-language="en" target-language="fr" datatype="plaintext" original="file.ext">
        <header>
            <tool tool-id="symfony" tool-name="Symfony"/>
        </header>
        <body>
            <trans-unit id="5pyqChA" resname="new.foo">
                <source>new.foo</source>
                <target>nouveauFoo</target>
            </trans-unit>
            <trans-unit id=".DOalbi" resname="note">
                <source>note</source>
                <target>NOTE</target>
            </trans-unit>
        </body>
    </file>
</xliff>"#,
        r#"<?xml version="1.0"?>
<xliff version="1.2" xmlns="urn:oasis:names:tc:xliff:document:1.2">
    <file source-language="en" target-language="fr" datatype="plaintext" original="file.ext">
        <header>
            <tool tool-id="symfony" tool-name="Symfony"/>
        </header>
        <body>
            <trans-unit id="Shv46xh" resname="say_hello">
                <source>say_hello</source>
                <target>Bonjour, {firstname}!</target>
            </trans-unit>
        </body>
    </file>
</xliff>"#,
    ];
    assert_xml_string_equals_xml_string(expected[0], &contents(&filename_en));
    assert_xml_string_equals_xml_string(expected[1], &contents(&filename_en_icu));
    assert_xml_string_equals_xml_string(expected[2], &contents(&filename_fr));
    assert_xml_string_equals_xml_string(expected[3], &contents(&filename_fr_icu));
    Ok(())
}

#[test]
fn testPullNewXlf20Messages() -> R {
    let t = TestCase::set_up();
    let filename_en =
        t.create_file_version(&[("note", "NOTE")], "en", "messages.%locale%.xlf", "xlf20");
    let filename_fr =
        t.create_file_version(&[("note", "NOTE")], "fr", "messages.%locale%.xlf", "xlf20");
    let locales = ["en", "fr"];
    let domains = ["messages"];

    let provider = MockProvider::new();
    provider.will_read(bag(vec![
        array_load(&[("note", "NOTE"), ("new.foo", "newFoo")], "en", "messages"),
        array_load(
            &[("note", "NOTE"), ("new.foo", "nouveauFoo")],
            "fr",
            "messages",
        ),
    ]));

    let mut tester = create_command_tester(&t, &provider, &locales, &domains, "en")?;
    let display = execute(
        &mut tester,
        &[
            ("--locales", strings(&["en", "fr"])),
            ("--domains", strings(&["messages"])),
            ("--format", Value::from("xlf20")),
        ],
    )?;

    assert_read_once(&provider, &domains, &locales);
    assert_string_contains_string(
        "[OK] New translations from \"null\" has been written locally (for \"en, fr\" locale(s), and \"messages\" domain(s)).",
        &display,
    );
    let expected: [&str; 2] = [
        r#"<?xml version="1.0" encoding="utf-8"?>
<xliff xmlns="urn:oasis:names:tc:xliff:document:2.0" version="2.0" srcLang="en" trgLang="en">
  <file id="messages.en">
    <unit id="5pyqChA" name="new.foo">
      <segment>
        <source>new.foo</source>
        <target>newFoo</target>
      </segment>
    </unit>
    <unit id=".DOalbi" name="note">
      <segment>
        <source>note</source>
        <target>NOTE</target>
      </segment>
    </unit>
  </file>
</xliff>"#,
        r#"<?xml version="1.0" encoding="utf-8"?>
<xliff xmlns="urn:oasis:names:tc:xliff:document:2.0" version="2.0" srcLang="en" trgLang="fr">
  <file id="messages.fr">
    <unit id="5pyqChA" name="new.foo">
      <segment>
        <source>new.foo</source>
        <target>nouveauFoo</target>
      </segment>
    </unit>
    <unit id=".DOalbi" name="note">
      <segment>
        <source>note</source>
        <target>NOTE</target>
      </segment>
    </unit>
  </file>
</xliff>"#,
    ];
    assert_xml_string_equals_xml_string(expected[0], &contents(&filename_en));
    assert_xml_string_equals_xml_string(expected[1], &contents(&filename_fr));
    Ok(())
}

#[test]
fn testPullNewYamlMessagesAsInlined() -> R {
    let t = TestCase::set_up();
    let filename_en = t.create_yaml_file(&[("note", "NOTE")], "en", "messages.%locale%.yml");
    let filename_fr = t.create_yaml_file(&[("note", "NOTE")], "fr", "messages.%locale%.yml");
    let locales = ["en", "fr"];
    let domains = ["messages"];

    let provider = MockProvider::new();
    provider.will_read(bag(vec![
        array_load(&[("note", "NOTE"), ("new.foo", "newFoo")], "en", "messages"),
        array_load(
            &[("note", "NOTE"), ("new.foo", "nouveauFoo")],
            "fr",
            "messages",
        ),
    ]));

    let mut tester = create_command_tester(&t, &provider, &locales, &domains, "en")?;
    let display = execute(
        &mut tester,
        &[
            ("--locales", strings(&["en", "fr"])),
            ("--domains", strings(&["messages"])),
            ("--format", Value::from("yml")),
        ],
    )?;

    assert_read_once(&provider, &domains, &locales);
    assert_string_contains_string(
        "[OK] New translations from \"null\" has been written locally (for \"en, fr\" locale(s), and \"messages\" domain(s)).",
        &display,
    );
    let expected: [&str; 2] = [
        r"new.foo: newFoo
note: NOTE
",
        r"new.foo: nouveauFoo
note: NOTE
",
    ];
    assert_file_equals(expected[0], &filename_en);
    assert_file_equals(expected[1], &filename_fr);
    Ok(())
}

#[test]
fn testPullNewYamlMessagesAsTree() -> R {
    let t = TestCase::set_up();
    let filename_en = t.create_yaml_file(&[("note", "NOTE")], "en", "messages.%locale%.yml");
    let filename_fr = t.create_yaml_file(&[("note", "NOTE")], "fr", "messages.%locale%.yml");
    let locales = ["en", "fr"];
    let domains = ["messages"];

    let provider = MockProvider::new();
    provider.will_read(bag(vec![
        array_load(&[("note", "NOTE"), ("new.foo", "newFoo")], "en", "messages"),
        array_load(
            &[("note", "NOTE"), ("new.foo", "nouveauFoo")],
            "fr",
            "messages",
        ),
    ]));

    let mut tester = create_command_tester(&t, &provider, &locales, &domains, "en")?;
    let display = execute(
        &mut tester,
        &[
            ("--locales", strings(&["en", "fr"])),
            ("--domains", strings(&["messages"])),
            ("--format", Value::from("yml")),
            ("--as-tree", Value::Int(10)),
        ],
    )?;

    assert_read_once(&provider, &domains, &locales);
    assert_string_contains_string(
        "[OK] New translations from \"null\" has been written locally (for \"en, fr\" locale(s), and \"messages\" domain(s)).",
        &display,
    );
    let expected: [&str; 2] = [
        r"new:
    foo: newFoo
note: NOTE
",
        r"new:
    foo: nouveauFoo
note: NOTE
",
    ];
    assert_file_equals(expected[0], &filename_en);
    assert_file_equals(expected[1], &filename_fr);
    Ok(())
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "upstream's test with its four expected documents"
)]
fn testPullForceMessages() -> R {
    let t = TestCase::set_up();
    let filename_messages_en = t.create_file(&[("note", "NOTE")], "en", "messages.%locale%.xlf");
    let filename_messages_fr = t.create_file(&[("note", "NOTE")], "fr", "messages.%locale%.xlf");
    let filename_validators_en = t.create_file(
        &[("foo.error", "Wrong value")],
        "en",
        "validators.%locale%.xlf",
    );
    let filename_validators_fr = t.create_file(
        &[("foo.error", "Valeur erronée")],
        "fr",
        "validators.%locale%.xlf",
    );
    let locales = ["en", "fr"];
    let domains = ["messages", "validators"];

    let provider = MockProvider::new();
    provider.will_read(bag(vec![
        array_load(
            &[("note", "UPDATED NOTE"), ("new.foo", "newFoo")],
            "en",
            "messages",
        ),
        array_load(
            &[("note", "NOTE MISE À JOUR"), ("new.foo", "nouveauFoo")],
            "fr",
            "messages",
        ),
        array_load(
            &[("foo.error", "Bad value"), ("bar.error", "Bar error")],
            "en",
            "validators",
        ),
        array_load(
            &[
                ("foo.error", "Valeur invalide"),
                ("bar.error", "Bar erreur"),
            ],
            "fr",
            "validators",
        ),
    ]));

    let mut tester = create_command_tester(&t, &provider, &locales, &domains, "en")?;
    let display = execute(
        &mut tester,
        &[
            ("--locales", strings(&locales)),
            ("--domains", strings(&domains)),
            ("--force", Value::Bool(true)),
        ],
    )?;

    assert_read_once(&provider, &domains, &locales);
    assert_string_contains_string(
        "[OK] Local translations has been updated from \"null\" (for \"en, fr\" locale(s), and \"messages, validators\" domain(s)).",
        &display,
    );
    let expected: [&str; 4] = [
        r#"<?xml version="1.0"?>
<xliff version="1.2" xmlns="urn:oasis:names:tc:xliff:document:1.2">
    <file source-language="en" target-language="en" datatype="plaintext" original="file.ext">
        <header>
            <tool tool-id="symfony" tool-name="Symfony"/>
        </header>
        <body>
            <trans-unit id=".DOalbi" resname="note">
                <source>note</source>
                <target>UPDATED NOTE</target>
            </trans-unit>
            <trans-unit id="5pyqChA" resname="new.foo">
                <source>new.foo</source>
                <target>newFoo</target>
            </trans-unit>
        </body>
    </file>
</xliff>"#,
        r#"<?xml version="1.0"?>
<xliff version="1.2" xmlns="urn:oasis:names:tc:xliff:document:1.2">
    <file source-language="en" target-language="fr" datatype="plaintext" original="file.ext">
        <header>
            <tool tool-id="symfony" tool-name="Symfony"/>
        </header>
        <body>
            <trans-unit id=".DOalbi" resname="note">
                <source>note</source>
                <target>NOTE MISE À JOUR</target>
            </trans-unit>
            <trans-unit id="5pyqChA" resname="new.foo">
                <source>new.foo</source>
                <target>nouveauFoo</target>
            </trans-unit>
        </body>
    </file>
</xliff>"#,
        r#"<?xml version="1.0"?>
<xliff version="1.2" xmlns="urn:oasis:names:tc:xliff:document:1.2">
    <file source-language="en" target-language="en" datatype="plaintext" original="file.ext">
        <header>
            <tool tool-id="symfony" tool-name="Symfony"/>
        </header>
        <body>
            <trans-unit id="nYScnTy" resname="foo.error">
                <source>foo.error</source>
                <target>Bad value</target>
            </trans-unit>
            <trans-unit id="fe0ouWC" resname="bar.error">
                <source>bar.error</source>
                <target>Bar error</target>
            </trans-unit>
        </body>
    </file>
</xliff>"#,
        r#"<?xml version="1.0"?>
<xliff version="1.2" xmlns="urn:oasis:names:tc:xliff:document:1.2">
    <file source-language="en" target-language="fr" datatype="plaintext" original="file.ext">
        <header>
            <tool tool-id="symfony" tool-name="Symfony"/>
        </header>
        <body>
            <trans-unit id="nYScnTy" resname="foo.error">
                <source>foo.error</source>
                <target>Valeur invalide</target>
            </trans-unit>
            <trans-unit id="fe0ouWC" resname="bar.error">
                <source>bar.error</source>
                <target>Bar erreur</target>
            </trans-unit>
        </body>
    </file>
</xliff>"#,
    ];
    assert_xml_string_equals_xml_string(expected[0], &contents(&filename_messages_en));
    assert_xml_string_equals_xml_string(expected[1], &contents(&filename_messages_fr));
    assert_xml_string_equals_xml_string(expected[2], &contents(&filename_validators_en));
    assert_xml_string_equals_xml_string(expected[3], &contents(&filename_validators_fr));
    Ok(())
}

#[test]
fn testPullForceIntlIcuMessages() -> R {
    let t = TestCase::set_up();
    let filename_en = t.create_file(&[("note", "NOTE")], "en", "messages+intl-icu.%locale%.xlf");
    let filename_fr = t.create_file(&[("note", "NOTE")], "fr", "messages+intl-icu.%locale%.xlf");
    let locales = ["en", "fr"];
    let domains = ["messages"];

    let provider = MockProvider::new();
    provider.will_read(bag(vec![
        array_load(
            &[("note", "UPDATED NOTE"), ("new.foo", "newFoo")],
            "en",
            "messages",
        ),
        array_load(
            &[("note", "NOTE MISE À JOUR"), ("new.foo", "nouveauFoo")],
            "fr",
            "messages",
        ),
    ]));

    let mut tester = create_command_tester(&t, &provider, &locales, &domains, "en")?;
    let display = execute(
        &mut tester,
        &[
            ("--locales", strings(&["en", "fr"])),
            ("--domains", strings(&["messages"])),
            ("--force", Value::Bool(true)),
            ("--intl-icu", Value::Bool(true)),
        ],
    )?;

    assert_read_once(&provider, &domains, &locales);
    assert_string_contains_string(
        "[OK] Local translations has been updated from \"null\" (for \"en, fr\" locale(s), and \"messages\" domain(s)).",
        &display,
    );
    let expected: [&str; 2] = [
        r#"<?xml version="1.0"?>
<xliff version="1.2" xmlns="urn:oasis:names:tc:xliff:document:1.2">
    <file source-language="en" target-language="en" datatype="plaintext" original="file.ext">
        <header>
            <tool tool-id="symfony" tool-name="Symfony"/>
        </header>
        <body>
            <trans-unit id=".DOalbi" resname="note">
                <source>note</source>
                <target>UPDATED NOTE</target>
            </trans-unit>
            <trans-unit id="5pyqChA" resname="new.foo">
                <source>new.foo</source>
                <target>newFoo</target>
            </trans-unit>
        </body>
    </file>
</xliff>"#,
        r#"<?xml version="1.0"?>
<xliff version="1.2" xmlns="urn:oasis:names:tc:xliff:document:1.2">
    <file source-language="en" target-language="fr" datatype="plaintext" original="file.ext">
        <header>
            <tool tool-id="symfony" tool-name="Symfony"/>
        </header>
        <body>
            <trans-unit id=".DOalbi" resname="note">
                <source>note</source>
                <target>NOTE MISE À JOUR</target>
            </trans-unit>
            <trans-unit id="5pyqChA" resname="new.foo">
                <source>new.foo</source>
                <target>nouveauFoo</target>
            </trans-unit>
        </body>
    </file>
</xliff>"#,
    ];
    assert_xml_string_equals_xml_string(expected[0], &contents(&filename_en));
    assert_xml_string_equals_xml_string(expected[1], &contents(&filename_fr));
    Ok(())
}

#[test]
fn testPullMessagesWithDefaultLocale() -> R {
    let t = TestCase::set_up();
    let filename_fr = t.create_file(&[("note", "NOTE")], "fr", "messages.%locale%.xlf");
    let filename_en = t.create_file(&[("note", "NOTE")], "en", "messages.%locale%.xlf");
    let locales = ["en", "fr"];
    let domains = ["messages"];

    let provider = MockProvider::new();
    provider.will_read(bag(vec![
        array_load(
            &[("note", "NOTE"), ("new.foo", "nouveauFoo")],
            "fr",
            "messages",
        ),
        array_load(&[("note", "NOTE"), ("new.foo", "newFoo")], "en", "messages"),
    ]));

    let mut tester = create_command_tester(&t, &provider, &locales, &domains, "fr")?;
    let display = execute(
        &mut tester,
        &[
            ("--locales", strings(&["en", "fr"])),
            ("--domains", strings(&["messages"])),
        ],
    )?;

    assert_read_once(&provider, &domains, &locales);
    assert_string_contains_string(
        "[OK] New translations from \"null\" has been written locally (for \"en, fr\" locale(s), and \"messages\" domain(s)).",
        &display,
    );
    let expected: [&str; 2] = [
        r#"<?xml version="1.0"?>
<xliff version="1.2" xmlns="urn:oasis:names:tc:xliff:document:1.2">
    <file source-language="fr" target-language="en" datatype="plaintext" original="file.ext">
        <header>
            <tool tool-id="symfony" tool-name="Symfony"/>
        </header>
        <body>
            <trans-unit id="5pyqChA" resname="new.foo">
                <source>new.foo</source>
                <target>newFoo</target>
            </trans-unit>
            <trans-unit id=".DOalbi" resname="note">
                <source>note</source>
                <target>NOTE</target>
            </trans-unit>
        </body>
    </file>
</xliff>"#,
        r#"<?xml version="1.0"?>
<xliff version="1.2" xmlns="urn:oasis:names:tc:xliff:document:1.2">
    <file source-language="fr" target-language="fr" datatype="plaintext" original="file.ext">
        <header>
            <tool tool-id="symfony" tool-name="Symfony"/>
        </header>
        <body>
            <trans-unit id="5pyqChA" resname="new.foo">
                <source>new.foo</source>
                <target>nouveauFoo</target>
            </trans-unit>
            <trans-unit id=".DOalbi" resname="note">
                <source>note</source>
                <target>NOTE</target>
            </trans-unit>
        </body>
    </file>
</xliff>"#,
    ];
    assert_xml_string_equals_xml_string(expected[0], &contents(&filename_en));
    assert_xml_string_equals_xml_string(expected[1], &contents(&filename_fr));
    Ok(())
}

#[test]
fn testPullMessagesMultipleDomains() -> R {
    let t = TestCase::set_up();
    let filename_messages = t.create_file(&[("note", "NOTE")], "en", "messages.%locale%.xlf");
    let filename_domain = t.create_file(&[("note", "NOTE")], "en", "domain.%locale%.xlf");
    let locales = ["en"];
    let domains = ["messages", "domain"];

    let provider = MockProvider::new();
    provider.will_read(bag(vec![
        array_load(&[("new.foo", "newFoo")], "en", "messages"),
        array_load(&[("new.foo", "newFoo")], "en", "domain"),
    ]));

    let mut tester = create_command_tester(&t, &provider, &locales, &domains, "en")?;
    let display = execute(
        &mut tester,
        &[
            ("--locales", strings(&["en"])),
            ("--domains", strings(&["messages", "domain"])),
        ],
    )?;

    assert_read_once(&provider, &domains, &locales);
    assert_string_contains_string(
        "[OK] New translations from \"null\" has been written locally (for \"en\" locale(s), and \"messages, domain\" domain(s)).",
        &display,
    );
    let expected: [&str; 2] = [
        r#"<?xml version="1.0"?>
<xliff version="1.2" xmlns="urn:oasis:names:tc:xliff:document:1.2">
    <file source-language="en" target-language="en" datatype="plaintext" original="file.ext">
        <header>
            <tool tool-id="symfony" tool-name="Symfony"/>
        </header>
        <body>
            <trans-unit id="5pyqChA" resname="new.foo">
                <source>new.foo</source>
                <target>newFoo</target>
            </trans-unit>
            <trans-unit id=".DOalbi" resname="note">
                <source>note</source>
                <target>NOTE</target>
            </trans-unit>
        </body>
    </file>
</xliff>"#,
        r#"<?xml version="1.0"?>
<xliff version="1.2" xmlns="urn:oasis:names:tc:xliff:document:1.2">
    <file source-language="en" target-language="en" datatype="plaintext" original="file.ext">
        <header>
            <tool tool-id="symfony" tool-name="Symfony"/>
        </header>
        <body>
            <trans-unit id="5pyqChA" resname="new.foo">
                <source>new.foo</source>
                <target>newFoo</target>
            </trans-unit>
            <trans-unit id=".DOalbi" resname="note">
                <source>note</source>
                <target>NOTE</target>
            </trans-unit>
        </body>
    </file>
</xliff>"#,
    ];
    assert_xml_string_equals_xml_string(expected[0], &contents(&filename_messages));
    assert_xml_string_equals_xml_string(expected[1], &contents(&filename_domain));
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
        "en",
        &["loco", "crowdin", "lokalise"],
    )?)?;

    let command: SharedCommand = application.get("translation:pull")?;
    let tester = CommandCompletionTester::new(command);
    assert_eq!(expected_suggestions, tester.complete(input)?.as_slice());
    Ok(())
}

#[test]
fn testPullWithoutDomainDiscovery() -> R {
    let t = TestCase::set_up();
    let provider = MockProvider::new();
    let collection = TranslationProviderCollection::new([(
        Key::from("custom"),
        Arc::clone(&provider) as Arc<dyn ProviderInterface>,
    )]);
    let command = TranslationPullCommand::command(
        collection,
        Arc::new(TranslationWriter::new()),
        Arc::new(TranslationReader::new()),
        "en",
        vec![t.translations()],
        &["en"],
    )?;
    let mut application = Application::default();
    application.add_command(command)?;
    let mut tester = CommandTester::new(application.find("translation:pull")?);

    let input = [
        (Key::from("provider"), Value::from("custom")),
        (Key::from("--force"), Value::Bool(true)),
    ];
    assert_eq!(
        0,
        tester.execute(input.into_iter().collect(), ExecuteOptions::default())?
    );
    assert_read_once(&provider, &[], &["en"]);
    Ok(())
}
