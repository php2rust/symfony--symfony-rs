//! Port of Tests/Command/DebugCommandTest.php. The project directory is
//! `tests/fixtures` (upstream's `Tests/Fixtures`: `templates/` and
//! `vendors/`), the environment the `twig` service on a
//! `FilesystemLoader` of it. The expected outputs of
//! `getDebugTemplateNameTestData()` are upstream's, in
//! `tests/fixtures/debug_command/template_names.json`.
//!
//! Upstream: symfony/twig-bridge Tests/Command/DebugCommandTest.php

use std::collections::HashMap;
use std::sync::{Arc, LazyLock};

use php_value::{PhpArray, PhpObject, Value};
use rstest::rstest;
use serde_json::Value as Json;
use symfony_console::ConsoleError;
use symfony_console::application::{Application, SharedCommand};
use symfony_console::tester::command_completion_tester::CommandCompletionTester;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};
use symfony_twig_bridge::command::DebugCommand;
use symfony_twig_bridge::service::{ChainLoaderObject, EnvironmentObject, FilesystemLoaderObject};
use symfony_var_dumper::test::var_dumper_test_trait::string_matches_format;

type R = Result<(), ConsoleError>;

/// `\dirname(__DIR__).\DIRECTORY_SEPARATOR.'Fixtures'`.
const PROJECT_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures");

/// The `output` of each `getDebugTemplateNameTestData()` row, by name.
static TEMPLATE_NAMES: LazyLock<HashMap<String, Json>> = LazyLock::new(|| {
    serde_json::from_str(include_str!(
        "../fixtures/debug_command/template_names.json"
    ))
    .unwrap()
});

/// `$defaultPaths` of `getDebugTemplateNameTestData()`.
const DEFAULT_PATHS: &[(&str, Option<&str>)] = &[
    ("templates/", None),
    ("templates/bundles/TwigBundle/", Some("Twig")),
    ("vendors/twig-bundle/Resources/views/", Some("Twig")),
];

/// `createCommandTester($paths, $bundleMetadata, $defaultPath,
/// $useChainLoader, $globals)`.
fn create_command_tester(
    paths: &[(&str, Option<&str>)],
    bundle_metadata: &[(&str, &str)],
    default_path: Option<&str>,
    use_chain_loader: bool,
    globals: &[(&str, Value)],
) -> Result<CommandTester, ConsoleError> {
    let loader = FilesystemLoaderObject::new(Vec::new(), Some(PROJECT_DIR.to_owned())).unwrap();
    for (path, namespace) in paths {
        let mut arguments = vec![Value::string(*path)];
        if let Some(namespace) = namespace {
            arguments.push(Value::string(*namespace));
        }
        loader.call_method("addPath", &arguments).unwrap().unwrap();
    }

    let mut loader = Value::Object(Arc::new(loader));
    if use_chain_loader {
        loader = Value::Object(Arc::new(ChainLoaderObject::new(vec![loader])));
    }

    let environment = EnvironmentObject::new(loader, PhpArray::new());
    for (name, value) in globals {
        environment.add_global(name, value.clone()).unwrap();
    }

    let mut application = Application::default();
    application.add_command(DebugCommand::command(
        None,
        DebugCommand::new(
            environment,
            Some(PROJECT_DIR.to_owned()),
            bundle_metadata
                .iter()
                .map(|(name, path)| ((*name).to_owned(), (*path).to_owned()))
                .collect(),
            default_path.map(str::to_owned),
            None,
        ),
    )?)?;
    let command = application.find("debug:twig")?;

    Ok(CommandTester::new(command))
}

/// `createCommandTester()` with the defaults.
fn default_command_tester() -> Result<CommandTester, ConsoleError> {
    create_command_tester(&[], &[], None, false, &[])
}

fn input(entries: Vec<(&str, Value)>) -> PhpArray {
    let mut array = PhpArray::new();
    for (key, value) in entries {
        array.insert(key, value);
    }
    array
}

/// `['decorated' => $decorated]`.
fn decorated(decorated: bool) -> ExecuteOptions {
    ExecuteOptions {
        decorated: Some(decorated),
        ..ExecuteOptions::default()
    }
}

/// `json_decode($display, true)` as serde JSON.
fn json_decode(display: &str) -> Json {
    serde_json::from_str(display).unwrap_or(Json::Null)
}

#[test]
fn testDebugCommand() -> R {
    let mut tester = default_command_tester()?;
    let ret = tester.execute(PhpArray::new(), decorated(false))?;

    assert_eq!(0, ret, "Returns 0 in case of success");
    assert!(tester.get_display(false)?.trim().contains("Functions"));
    Ok(())
}

#[test]
fn testFilterAndJsonFormatOptions() -> R {
    let mut tester = default_command_tester()?;
    let ret = tester.execute(
        input(vec![
            ("--filter", Value::string("abs")),
            ("--format", Value::string("json")),
        ]),
        decorated(false),
    )?;

    let expected = serde_json::json!({
        "filters": {"abs": []},
    });

    assert_eq!(0, ret, "Returns 0 in case of success");
    assert_eq!(expected, json_decode(&tester.get_display(true)?));
    Ok(())
}

#[test]
fn testWarningsWrongBundleOverriding() -> R {
    let bundle_metadata = [
        ("TwigBundle", "vendor/twig-bundle/"),
        ("WebProfilerBundle", "vendor/web-profiler-bundle/"),
    ];
    let default_path = format!("{PROJECT_DIR}/templates");

    let mut tester = create_command_tester(&[], &bundle_metadata, Some(&default_path), false, &[])?;
    let ret = tester.execute(
        input(vec![
            ("--filter", Value::string("unknown")),
            ("--format", Value::string("json")),
        ]),
        decorated(false),
    )?;

    let expected = serde_json::json!({"warnings": [
        "Path \"templates/bundles/UnknownBundle\" not matching any bundle found",
        "Path \"templates/bundles/WebProfileBundle\" not matching any bundle found, did you mean \"WebProfilerBundle\"?",
    ]});

    assert_eq!(0, ret, "Returns 0 in case of success");
    assert_eq!(expected, json_decode(&tester.get_display(true)?));
    Ok(())
}

#[test]
fn testMalformedTemplateName() -> R {
    let error = default_command_tester()?
        .execute(
            input(vec![("name", Value::string("@foo"))]),
            ExecuteOptions::default(),
        )
        .expect_err("InvalidArgumentException");

    assert!(
        matches!(error, ConsoleError::InvalidArgument(_)),
        "{}",
        error.class()
    );
    assert_eq!(
        "Malformed namespaced template name \"@foo\" (expecting \"@namespace/template_name\").",
        error.message()
    );
    Ok(())
}

/// `getDebugTemplateNameTestData()`: the row (its name and output are in
/// the JSON file) and its paths.
#[rstest]
#[case::no_template_paths_configured_for_your_application(
    "no template paths configured for your application",
    &[("vendors/twig-bundle/Resources/views/", Some("Twig"))]
)]
#[case::no_matched_template("no matched template", DEFAULT_PATHS)]
#[case::matched_file("matched file", DEFAULT_PATHS)]
#[case::overridden_files("overridden files", DEFAULT_PATHS)]
#[case::template_namespace_alternative("template namespace alternative", DEFAULT_PATHS)]
#[case::template_name_alternative("template name alternative", DEFAULT_PATHS)]
fn testDebugTemplateName(#[case] row: &str, #[case] paths: &[(&str, Option<&str>)]) -> R {
    let data = &TEMPLATE_NAMES[row];
    let name = data["name"].as_str().unwrap();
    let output = data["output"].as_str().unwrap();

    let mut tester = create_command_tester(paths, &[], None, false, &[])?;
    let ret = tester.execute(input(vec![("name", Value::string(name))]), decorated(false))?;

    assert_eq!(0, ret, "Returns 0 in case of success");
    let display = tester.get_display(true)?;
    assert!(
        string_matches_format(output.as_bytes(), display.as_bytes()),
        "format:\n{output}\ndisplay:\n{display}"
    );
    Ok(())
}

#[test]
fn testDebugTemplateNameWithChainLoader() -> R {
    let mut tester = create_command_tester(&[("templates/", None)], &[], None, true, &[])?;
    let ret = tester.execute(
        input(vec![("name", Value::string("base.html.twig"))]),
        decorated(false),
    )?;

    assert_eq!(0, ret, "Returns 0 in case of success");
    assert!(tester.get_display(false)?.contains("[OK]"));
    Ok(())
}

#[test]
fn testWithGlobals() -> R {
    let message = "<error>foo</error>";
    let mut tester = create_command_tester(
        &[],
        &[],
        None,
        false,
        &[("message", Value::string(message))],
    )?;
    tester.execute(PhpArray::new(), decorated(true))?;
    let display = tester.get_display(false)?;
    // json_encode($message)
    assert!(display.contains("\"<error>foo<\\/error>\""), "{display}");
    Ok(())
}

#[test]
fn testWithGlobalsJson() -> R {
    let mut tester = create_command_tester(
        &[],
        &[],
        None,
        false,
        &[("message", Value::string("<error>foo</error>"))],
    )?;
    tester.execute(
        input(vec![("--format", Value::string("json"))]),
        decorated(true),
    )?;
    let display = json_decode(&tester.get_display(false)?);
    assert_eq!(
        serde_json::json!({"message": "<error>foo</error>"}),
        display["globals"]
    );
    Ok(())
}

#[test]
fn testWithFilter() -> R {
    let mut tester = default_command_tester()?;
    tester.execute(
        input(vec![("--format", Value::string("json"))]),
        decorated(false),
    )?;
    let display1 = json_decode(&tester.get_display(false)?);
    tester.execute(
        input(vec![
            ("--filter", Value::string("date")),
            ("--format", Value::string("json")),
        ]),
        decorated(false),
    )?;
    let display2 = json_decode(&tester.get_display(false)?);
    assert_ne!(display1, display2);
    Ok(())
}

/// `provideCompletionSuggestions()`.
#[rstest]
#[case::name(&["email"], &[])]
#[case::option_format(&["--format", ""], &["txt", "json"])]
fn testComplete(#[case] input: &[&str], #[case] expected_suggestions: &[&str]) -> R {
    let loader = FilesystemLoaderObject::new(Vec::new(), Some(PROJECT_DIR.to_owned())).unwrap();
    let environment = EnvironmentObject::new(Value::Object(Arc::new(loader)), PhpArray::new());

    let mut application = Application::default();
    application.add_command(DebugCommand::command(
        None,
        DebugCommand::new(
            environment,
            Some(PROJECT_DIR.to_owned()),
            Vec::new(),
            None,
            None,
        ),
    )?)?;

    let command: SharedCommand = application.find("debug:twig")?;
    let tester = CommandCompletionTester::new(command);
    let suggestions = tester.complete(input)?;
    assert_eq!(expected_suggestions, suggestions);
    Ok(())
}
