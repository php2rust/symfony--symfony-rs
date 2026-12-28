//! TranslationLintCommandTest.php at symfony/translation v8.2.2. Names and
//! assertions are PHPUnit's; the messages are PHP 8.4's (the
//! `\PHP_VERSION_ID < 80500` branch). The terminal is 120 columns wide: the
//! upstream expected text wraps there.
//!
//! Upstream: symfony/translation Tests/Command/TranslationLintCommandTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_translation::command::translation_lint_command::TranslationLintCommand;
use php2rs_rustfony_translation::{ArrayLoader, Translator};
use symfony_console::ConsoleError;
use symfony_console::application::{Application, SharedCommand};
use symfony_console::env::putenv;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};

use crate::common::{DefaultLocale, messages};

type R = Result<(), ConsoleError>;

fn translator() -> Arc<Translator> {
    let translator = Translator::new("en", None, None, false, PhpArray::new()).unwrap();
    translator.add_loader("array", Arc::new(ArrayLoader));
    Arc::new(translator)
}

fn add(translator: &Translator, pairs: &[(&str, &str)], locale: &str, domain: &str) {
    translator
        .add_resource("array", Value::Array(messages(pairs)), locale, Some(domain))
        .unwrap();
}

/// `createCommand($translator, $enabledLocales)`.
fn create_command(
    translator: Arc<Translator>,
    enabled_locales: &[&str],
) -> Result<SharedCommand, ConsoleError> {
    // The upstream expected text wraps at 120 columns. The overlay is per
    // thread, so other tests do not see it.
    putenv("COLUMNS", Some("120"));
    let mut application = Application::default();
    application.add_command(TranslationLintCommand::command(
        translator,
        enabled_locales,
    )?)?;
    application.find("lint:translations")
}

fn undecorated() -> ExecuteOptions {
    ExecuteOptions {
        decorated: Some(false),
        ..ExecuteOptions::default()
    }
}

/// `getNormalizedDisplay()`: each line right-trimmed.
fn normalized_display(tester: &mut CommandTester) -> Result<String, ConsoleError> {
    Ok(tester
        .get_display(true)?
        .split('\n')
        .map(str::trim_end)
        .collect::<Vec<_>>()
        .join("\n"))
}

#[test]
fn testLintCorrectTranslations() -> R {
    let _l = DefaultLocale::en();
    let translator = translator();
    add(&translator, &[("hello", "Hello!")], "en", "messages");
    add(
        &translator,
        &[
            ("hello_name", "Hello {name}!"),
            (
                "num_of_apples",
                "{apples, plural,\n    =0    {There are no apples}\n    =1    {There is one apple...}\n    other {There are # apples!}\n}",
            ),
        ],
        "en",
        "messages+intl-icu",
    );
    add(&translator, &[("hello", "Bonjour !")], "fr", "messages");
    add(
        &translator,
        &[
            ("hello_name", "Bonjour {name} !"),
            (
                "num_of_apples",
                "{apples, plural,\n    =0    {Il n'y a pas de pommes}\n    =1    {Il y a une pomme}\n    other {Il y a # pommes !}\n}",
            ),
        ],
        "fr",
        "messages+intl-icu",
    );

    let mut tester = CommandTester::new(create_command(translator, &["en", "fr"])?);
    let status = tester.execute(PhpArray::new(), undecorated())?;

    assert_eq!(0, status);
    let display = normalized_display(&mut tester)?;
    assert!(
        display.contains("[OK] All translations are valid."),
        "{display}"
    );
    Ok(())
}

#[test]
fn testLintMalformedIcuTranslations() -> R {
    let _l = DefaultLocale::en();
    let translator = translator();
    add(&translator, &[("hello", "Hello!")], "en", "messages");
    add(
        &translator,
        &[
            ("hello_name", "Hello {name}!"),
            // Missing "other" case
            (
                "num_of_apples",
                "{apples, plural,\n    =0    {There are no apples}\n    =1    {There is one apple...}\n}",
            ),
        ],
        "en",
        "messages+intl-icu",
    );
    add(&translator, &[("hello", "Bonjour !")], "fr", "messages");
    add(
        &translator,
        &[
            // Missing "}"
            ("hello_name", "Bonjour {name !"),
            // "other" is translated
            (
                "num_of_apples",
                "{apples, plural,\n    =0    {Il n'y a pas de pommes}\n    =1    {Il y a une pomme}\n    autre {Il y a # pommes !}\n}",
            ),
        ],
        "fr",
        "messages+intl-icu",
    );

    let mut tester = CommandTester::new(create_command(translator, &["en", "fr"])?);
    assert_eq!(1, tester.execute(PhpArray::new(), undecorated())?);

    let display = normalized_display(&mut tester)?;
    assert!(
        display.contains(concat!(
            " -------- ---------- --------\n",
            "  Locale   Domains    Valid?\n",
            " -------- ---------- --------\n",
            "  en       messages   No\n",
            "  fr       messages   No\n",
            " -------- ---------- --------",
        )),
        "{display}"
    );
    assert!(
        display.contains(concat!(
            "Errors for locale \"en\" and domain \"messages\"\n",
            "--------------------------------------------\n",
            "\n",
            " Translation key \"num_of_apples\" is invalid:\n",
            "\n",
            " [ERROR] Invalid message format (error #65807): msgfmt_create: message formatter creation failed:\n",
            "         U_DEFAULT_KEYWORD_MISSING",
        )),
        "{display}"
    );
    assert!(
        display.contains(concat!(
            "Errors for locale \"fr\" and domain \"messages\"\n",
            "--------------------------------------------\n",
            "\n",
            " Translation key \"hello_name\" is invalid:\n",
            "\n",
            " [ERROR] Invalid message format (error #65799): pattern syntax error (parse error at offset 9, after \"Bonjour {\", before\n",
            "         or at \"name !\"): U_PATTERN_SYNTAX_ERROR\n",
            "\n",
            " Translation key \"num_of_apples\" is invalid:\n",
            "\n",
            " [ERROR] Invalid message format (error #65807): msgfmt_create: message formatter creation failed:\n",
            "         U_DEFAULT_KEYWORD_MISSING",
        )),
        "{display}"
    );
    Ok(())
}

#[test]
fn testLintMalformedTranslationsWithMarkupInKey() -> R {
    let _l = DefaultLocale::en();
    let translator = translator();
    add(
        &translator,
        &[("<comment>invalid_key</comment>", "{unclosed")],
        "en",
        "messages+intl-icu",
    );

    let mut tester = CommandTester::new(create_command(translator, &["en"])?);

    assert_eq!(1, tester.execute(PhpArray::new(), undecorated())?);

    let display = normalized_display(&mut tester)?;
    assert!(
        display.contains("Translation key \"<comment>invalid_key</comment>\" is invalid:"),
        "{display}"
    );
    Ok(())
}
