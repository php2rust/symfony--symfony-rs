//! Port of Symfony\Bundle\FrameworkBundle\Tests\Functional\ConfigDebugCommandTest.php.
//!
//! The kernel is upstream's functional `AppKernel` with the `ConfigDump`
//! test case (`functional_app`, bundles in `functional_config_bundles`).
//! Each `#[TestWith]` case (debug on, then off) runs in its own var
//! directory. The runs that render no title, table or block are also
//! compared with PHP's (`data/functional/ConfigDump.json`; the
//! recorder's PHP has no intl, which those need), and so are the
//! completions.
//!
//! Upstream: symfony/framework-bundle Tests/Functional/ConfigDebugCommandTest.php

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value, php_array};
use php2rs_rustfony_framework_bundle::console::Application;
use php2rs_rustfony_framework_bundle::test::TestKernel;
use symfony_console::exception::ConsoleError;
use symfony_console::input::input::Input;
use symfony_console::output::null_output::NullOutput;
use symfony_console::tester::command_completion_tester::CommandCompletionTester;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};

use super::functional_app::{Case, data, project_dir, with_test_case};
use super::functional_client::{SymfonyCli, without_comment_marks};
use super::functional_test_bundle::StatefulEnvVarLoader;

const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\ConfigDebugCommandTest";

/// `createApplication($debug)`: the booted kernel's application, after a
/// first `doRun()`.
fn create_application(case: &Case, debug: bool) -> (TestKernel, Application) {
    let kernel = case
        .boot_kernel(&php_array![
            "debug" => debug,
            "test_case" => "ConfigDump",
            "root_config" => "config.yml",
        ])
        .expect("bootKernel");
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
    let command = application.find("debug:config").expect("debug:config");

    CommandTester::new(command)
}

/// The test `name` with `debug` (`#[TestWith([true])]`,
/// `#[TestWith([false])]`).
fn test(name: &str, body: impl Fn(&Case, bool)) {
    for debug in [true, false] {
        with_test_case(CLASS, &format!("{name}-{debug}"), |case| body(case, debug));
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
        assert!(
            text.contains("symfony console debug:config FrameworkBundle"),
            "{text}"
        );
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
        assert!(display.contains("    foo: bar"), "{display}");
    });
}

#[test]
fn testDumpBundleName() {
    test("testDumpBundleName", |case, debug| {
        let mut tester = create_command_tester(case, debug);
        let ret = execute(&mut tester, php_array!["name" => "TestBundle"]);

        assert_eq!(0, ret, "Returns 0 in case of success");
        assert!(display(&mut tester).contains("custom: foo"));
    });
}

#[test]
fn testDumpWithBundleRegisteringServicesInBuild() {
    test(
        "testDumpWithBundleRegisteringServicesInBuild",
        |case, debug| {
            let mut tester = create_command_tester(case, debug);
            let ret = execute(&mut tester, php_array!["name" => "framework"]);

            assert_eq!(0, ret, "Returns 0 in case of success");
            assert!(display(&mut tester).contains("secret: test"));
        },
    );
}

#[test]
fn testDumpBundleOption() {
    test("testDumpBundleOption", |case, debug| {
        let mut tester = create_command_tester(case, debug);
        let ret = execute(
            &mut tester,
            php_array!["name" => "TestBundle", "path" => "custom"],
        );

        assert_eq!(0, ret, "Returns 0 in case of success");
        assert!(display(&mut tester).contains("foo"));
    });
}

/// The status and the display of `debug:config $name $path`.
fn run_at_path(case: &Case, debug: bool, name: &str, path: &str) -> (i64, String) {
    let mut tester = create_command_tester(case, debug);
    let status = execute(&mut tester, php_array!["name" => name, "path" => path]);
    (status, display(&mut tester))
}

#[test]
fn testDumpBundleOptionWithDotInKey() {
    test("testDumpBundleOptionWithDotInKey", |case, debug| {
        let (ret, display) = run_at_path(case, debug, "TestBundle", "options.option.main");

        assert_eq!(0, ret, "Returns 0 in case of success");
        assert!(display.contains("data: foo"), "{display}");
    });
}

#[test]
fn testDumpBundleOptionWithDotInKeyResolvesEachKey() {
    test("testDumpBundleOptionWithDotInKeyResolves", |case, debug| {
        let (ret, display) = run_at_path(case, debug, "TestBundle", "options.option.sub.data");

        assert_eq!(0, ret, "Returns 0 in case of success");
        assert!(display.contains("bar"), "{display}");
    });
}

#[test]
fn testDumpBundleOptionWithUnknownDottedKey() {
    test("testDumpBundleOptionWithUnknownDottedKey", |case, debug| {
        let (ret, display) = run_at_path(case, debug, "TestBundle", "options.option.nope");

        assert_eq!(1, ret);
        assert!(
            display.contains("Unable to find configuration for \"test.options.option.nope\""),
            "{display}"
        );
    });
}

#[test]
fn testDumpAliasedOption() {
    with_test_case(CLASS, "testDumpAliasedOption", |case| {
        let (ret, display) = run_at_path(case, true, "framework", "cache.app");

        assert_eq!(0, ret);
        for expected in [
            "\"framework.cache\" is an alias of the \"cache\" configuration.",
            "Current configuration for \"cache.app\"",
            "cache.adapter.filesystem",
        ] {
            assert!(display.contains(expected), "{expected}: {display}");
        }
    });
}

#[test]
fn testDumpAliasedSection() {
    with_test_case(CLASS, "testDumpAliasedSection", |case| {
        let (ret, display) = run_at_path(case, true, "framework", "cache");

        assert_eq!(0, ret);
        for expected in [
            "Current configuration for extension with alias \"cache\"",
            "app: cache.adapter.filesystem",
        ] {
            assert!(display.contains(expected), "{expected}: {display}");
        }
    });
}

#[test]
fn testDumpBundleOptionPrintsTitleOnlyForTxt() {
    test(
        "testDumpBundleOptionPrintsTitleOnlyForTxt",
        |case, debug| {
            let mut tester = create_command_tester(case, debug);
            let storage_factory = Some(Value::from("session.storage.factory.native"));
            let of = |parsed: Value| {
                let array = parsed.as_array().expect("an array");
                array.get(&Key::from("storage_factory_id")).cloned()
            };

            let ret = execute(
                &mut tester,
                php_array!["name" => "framework", "path" => "session", "--format" => "json"],
            );

            assert_eq!(0, ret, "Returns 0 in case of success");
            let json = php2rs_compatibility_tools::value::json::decode_assoc(
                display(&mut tester).as_bytes(),
                512,
                false,
            )
            .expect("valid JSON");
            assert_eq!(storage_factory, of(json));

            let ret = execute(
                &mut tester,
                php_array!["name" => "framework", "path" => "session", "--format" => "yaml"],
            );

            assert_eq!(0, ret, "Returns 0 in case of success");
            let yaml = symfony_yaml::parse(
                display(&mut tester).as_bytes(),
                symfony_yaml::Flags::default(),
            )
            .expect("valid YAML");
            assert_eq!(storage_factory, of(yaml));

            let ret = execute(
                &mut tester,
                php_array!["name" => "framework", "path" => "session"],
            );

            assert_eq!(0, ret, "Returns 0 in case of success");
            let display = display(&mut tester);
            assert!(
                display.contains("Current configuration for \"framework.session\""),
                "{display}"
            );
        },
    );
}

#[test]
fn testDumpWithoutTitleIsValidJson() {
    test("testDumpWithoutTitleIsValidJson", |case, debug| {
        let mut tester = create_command_tester(case, debug);
        let ret = execute(
            &mut tester,
            php_array!["name" => "TestBundle", "--format" => "json"],
        );

        assert_eq!(0, ret, "Returns 0 in case of success");
        // assertJson()
        let display = display(&mut tester);
        assert!(
            serde_json::from_str::<serde_json::Value>(&display).is_ok(),
            "{display}"
        );
    });
}

#[test]
fn testDumpWithUnsupportedFormat() {
    test("testDumpWithUnsupportedFormat", |case, debug| {
        let mut tester = create_command_tester(case, debug);

        let error = tester
            .execute(
                php_array!["name" => "test", "--format" => "xml"],
                ExecuteOptions::default(),
            )
            .expect_err("an exception");
        assert!(matches!(error, ConsoleError::InvalidArgument(_)));
        assert!(
            error
                .message()
                .contains("Supported formats are \"txt\", \"yaml\", \"json\"")
        );
    });
}

#[test]
fn testParametersValuesAreResolved() {
    test("testParametersValuesAreResolved", |case, debug| {
        let mut tester = create_command_tester(case, debug);
        let ret = execute(&mut tester, php_array!["name" => "framework"]);
        let display = display(&mut tester);

        assert_eq!(0, ret, "Returns 0 in case of success");
        assert!(display.contains("locale: '%env(LOCALE)%'"), "{display}");
        assert!(display.contains("secret: test"), "{display}");
    });
}

#[test]
fn testParametersValuesAreFullyResolved() {
    test("testParametersValuesAreFullyResolved", |case, debug| {
        let mut tester = create_command_tester(case, debug);
        let ret = execute(
            &mut tester,
            php_array!["name" => "framework", "--resolve-env" => true],
        );
        let display = display(&mut tester);

        assert_eq!(0, ret, "Returns 0 in case of success");
        assert!(display.contains("locale: en"), "{display}");
        assert!(display.contains("secret: test"), "{display}");
        assert!(display.contains("cookie_httponly: true"), "{display}");
        assert!(display.contains("ide: null"), "{display}");
    });
}

#[test]
fn testDefaultParameterValueIsResolvedIfConfigIsExisting() {
    test(
        "testDefaultParameterValueIsResolvedIfConfigIsExisting",
        |case, debug| {
            let mut tester = create_command_tester(case, debug);
            let ret = execute(&mut tester, php_array!["name" => "framework"]);

            assert_eq!(0, ret, "Returns 0 in case of success");
            let kernel_cache_dir = case
                .kernel()
                .expect("static::$kernel")
                .get_container()
                .expect("container")
                .get_parameter("kernel.cache_dir")
                .expect("kernel.cache_dir");
            let kernel_cache_dir = kernel_cache_dir
                .to_php_string()
                .expect("a string")
                .to_string_lossy()
                .into_owned();
            let display = display(&mut tester);
            assert!(
                display.contains(&format!("dsn: 'file:{kernel_cache_dir}/profiler'")),
                "{display}"
            );
        },
    );
}

#[test]
fn testDumpExtensionConfigWithoutBundle() {
    test("testDumpExtensionConfigWithoutBundle", |case, debug| {
        let mut tester = create_command_tester(case, debug);
        let ret = execute(&mut tester, php_array!["name" => "test_dump"]);

        assert_eq!(0, ret, "Returns 0 in case of success");
        assert!(display(&mut tester).contains("enabled: true"));
    });
}

#[test]
fn testDumpUndefinedBundleOption() {
    test("testDumpUndefinedBundleOption", |case, debug| {
        let mut tester = create_command_tester(case, debug);
        execute(
            &mut tester,
            php_array!["name" => "TestBundle", "path" => "foo"],
        );

        assert!(display(&mut tester).contains("Unable to find configuration for \"test.foo\""));
    });
}

#[test]
fn testDumpWithPrefixedEnv() {
    test("testDumpWithPrefixedEnv", |case, debug| {
        let mut tester = create_command_tester(case, debug);
        execute(&mut tester, php_array!["name" => "FrameworkBundle"]);

        let display = display(&mut tester);
        assert!(
            display.contains("cookie_httponly: '%env(bool:COOKIE_HTTPONLY)%'"),
            "{display}"
        );
    });
}

#[test]
fn testDumpFallsBackToDefaultConfigAndResolvesParameterValue() {
    test(
        "testDumpFallsBackToDefaultConfigAndResolvesParameterValue",
        |case, debug| {
            let mut tester = create_command_tester(case, debug);
            let ret = execute(&mut tester, php_array!["name" => "DefaultConfigTestBundle"]);

            assert_eq!(0, ret, "Returns 0 in case of success");
            assert!(display(&mut tester).contains("foo: bar"));
        },
    );
}

#[test]
fn testDumpFallsBackToDefaultConfigAndResolvesEnvPlaceholder() {
    test(
        "testDumpFallsBackToDefaultConfigAndResolvesEnvPlaceholder",
        |case, debug| {
            let mut tester = create_command_tester(case, debug);
            let ret = execute(&mut tester, php_array!["name" => "DefaultConfigTestBundle"]);

            assert_eq!(0, ret, "Returns 0 in case of success");
            assert!(display(&mut tester).contains("baz: '%env(BAZ)%'"));
        },
    );
}

#[test]
fn testDumpThrowsExceptionWhenDefaultConfigFallbackIsImpossible() {
    test(
        "testDumpThrowsExceptionWhenDefaultConfigFallbackIsImpossible",
        |case, debug| {
            let mut tester = create_command_tester(case, debug);
            let error = tester
                .execute(
                    php_array!["name" => "ExtensionWithoutConfigTestBundle"],
                    ExecuteOptions::default(),
                )
                .expect_err("an exception");

            assert_eq!("LogicException", error.class());
            assert!(error.message().contains(
                "The extension with alias \"extension_without_config_test\" does not have configuration."
            ));
        },
    );
}

/// `provideCompletionSuggestions()`.
fn completion_suggestions() -> Vec<(&'static str, bool, Vec<&'static str>, Vec<&'static str>)> {
    let name = vec![
        "default_config_test",
        "extension_without_config_test",
        "framework",
        "test",
        "foo",
        "test_dump",
    ];
    // the forwarded keys are unset from the framework configuration, so
    // "debug:config framework" offers them no more; they are under their
    // own extension name
    let name_with_path = vec!["secret", "session.enabled", "default_locale"];
    vec![
        ("name, no debug", false, vec![""], name.clone()),
        ("name, debug", true, vec![""], name),
        (
            "name with existing path, no debug",
            false,
            vec!["framework", ""],
            name_with_path.clone(),
        ),
        (
            "name with existing path, debug",
            true,
            vec!["framework", ""],
            name_with_path,
        ),
        (
            "option --format, no debug",
            false,
            vec!["--format", ""],
            vec!["yaml", "json"],
        ),
        (
            "option --format, debug",
            true,
            vec!["--format", ""],
            vec!["yaml", "json"],
        ),
    ]
}

#[test]
fn testComplete() {
    for (name, debug, input, expected_suggestions) in completion_suggestions() {
        with_test_case(CLASS, &format!("testComplete-{name}"), |case| {
            let (_, mut application) = create_application(case, debug);

            application
                .add_command(
                    symfony_console::application::SharedCommand::new(
                        php2rs_rustfony_framework_bundle::command::config_debug_command::ConfigDebugCommand::command(None)
                            .expect("new ConfigDebugCommand"),
                    ),
                )
                .expect("addCommand");
            let tester = CommandCompletionTester::new(
                application.get("debug:config").expect("debug:config"),
            );
            let suggestions = tester.complete(&input).expect("complete");

            for expected_suggestion in expected_suggestions {
                assert!(
                    suggestions.iter().any(|s| s == expected_suggestion),
                    "{name}: {expected_suggestion} in {suggestions:?}"
                );
            }
        });
    }
}

#[test]
fn testDumpPathDeepIntoScalar() {
    with_test_case(CLASS, "testDumpPathDeepIntoScalar", |case| {
        let mut tester = create_command_tester(case, true);

        tester
            .execute(
                php_array!["name" => "framework", "path" => "secret.foo"],
                ExecuteOptions::default(),
            )
            .expect("execute");

        assert_eq!(1, tester.get_status_code().expect("status code"));
        assert!(
            display(&mut tester)
                .contains("Unable to find configuration for \"framework.secret.foo\"")
        );
    });
}

#[test]
fn testEnvVarsResolvedFromRunningContainerProcessor() {
    with_test_case(
        CLASS,
        "testEnvVarsResolvedFromRunningContainerProcessor",
        |case| {
            // This test reproduces the scenario where an env var is only resolvable via a
            // loader (e.g. SodiumVault) that is already initialized in the running container
            // but cannot be re-instantiated inside the freshly built container (e.g. because
            // its secrets dir or decryption key depends on another vault secret – a circular
            // dependency). StatefulEnvVarLoader simulates such a vault: after its state is
            // cleared, new instances return nothing, but the already-running processor
            // retains the value in its $loadedVars cache.
            StatefulEnvVarLoader::set_env_var("TEST_VAULT_SECRET", "from_loader");

            let (kernel, mut application) = create_application(case, true);

            // Accessing the primer service forces the running container's EnvVarProcessor
            // to call StatefulEnvVarLoader::loadEnvVars() and cache the result.
            kernel
                .get_container()
                .expect("container")
                .get(
                    "test.vault_env_var_primer",
                    symfony_dependency_injection::container_interface::InvalidBehavior::Exception,
                )
                .expect("test.vault_env_var_primer");

            // Clear the loader's static state: from this point on, new StatefulEnvVarLoader
            // instances (as would be created by the freshly compiled container) return [].
            StatefulEnvVarLoader::reset();

            let mut tester =
                CommandTester::new(application.find("debug:config").expect("debug:config"));
            let ret = execute(
                &mut tester,
                php_array!["name" => "foo", "--resolve-env" => true],
            );

            assert_eq!(0, ret);
            let display = display(&mut tester);
            assert!(
                display.contains("vault_test_secret: from_loader"),
                "{display}"
            );
        },
    );
}

/// `touch($file, $mtime)`.
fn touch(file: &str, modified: std::time::SystemTime) {
    std::fs::File::options()
        .write(true)
        .open(file)
        .and_then(|file| file.set_modified(modified))
        .expect("touch");
}

/// `touch($configFile, $mtime)` of the test's `finally`.
struct RestoreModified<'a>(&'a str, std::time::SystemTime);

impl Drop for RestoreModified<'_> {
    fn drop(&mut self) {
        touch(self.0, self.1);
    }
}

#[test]
fn testDumpWhenTheCachedContainerIsStale() {
    with_test_case(CLASS, "testDumpWhenTheCachedContainerIsStale", |case| {
        // a resource dated in the future keeps the cached container stale, so the command's copy of the kernel builds the container again when it boots
        let project = project_dir().expect("the project");
        let config_file = format!("{project}/ConfigDump/config.yml");
        let modified = std::fs::metadata(&config_file)
            .and_then(|m| m.modified())
            .expect("filemtime");
        touch(
            &config_file,
            std::time::SystemTime::now() + std::time::Duration::from_secs(10),
        );
        let _restore = RestoreModified(&config_file, modified);

        // the kernel does not check a container again once it found it fresh in this process, so this test needs its own environment
        let kernel = case
            .boot_kernel(&php_array![
                "debug" => true,
                "test_case" => "ConfigDump",
                "root_config" => "config.yml",
                "environment" => "stale_container",
            ])
            .expect("bootKernel");
        let mut application = Application::new(kernel).expect("new Application");
        let mut input = Input::array(PhpArray::new(), None).expect("ArrayInput");
        application
            .do_run(&mut input, &mut NullOutput::new())
            .expect("doRun");
        let command = application.find("debug:config").expect("debug:config");
        let mut tester = CommandTester::new(command);
        let ret = execute(
            &mut tester,
            php_array!["name" => "framework", "path" => "secret"],
        );

        assert_eq!(0, ret, "Returns 0 in case of success");
        assert!(display(&mut tester).contains("test"));
    });
}

/// `StatefulEnvVarLoader::setEnvVar()` until the test's `finally`.
struct VaultSecret;

impl VaultSecret {
    fn new(value: impl Into<PhpString>) -> Self {
        StatefulEnvVarLoader::set_env_var("TEST_VAULT_SECRET", value);
        Self
    }
}

impl Drop for VaultSecret {
    fn drop(&mut self) {
        StatefulEnvVarLoader::reset();
    }
}

#[test]
fn testResolveEnvDoesNotEscapePercentSigns() {
    test("testResolveEnvDoesNotEscapePercentSigns", |case, debug| {
        let _secret = VaultSecret::new("p%40ss");
        let mut tester = create_command_tester(case, debug);
        let ret = execute(
            &mut tester,
            php_array!["name" => "foo", "--resolve-env" => true],
        );

        assert_eq!(0, ret);
        let display = display(&mut tester);
        assert!(display.contains("vault_test_secret: p%40ss"), "{display}");
    });
}

#[test]
fn testDumpWithMarkupAndInvalidUtf8() {
    with_test_case(CLASS, "testDumpWithMarkupAndInvalidUtf8", |case| {
        let secret = VaultSecret::new("<info>val</info></error>");
        let mut tester = create_command_tester(case, true);
        for (input, expected) in [
            (
                php_array!["name" => "foo", "--resolve-env" => true, "--format" => "yaml"],
                "vault_test_secret: '<info>val</info></error>'",
            ),
            (
                php_array!["name" => "foo", "path" => "vault_test_secret", "--resolve-env" => true],
                "\n'<info>val</info></error>'\n",
            ),
            (
                php_array!["name" => "foo", "--resolve-env" => true, "--format" => "json"],
                "\"vault_test_secret\": \"<info>val</info></error>\"",
            ),
        ] {
            let ret = tester
                .execute(
                    input,
                    ExecuteOptions {
                        decorated: Some(true),
                        ..ExecuteOptions::default()
                    },
                )
                .expect("execute");

            assert_eq!(0, ret);
            let display = display(&mut tester).replace("\r\n", "\n");
            assert!(display.contains(expected), "{expected}: {display}");
        }
        drop(secret);

        let _secret = VaultSecret::new(b"bad\xFF".to_vec());
        let mut tester = create_command_tester(case, true);
        let ret = execute(
            &mut tester,
            php_array!["name" => "foo", "--resolve-env" => true, "--format" => "json"],
        );

        assert_eq!(0, ret);
        let display = display(&mut tester);
        assert!(
            display.contains("\"vault_test_secret\": \"bad\u{FFFD}\""),
            "{display}"
        );
    });
}

/// The recorder's runs, in its order.
fn recorded_runs() -> Vec<PhpArray> {
    vec![
        php_array!["name" => "TestBundle", "--format" => "json"],
        php_array!["name" => "test", "--format" => "xml"],
        php_array!["name" => "framework", "--format" => "json"],
        php_array!["name" => "framework", "--format" => "json", "--resolve-env" => true],
        php_array!["name" => "FrameworkBundle", "--format" => "json"],
        php_array!["name" => "foo", "--format" => "json"],
        php_array!["name" => "foo", "--format" => "json", "--resolve-env" => true],
        php_array!["name" => "test_dump", "--format" => "json"],
        php_array!["name" => "DefaultConfigTestBundle", "--format" => "json"],
        php_array!["name" => "ExtensionWithoutConfigTestBundle", "--format" => "json"],
        php_array!["name" => "Framework", "--format" => "json"],
        php_array!["name" => "FooBundle", "--format" => "json"],
        php_array!["name" => "tset_dump", "--format" => "json"],
    ]
}

/// The recorder's names for the kernel's directories: its var
/// directory `ROOT/var` and its project directory `ROOT/project`; and
/// the recorder's container class (`container_class`), whose last digits
/// are the hash of the root config's path.
fn from_root(kernel: &TestKernel, container_class: &str, text: &str) -> String {
    let log_dir = kernel.get_log_dir().expect("a log directory");
    let var_dir = log_dir
        .strip_suffix("/ConfigDump/logs")
        .expect("the var directory");
    let class = kernel
        .get_container()
        .and_then(|container| container.get_parameter("kernel.container_class"))
        .expect("kernel.container_class");
    let class = class
        .to_php_string()
        .expect("a class name")
        .to_string_lossy()
        .into_owned();
    text.replace(var_dir, "ROOT/var")
        .replace(&kernel.get_project_dir(), "ROOT/project")
        .replace(&class, container_class)
}

/// Each run gives PHP's status code and display, or PHP's exception,
/// with and without debug.
#[test]
fn the_runs_are_php_s() {
    for (key, debug) in [("config.yml", false), ("config.yml debug", true)] {
        let recorded = &data("ConfigDump").expect("recorded")["kernels"][key];
        let container_class = recorded["container_class"]
            .as_str()
            .expect("container_class");
        let runs = recorded["commands"]["config"]
            .as_array()
            .expect("runs")
            .clone();
        with_test_case(CLASS, &format!("recorded-{debug}"), |case| {
            assert_eq!(runs.len(), recorded_runs().len());
            for (input, expected) in recorded_runs().into_iter().zip(runs) {
                let (kernel, mut application) = create_application(case, debug);
                let mut tester =
                    CommandTester::new(application.find("debug:config").expect("debug:config"));
                let actual = match tester.execute(
                    input,
                    ExecuteOptions {
                        decorated: Some(false),
                        ..ExecuteOptions::default()
                    },
                ) {
                    Ok(status) => serde_json::json!({
                        "status": status,
                        "display": from_root(&kernel, container_class, &display(&mut tester)),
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
        let expected = recorded["completions"]["debug:config"].clone();
        with_test_case(CLASS, &format!("recorded-completions-{debug}"), |case| {
            let (_, mut application) = create_application(case, debug);
            let tester =
                CommandCompletionTester::new(application.get("debug:config").expect("command"));
            let actual: Vec<Vec<String>> = [vec![""], vec!["framework", ""], vec!["--format", ""]]
                .iter()
                .map(|input| tester.complete(input).expect("complete"))
                .collect();
            assert_eq!(expected, serde_json::json!(actual), "{key}");
        });
    }
}
