//! Port of Symfony\Bundle\FrameworkBundle\Tests\Functional\ConfigDumpReferenceCommandTest.php.
//!
//! The kernel is upstream's functional `AppKernel` with the `ConfigDump`
//! test case (`functional_app`, bundles in `functional_config_bundles`).
//! Each `#[TestWith]` case runs in its own var directory. The runs that
//! render no title, table or block are also compared with PHP's
//! (`data/functional/ConfigDump.json`; the recorder's PHP has no intl,
//! which those need), and so are the completions.
//!
//! Upstream: symfony/framework-bundle Tests/Functional/ConfigDumpReferenceCommandTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_framework_bundle::command::config_dump_reference_command::ConfigDumpReferenceCommand;
use php2rs_rustfony_framework_bundle::console::Application;
use php2rs_rustfony_framework_bundle::test::{KernelTestCaseHooks as _, TestKernel};
use rstest::rstest;
use symfony_config::definition::ConfigurationInterface;
use symfony_config::definition::builder::TreeBuilder;
use symfony_config::loader::LoaderInterface;
use symfony_console::application::SharedCommand;
use symfony_console::input::input::Input;
use symfony_console::output::null_output::NullOutput;
use symfony_console::tester::command_completion_tester::CommandCompletionTester;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_dependency_injection::exception::Result;
use symfony_dependency_injection::extension::ExtensionInterface;
use symfony_dependency_injection::kernel::BundleInterface;
use symfony_dependency_injection::loader::SharedContainer;
use symfony_http_kernel::bundle::{Bundle, BundleSubclass};
use symfony_http_kernel::kernel::{AppKernel, Kernel, KernelSubclass};

use super::functional_app::{Case, data, recorded_kernel_parts, with_test_case};
use super::functional_client::{SymfonyCli, without_comment_marks};
use super::micro_kernel_trait::TempDir;

const CLASS: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\ConfigDumpReferenceCommandTest";

/// `createApplication($debug)`: the application of a new kernel, after a
/// first `doRun()`.
fn create_application(case: &Case, debug: bool) -> (TestKernel, Application) {
    let kernel = case
        .hooks()
        .create_kernel(
            case,
            &php_array![
                "debug" => debug,
                "test_case" => "ConfigDump",
                "root_config" => "config.yml",
            ],
        )
        .expect("createKernel");
    let mut application = Application::new(kernel.clone()).expect("new Application");
    let mut input = Input::array(PhpArray::new(), None).expect("ArrayInput");
    application
        .do_run(&mut input, &mut NullOutput::new())
        .expect("doRun");

    (kernel, application)
}

/// `createCommandTester($debug)`.
fn create_command_tester(case: &Case, debug: bool) -> CommandTester {
    let (_, mut application) = create_application(case, debug);
    let command = application
        .find("config:dump-reference")
        .expect("config:dump-reference");

    CommandTester::new(command)
}

/// The test `name` with `debug` (`#[TestWith([true])]`,
/// `#[TestWith([false])]`).
fn test(name: &str, body: impl Fn(&Case, bool)) {
    for debug in [true, false] {
        with_test_case(CLASS, &format!("{name}-{debug}"), |case| {
            body(case, debug);
        });
    }
}

fn execute(tester: &mut CommandTester, input: PhpArray) -> i64 {
    tester
        .execute(input, ExecuteOptions::default())
        .expect("execute")
}

fn display(tester: &mut CommandTester) -> String {
    tester.get_display(false).expect("display")
}

#[test]
fn testShowList() {
    test("testShowList", |case, debug| {
        let _cli = SymfonyCli::start();
        let mut tester = create_command_tester(case, debug);
        let ret = execute(&mut tester, PhpArray::new());
        let display = display(&mut tester);

        assert_eq!(0, ret, "Returns 0 in case of success");
        assert!(
            display
                .contains("Available registered bundles with their extension alias if available"),
            "{display}"
        );
        assert!(
            display.contains("  DefaultConfigTestBundle            default_config_test"),
            "{display}"
        );
        assert!(
            display.contains("  ExtensionWithoutConfigTestBundle   extension_without_config_test"),
            "{display}"
        );
        assert!(
            display.contains("  FrameworkBundle                    framework"),
            "{display}"
        );
        assert!(
            display.contains("  TestBundle                         test"),
            "{display}"
        );
        assert!(
            display.contains("Available registered non-bundle extension aliases"),
            "{display}"
        );
        assert!(display.contains("  foo"), "{display}");
        assert!(display.contains("  test_dump"), "{display}");
        let text = without_comment_marks(&display);
        for expected in [
            "symfony console config:dump-reference FrameworkBundle",
            "symfony console config:dump-reference FrameworkBundle http_client.default_options",
        ] {
            assert!(text.contains(expected), "{expected}: {text}");
        }
    });
}

#[test]
fn testDumpKernelExtension() {
    test("testDumpKernelExtension", |case, debug| {
        let mut tester = create_command_tester(case, debug);
        let ret = execute(&mut tester, php_array!["name" => "foo"]);
        let display = display(&mut tester);

        assert_eq!(0, ret, "Returns 0 in case of success");
        assert!(display.contains("foo:"), "{display}");
        assert!(display.contains("    bar"), "{display}");
    });
}

#[test]
fn testDumpBundleName() {
    test("testDumpBundleName", |case, debug| {
        let mut tester = create_command_tester(case, debug);
        let ret = execute(&mut tester, php_array!["name" => "TestBundle"]);
        let display = display(&mut tester);

        assert_eq!(0, ret, "Returns 0 in case of success");
        assert!(display.contains("test:"), "{display}");
        assert!(display.contains("    custom:"), "{display}");
    });
}

#[test]
fn testDumpExtensionConfigWithoutBundle() {
    test("testDumpExtensionConfigWithoutBundle", |case, debug| {
        let mut tester = create_command_tester(case, debug);
        let ret = execute(&mut tester, php_array!["name" => "test_dump"]);

        assert_eq!(0, ret, "Returns 0 in case of success");
        assert!(display(&mut tester).contains("enabled:              true"));
    });
}

#[test]
fn testDumpAtPath() {
    test("testDumpAtPath", |case, debug| {
        let mut tester = create_command_tester(case, debug);
        let ret = execute(&mut tester, php_array!["name" => "test", "path" => "array"]);

        assert_eq!(0, ret, "Returns 0 in case of success");
        assert_eq!(
            concat!(
                "# Default configuration for extension with alias: \"test\" at path \"array\"\n",
                "array:\n",
                "    child1:               ~\n",
                "    child2:               ~\n",
                "\n",
            ),
            tester.get_display(true).expect("display")
        );
    });
}

#[test]
fn testDumpAtAliasedPath() {
    with_test_case(CLASS, "testDumpAtAliasedPath", |case| {
        let mut tester = create_command_tester(case, true);
        let ret = execute(
            &mut tester,
            php_array!["name" => "framework", "path" => "cache.app"],
        );
        let display = display(&mut tester);

        assert_eq!(0, ret);
        for expected in [
            "\"framework.cache\" is an alias of the \"cache\" configuration.",
            "# Default configuration for extension with alias: \"cache\" at path \"app\"",
            "app:                  cache.adapter.filesystem",
        ] {
            assert!(display.contains(expected), "{expected}: {display}");
        }
    });
}

#[test]
fn testDumpAtPathXml() {
    test("testDumpAtPathXml", |case, debug| {
        let mut tester = create_command_tester(case, debug);
        let ret = execute(
            &mut tester,
            php_array!["name" => "test", "path" => "array", "--format" => "xml"],
        );

        assert_eq!(1, ret);
        assert!(
            display(&mut tester)
                .contains("[ERROR] The \"path\" option is only available for the \"yaml\" format.")
        );
    });
}

#[test]
fn testDumpFrameworkBundle() {
    for format in ["yaml", "xml"] {
        with_test_case(
            CLASS,
            &format!("testDumpFrameworkBundle-{format}"),
            |case| {
                let mut tester = create_command_tester(case, true);
                let ret = execute(
                    &mut tester,
                    php_array!["name" => "framework", "--format" => format],
                );

                assert_eq!(0, ret, "Returns 0 in case of success");
                assert!(display(&mut tester).contains("%env(default::SYMFONY_TRUSTED_PROXIES)%"));
            },
        );
    }
}

/// The bundles of the components that need not be installed, and their
/// aliases.
const COMPONENT_BUNDLES: [(&str, &str); 29] = [
    ("Symfony\\Component\\Asset\\AssetBundle", "asset"),
    (
        "Symfony\\Component\\Serializer\\SerializerBundle",
        "serializer",
    ),
    (
        "Symfony\\Component\\Validator\\ValidationBundle",
        "validation",
    ),
    (
        "Symfony\\Component\\Translation\\TranslationBundle",
        "translation",
    ),
    ("Symfony\\Component\\WebLink\\WebLinkBundle", "web_link"),
    ("Symfony\\Component\\Lock\\LockBundle", "lock"),
    (
        "Symfony\\Component\\Messenger\\MessengerBundle",
        "messenger",
    ),
    (
        "Symfony\\Component\\Semaphore\\SemaphoreBundle",
        "semaphore",
    ),
    ("Symfony\\Component\\Workflow\\WorkflowBundle", "workflow"),
    (
        "Symfony\\Component\\RemoteEvent\\RemoteEventBundle",
        "remote_event",
    ),
    (
        "Symfony\\Component\\HtmlSanitizer\\HtmlSanitizerBundle",
        "html_sanitizer",
    ),
    ("Symfony\\Component\\TypeInfo\\TypeInfoBundle", "type_info"),
    (
        "Symfony\\Component\\PropertyAccess\\PropertyAccessBundle",
        "property_access",
    ),
    (
        "Symfony\\Component\\PropertyInfo\\PropertyInfoBundle",
        "property_info",
    ),
    ("Symfony\\Component\\Uid\\UidBundle", "uid"),
    (
        "Symfony\\Component\\Scheduler\\SchedulerBundle",
        "scheduler",
    ),
    (
        "Symfony\\Component\\JsonStreamer\\JsonStreamerBundle",
        "json_streamer",
    ),
    (
        "Symfony\\Component\\AssetMapper\\AssetMapperBundle",
        "asset_mapper",
    ),
    (
        "Symfony\\Component\\RateLimiter\\RateLimiterBundle",
        "rate_limiter",
    ),
    ("Symfony\\Component\\Webhook\\WebhookBundle", "webhook"),
    (
        "Symfony\\Component\\HttpClient\\HttpClientBundle",
        "http_client",
    ),
    ("Symfony\\Component\\Mailer\\MailerBundle", "mailer"),
    ("Symfony\\Component\\Notifier\\NotifierBundle", "notifier"),
    ("Symfony\\Component\\Process\\ProcessBundle", "process"),
    ("Symfony\\Component\\JsonPath\\JsonPathBundle", "json_path"),
    ("Symfony\\Component\\Mime\\MimeBundle", "mime"),
    (
        "Symfony\\Component\\ObjectMapper\\ObjectMapperBundle",
        "object_mapper",
    ),
    (
        "Symfony\\Component\\KeyManagement\\KeyManagementBundle",
        "key_management",
    ),
    (
        "Symfony\\Component\\JsonSchema\\JsonSchemaBundle",
        "json_schema",
    ),
];

/// `provideCompletionSuggestions()`.
fn completion_suggestions() -> Vec<(&'static str, bool, Vec<&'static str>, Vec<&'static str>)> {
    let name = vec![
        "foo",
        "default_config_test",
        "extension_without_config_test",
        "services",
        "console",
        "router",
        "cache",
        "asset",
        "serializer",
        "validation",
        "translation",
        "web_link",
        "lock",
        "messenger",
        "semaphore",
        "workflow",
        "remote_event",
        "html_sanitizer",
        "type_info",
        "property_access",
        "property_info",
        "uid",
        "scheduler",
        "json_streamer",
        "asset_mapper",
        "rate_limiter",
        "webhook",
        "http_client",
        "mailer",
        "notifier",
        "process",
        "json_path",
        "mime",
        "object_mapper",
        "key_management",
        "json_schema",
        "framework",
        "test",
        "test_dump",
        "DefaultConfigTestBundle",
        "ExtensionWithoutConfigTestBundle",
        "ServicesBundle",
        "ConsoleBundle",
        "RouterBundle",
        "CacheBundle",
        "AssetBundle",
        "SerializerBundle",
        "ValidationBundle",
        "TranslationBundle",
        "WebLinkBundle",
        "LockBundle",
        "MessengerBundle",
        "SemaphoreBundle",
        "WorkflowBundle",
        "RemoteEventBundle",
        "HtmlSanitizerBundle",
        "TypeInfoBundle",
        "PropertyAccessBundle",
        "PropertyInfoBundle",
        "UidBundle",
        "SchedulerBundle",
        "JsonStreamerBundle",
        "AssetMapperBundle",
        "RateLimiterBundle",
        "WebhookBundle",
        "HttpClientBundle",
        "MailerBundle",
        "NotifierBundle",
        "ProcessBundle",
        "JsonPathBundle",
        "MimeBundle",
        "ObjectMapperBundle",
        "KeyManagementBundle",
        "JsonSchemaBundle",
        "FrameworkBundle",
        "ServicesInBuildTestBundle",
        "TestBundle",
    ];
    let option_format = vec!["yaml", "xml"];
    vec![
        ("name, no debug", false, vec![""], name.clone()),
        ("name, debug", true, vec![""], name),
        (
            "option --format, no debug",
            false,
            vec!["--format", ""],
            option_format.clone(),
        ),
        (
            "option --format, debug",
            true,
            vec!["--format", ""],
            option_format,
        ),
    ]
}

#[test]
fn testComplete() {
    for (name, debug, input, expected_suggestions) in completion_suggestions() {
        with_test_case(CLASS, &format!("testComplete-{name}"), |case| {
            let (_, mut application) = create_application(case, debug);

            application
                .add_command(SharedCommand::new(
                    ConfigDumpReferenceCommand::command().expect("new ConfigDumpReferenceCommand"),
                ))
                .expect("addCommand");
            let tester = CommandCompletionTester::new(
                application
                    .get("config:dump-reference")
                    .expect("config:dump-reference"),
            );
            let suggestions = tester.complete(&input).expect("complete");
            // registered through `#[RequiredBundle(..., ignoreOnInvalid:
            // true)]`, so absent when the component is not installed
            let (classes, ..) = recorded_kernel_parts("ConfigDump").expect("recorded");
            let is_installed = |bundle: &str| {
                COMPONENT_BUNDLES.iter().all(|(class, alias)| {
                    !class.ends_with(&format!("\\{bundle}")) && *alias != bundle
                        || classes.class(class).is_some()
                })
            };
            let expected_suggestions: Vec<&str> = expected_suggestions
                .into_iter()
                .filter(|suggestion| is_installed(suggestion))
                .collect();
            assert_eq!(expected_suggestions, suggestions, "{name}");
        });
    }
}

/// The recorder's runs, in its order.
fn recorded_runs() -> Vec<PhpArray> {
    vec![
        php_array!["name" => "foo"],
        php_array!["name" => "TestBundle"],
        php_array!["name" => "test_dump"],
        php_array!["name" => "test", "path" => "array"],
        php_array!["name" => "framework", "--format" => "yaml"],
        php_array!["name" => "framework", "--format" => "xml"],
        php_array!["name" => "DefaultConfigTestBundle", "--format" => "xml"],
        php_array!["name" => "test", "--format" => "json"],
        php_array!["name" => "test", "path" => "unknown"],
        php_array!["name" => "ExtensionWithoutConfigTestBundle"],
    ]
}

/// Each run gives PHP's status code and display, or PHP's exception,
/// with and without debug.
#[test]
fn the_runs_are_php_s() {
    for (key, debug) in [("config.yml", false), ("config.yml debug", true)] {
        let recorded = &data("ConfigDump").expect("recorded")["kernels"][key];
        let runs = recorded["commands"]["reference"]
            .as_array()
            .expect("runs")
            .clone();
        with_test_case(CLASS, &format!("recorded-{debug}"), |case| {
            assert_eq!(runs.len(), recorded_runs().len());
            for (input, expected) in recorded_runs().into_iter().zip(runs) {
                let mut tester = create_command_tester(case, debug);
                let actual = match tester.execute(
                    input,
                    ExecuteOptions {
                        decorated: Some(false),
                        ..ExecuteOptions::default()
                    },
                ) {
                    Ok(status) => serde_json::json!({
                        "status": status,
                        "display": display(&mut tester),
                    }),
                    Err(e) => serde_json::json!({"exception": [e.class(), e.message()]}),
                };
                assert_eq!(expected, actual, "{key}");
            }
        });
    }
}

/// The completions are PHP's.
#[test]
fn the_completions_are_php_s() {
    for (key, debug) in [("config.yml", false), ("config.yml debug", true)] {
        let recorded = &data("ConfigDump").expect("recorded")["kernels"][key];
        let expected = recorded["completions"]["config:dump-reference"].clone();
        with_test_case(CLASS, &format!("recorded-completions-{debug}"), |case| {
            let (_, mut application) = create_application(case, debug);
            let tester = CommandCompletionTester::new(
                application.get("config:dump-reference").expect("command"),
            );
            let actual: Vec<Vec<String>> = [vec![""], vec!["--format", ""]]
                .iter()
                .map(|input| tester.complete(input).expect("complete"))
                .collect();
            assert_eq!(expected, serde_json::json!(actual), "{key}");
        });
    }
}

/// The extension of testDumpReferenceWithMarkup, its own configuration.
#[derive(Clone, Copy)]
struct MarkupExtension;

impl ConfigurationInterface for MarkupExtension {
    fn get_config_tree_builder(&self) -> std::result::Result<TreeBuilder, symfony_config::Error> {
        let tree_builder = TreeBuilder::new("markup_test")?;
        tree_builder
            .get_root_node()
            .children()
            .scalar_node("value")?
            .default_value(Value::from("<info>tag</info></error>"))?
            .info("<info>hint</info></error>")
            .end()
            .end();

        Ok(tree_builder)
    }
}

impl ExtensionInterface for MarkupExtension {
    fn class(&self) -> &'static str {
        "MarkupTestExtension"
    }

    fn load(&self, _: &[Value], _: &mut ContainerBuilder) -> Result<()> {
        Ok(())
    }

    fn get_alias(&self) -> String {
        "markup_test".to_owned()
    }

    fn get_configuration(
        &self,
        _: &[Value],
        _: &ContainerBuilder,
    ) -> Option<Box<dyn ConfigurationInterface>> {
        Some(Box::new(*self))
    }
}

/// `MarkupTestBundle`.
struct MarkupBundle;

impl BundleSubclass for MarkupBundle {
    fn file_name(&self) -> String {
        file!().to_owned()
    }

    fn create_container_extension(_: &Bundle<Self>) -> Result<Option<Arc<dyn ExtensionInterface>>> {
        Ok(Some(Arc::new(MarkupExtension)))
    }
}

/// The kernel of testDumpReferenceWithMarkup.
struct MarkupKernel {
    dir: String,
}

impl KernelSubclass for MarkupKernel {
    fn class(&self) -> &'static str {
        "MarkupTestKernel"
    }

    fn register_bundles(&self, _: &AppKernel<Self>) -> Result<Vec<Arc<dyn BundleInterface>>> {
        Ok(vec![Arc::new(Bundle::new(
            "MarkupTestBundle",
            MarkupBundle,
        ))])
    }

    fn register_container_configuration(
        &self,
        _: &AppKernel<Self>,
        _: &SharedContainer,
        _: &Arc<dyn LoaderInterface>,
    ) -> Result<()> {
        Ok(())
    }

    fn get_project_dir(&self, _: &AppKernel<Self>) -> Result<String> {
        Ok(self.dir.clone())
    }

    fn class_registry(&self) -> Option<Arc<ClassRegistry>> {
        let mut classes = ClassRegistry::new();
        classes.add_class(ClassMetadata::interface(
            "Symfony\\Component\\HttpKernel\\KernelInterface",
        ));
        Some(Arc::new(classes))
    }
}

#[rstest]
#[case::yaml("yaml", ["    # <info>hint</info></error>", "    value:                '<info>tag</info></error>'"])]
#[case::xml("xml", ["<!-- value: <info>hint</info></error> -->", "<config value=\"<info>tag</info></error>\" />"])]
fn testDumpReferenceWithMarkup(#[case] format: &str, #[case] expected_lines: [&str; 2]) {
    let dir = TempDir::new(&format!("sf_config_dump_markup_{format}"));
    let kernel: TestKernel =
        Kernel::create("test", false, MarkupKernel { dir: dir.0.clone() }).expect("the kernel");
    let mut application = Application::new(kernel).expect("new Application");
    application
        .add_command(ConfigDumpReferenceCommand::command().expect("new ConfigDumpReferenceCommand"))
        .expect("addCommand");
    let command = application
        .find("config:dump-reference")
        .expect("config:dump-reference");
    let mut tester = CommandTester::new(command);

    let ret = tester
        .execute(
            php_array!["name" => "markup_test", "--format" => format],
            ExecuteOptions {
                decorated: Some(true),
                ..ExecuteOptions::default()
            },
        )
        .expect("execute");

    assert_eq!(0, ret);
    let display = display(&mut tester);
    for expected in expected_lines {
        assert!(display.contains(expected), "{expected}: {display}");
    }
}
