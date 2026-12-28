//! Port of Symfony\Component\ErrorHandler\Tests\DebugClassLoaderTest.php.
//!
//! The fixtures are upstream's own files under `Tests/Fixtures/`: when a
//! test includes one, [`php_declarations`] declares what it declares in
//! the engine's class table, and `eval()`'d code the same way. The test
//! skips, with a note, when `upstream/` is not fetched.
//!
//! PHPUnit runs upstream's suite with Composer's autoloader (PSR-4
//! `Symfony\Component\ErrorHandler\` to the component's directory) and
//! the PHPUnit bridge, which calls `DebugClassLoader::enable()` when it
//! starts: the [`suite`] fixture does the same, then `setUp()`. Each test
//! runs on its own thread, so each starts as a separate process does.
//!
//! Not applicable: `testFileCaseMismatch` (case-insensitive file systems
//! only; upstream skips it on Linux).
//!
//! Upstream: symfony/error-handler Tests/DebugClassLoaderTest.php

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::Thrown;
use php2rs_rustfony_error_handler::debug_class_loader::{DebugClassLoader, Vendor};
use php2rs_rustfony_error_handler::engine::{
    self, Autoloader, ClassFinder, ClassKind, ClassLoader as ComposerClassLoader, E_ALL,
    E_USER_DEPRECATED, E_USER_NOTICE, ErrorCallable,
};
use rstest::{fixture, rstest};

use crate::php_declarations;

const NS: &str = "Symfony\\Component\\ErrorHandler\\Tests";

/// `__DIR__`: upstream's `Tests/` directory.
fn tests_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../upstream/symfony/error-handler/Tests")
}

fn path(path: &std::path::Path) -> String {
    String::from_utf8_lossy(&php2rs_compatibility_tools::value::path::from_path(path)).into_owned()
}

/// The suite's bootstrap and `setUp()`: `None` when `upstream/` is not
/// fetched.
#[fixture]
fn suite() -> Option<()> {
    let component = tests_dir().join("..");
    if !component.join("DebugClassLoader.php").exists() {
        eprintln!("skipped: upstream/symfony/error-handler is not fetched");
        return None;
    }
    php_declarations::install();
    let mut composer = ComposerClassLoader::default();
    composer.add_psr4("Symfony\\Component\\ErrorHandler\\", component);
    engine::spl_autoload_register(Autoloader::Composer(Arc::new(composer)));
    DebugClassLoader::enable(None);

    // setUp()
    engine::set_error_reporting(E_ALL);
    symfony_console::env::putenv("SYMFONY_PATCH_TYPE_DECLARATIONS", Some("deprecations=1"));
    let loader = Autoloader::Debug(Arc::new(DebugClassLoader::new(Autoloader::Finder(
        Arc::new(ClassLoader),
    ))));
    engine::spl_autoload_register_prepend(loader);
    Some(())
}

/// `class_exists($class, true)`.
fn class_exists(class: &str) -> Result<bool, Thrown> {
    engine::exists(class, ClassKind::Class)
}

/// Runs `f` with a handler that collects each error's message, at
/// `error_reporting(E_USER_DEPRECATED)`.
fn deprecations(f: impl FnOnce() -> Result<(), Thrown>) -> Vec<String> {
    let collected = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&collected);
    engine::set_error_handler(
        Some(ErrorCallable::closure(Arc::new(move |_, message, _, _| {
            sink.lock()
                .unwrap()
                .push(String::from_utf8_lossy(message).into_owned());
            Ok(true)
        }))),
        E_ALL,
    );
    let level = engine::set_error_reporting(E_USER_DEPRECATED);
    f().unwrap();
    engine::set_error_reporting(level);
    engine::restore_error_handler();

    collected.lock().unwrap().clone()
}

/// Runs `f` after triggering an empty error of `level` with a handler
/// that answers `false`, at `error_reporting(0)`: `error_get_last()`'s
/// type and message.
fn last_error_after(level: i64, f: impl FnOnce() -> Result<bool, Thrown>) -> (i64, String) {
    engine::set_error_handler(
        Some(ErrorCallable::closure(Arc::new(|_, _, _, _| Ok(false)))),
        E_ALL,
    );
    let e = engine::set_error_reporting(0);
    engine::trigger_error("", level).unwrap();

    f().unwrap();

    engine::set_error_reporting(e);
    engine::restore_error_handler();

    let last = engine::error_get_last().unwrap();
    (
        last.r#type,
        String::from_utf8_lossy(&last.message).into_owned(),
    )
}

fn message_of(thrown: &Thrown) -> String {
    String::from_utf8_lossy(&thrown.message).into_owned()
}

#[rstest]
fn testIdempotence(suite: Option<()>) {
    if suite.is_none() {
        return;
    }
    DebugClassLoader::enable(None);
    DebugClassLoader::enable(None);

    let functions = engine::spl_autoload_functions();
    for function in functions {
        if let Autoloader::Debug(debug) = function {
            assert!(!matches!(debug.get_class_loader(), Autoloader::Debug(_)));
            return;
        }
    }

    panic!("DebugClassLoader did not register");
}

#[rstest]
fn testEnableClearsVendorPrefixCacheOnRemapChange(suite: Option<()>) {
    if suite.is_none() {
        return;
    }
    DebugClassLoader::enable(Some(vec![("App".to_owned(), "Symfony".to_owned())]));
    DebugClassLoader::set_vendor_prefix_cache(vec![(
        "App\\Foo".to_owned(),
        Vendor::Prefix("Symfony".to_owned()),
    )]);

    DebugClassLoader::enable(Some(vec![("App".to_owned(), "Acme".to_owned())]));

    assert_eq!(
        Vec::<(String, Vendor)>::new(),
        DebugClassLoader::vendor_prefix_cache(),
        "enable() must clear the vendor prefix cache"
    );
    assert_eq!(
        Some(vec![("App".to_owned(), "Acme".to_owned())]),
        DebugClassLoader::namespace_remappings(),
        "enable() must replace the namespace remappings"
    );
}

#[rstest]
fn testThrowingClass(suite: Option<()>) {
    if suite.is_none() {
        return;
    }
    let class = format!("{NS}\\Fixtures\\Throwing");
    let thrown = class_exists(&class).expect_err("Exception expected");
    assert_eq!("Exception", thrown.class);
    assert_eq!("boo", message_of(&thrown));

    // the second call also should throw
    let thrown = class_exists(&class).expect_err("Exception expected");
    assert_eq!("Exception", thrown.class);
    assert_eq!("boo", message_of(&thrown));
}

#[rstest]
fn testNameCaseMismatch(suite: Option<()>) {
    if suite.is_none() {
        return;
    }
    let thrown = class_exists(&format!("{NS}\\TestingCaseMismatch")).unwrap_err();
    assert_eq!("RuntimeException", thrown.class);
    assert!(message_of(&thrown).contains("Case mismatch between loaded and declared class names"));
}

#[rstest]
fn testPsr4CaseMismatch(suite: Option<()>) {
    if suite.is_none() {
        return;
    }
    let thrown = class_exists(&format!("{NS}\\Fixtures\\Psr4CaseMismatch")).unwrap_err();
    assert_eq!("RuntimeException", thrown.class);
    assert!(message_of(&thrown).contains("Case mismatch between loaded and declared class names"));
}

#[rstest]
fn testNotPsr0(suite: Option<()>) {
    if suite.is_none() {
        return;
    }
    assert!(class_exists(&format!("{NS}\\Fixtures\\NotPSR0")).unwrap());
}

#[rstest]
fn testNotPsr0Bis(suite: Option<()>) {
    if suite.is_none() {
        return;
    }
    assert!(class_exists(&format!("{NS}\\Fixtures\\NotPSR0bis")).unwrap());
}

#[rstest]
fn testClassAlias(suite: Option<()>) {
    if suite.is_none() {
        return;
    }
    assert!(class_exists(&format!("{NS}\\Fixtures\\ClassAlias")).unwrap());
}

#[rstest]
#[case::deprecated_interface_class("DeprecatedInterfaceClass", "DeprecatedInterface", "implements")]
#[case::deprecated_parent_class("DeprecatedParentClass", "DeprecatedClass", "extends")]
fn testDeprecatedSuper(
    suite: Option<()>,
    #[case] class: &str,
    #[case] super_class: &str,
    #[case] r#type: &str,
) {
    if suite.is_none() {
        return;
    }
    let last = last_error_after(E_USER_DEPRECATED, || {
        class_exists(&format!("Test\\{NS}\\{class}"))
    });

    assert_eq!(
        (
            E_USER_DEPRECATED,
            format!(
                "The \"Test\\Symfony\\Component\\ErrorHandler\\Tests\\{class}\" class {type} \"Symfony\\Component\\ErrorHandler\\Tests\\Fixtures\\{super_class}\" that is deprecated but this is a test deprecation notice."
            ),
        ),
        last
    );
}

#[rstest]
fn testInterfaceExtendsDeprecatedInterface(suite: Option<()>) {
    if suite.is_none() {
        return;
    }
    let last = last_error_after(E_USER_NOTICE, || {
        class_exists(&format!("Test\\{NS}\\NonDeprecatedInterfaceClass"))
    });

    assert_eq!((E_USER_NOTICE, String::new()), last);
}

#[rstest]
fn testDeprecatedSuperInSameNamespace(suite: Option<()>) {
    if suite.is_none() {
        return;
    }
    let last = last_error_after(E_USER_NOTICE, || {
        class_exists("Symfony\\Bridge\\ErrorHandler\\Tests\\Fixtures\\ExtendsDeprecatedParent")
    });

    assert_eq!((E_USER_NOTICE, String::new()), last);
}

#[rstest]
fn testExtendedFinalClass(suite: Option<()>) {
    if suite.is_none() {
        return;
    }
    let deprecations = deprecations(|| {
        php_declarations::include_file(&path(&tests_dir().join("Fixtures/FinalClasses.php")))?;

        let mut i = 1;
        loop {
            let final_class = format!("{NS}\\Fixtures\\FinalClass{i}");
            i += 1;
            if !engine::class_exists(&final_class, ClassKind::Class) {
                break;
            }
            engine::spl_autoload_call(&final_class)?;
            let short = final_class.rsplit('\\').next().unwrap_or_default();
            class_exists(&format!("Test\\{NS}\\Extends{short}"))?;
        }
        Ok(())
    });

    assert_eq!(
        vec![
            "The \"Symfony\\Component\\ErrorHandler\\Tests\\Fixtures\\FinalClass1\" class is considered final since version 3.3. It may change without further notice as of its next major version. You should not extend it from \"Test\\Symfony\\Component\\ErrorHandler\\Tests\\ExtendsFinalClass1\".",
            "The \"Symfony\\Component\\ErrorHandler\\Tests\\Fixtures\\FinalClass2\" class is considered final. It may change without further notice as of its next major version. You should not extend it from \"Test\\Symfony\\Component\\ErrorHandler\\Tests\\ExtendsFinalClass2\".",
            "The \"Symfony\\Component\\ErrorHandler\\Tests\\Fixtures\\FinalClass3\" class is considered final comment with @@@ and ***. It may change without further notice as of its next major version. You should not extend it from \"Test\\Symfony\\Component\\ErrorHandler\\Tests\\ExtendsFinalClass3\".",
            "The \"Symfony\\Component\\ErrorHandler\\Tests\\Fixtures\\FinalClass4\" class is considered final. It may change without further notice as of its next major version. You should not extend it from \"Test\\Symfony\\Component\\ErrorHandler\\Tests\\ExtendsFinalClass4\".",
            "The \"Symfony\\Component\\ErrorHandler\\Tests\\Fixtures\\FinalClass5\" class is considered final multiline comment. It may change without further notice as of its next major version. You should not extend it from \"Test\\Symfony\\Component\\ErrorHandler\\Tests\\ExtendsFinalClass5\".",
            "The \"Symfony\\Component\\ErrorHandler\\Tests\\Fixtures\\FinalClass6\" class is considered final. It may change without further notice as of its next major version. You should not extend it from \"Test\\Symfony\\Component\\ErrorHandler\\Tests\\ExtendsFinalClass6\".",
            "The \"Symfony\\Component\\ErrorHandler\\Tests\\Fixtures\\FinalClass7\" class is considered final another multiline comment... It may change without further notice as of its next major version. You should not extend it from \"Test\\Symfony\\Component\\ErrorHandler\\Tests\\ExtendsFinalClass7\".",
            "The \"Symfony\\Component\\ErrorHandler\\Tests\\Fixtures\\FinalClass8\" class is considered final. It may change without further notice as of its next major version. You should not extend it from \"Test\\Symfony\\Component\\ErrorHandler\\Tests\\ExtendsFinalClass8\".",
        ],
        deprecations
    );
}

#[rstest]
fn testExtendedFinalMethod(suite: Option<()>) {
    if suite.is_none() {
        return;
    }
    let deprecations =
        deprecations(|| class_exists(&format!("{NS}\\Fixtures\\ExtendedFinalMethod")).map(drop));

    assert_eq!(
        vec![
            "The \"Symfony\\Component\\ErrorHandler\\Tests\\Fixtures\\FinalMethod::finalMethod()\" method is considered final. It may change without further notice as of its next major version. You should not extend it from \"Symfony\\Component\\ErrorHandler\\Tests\\Fixtures\\ExtendedFinalMethod\".",
            "The \"Symfony\\Component\\ErrorHandler\\Tests\\Fixtures\\FinalMethod::finalMethod2()\" method is considered final. It may change without further notice as of its next major version. You should not extend it from \"Symfony\\Component\\ErrorHandler\\Tests\\Fixtures\\ExtendedFinalMethod\".",
        ],
        deprecations
    );
}

#[rstest]
fn testExtendedDeprecatedMethodDoesntTriggerAnyNotice(suite: Option<()>) {
    if suite.is_none() {
        return;
    }
    let last = last_error_after(E_USER_NOTICE, || {
        class_exists(&format!("Test\\{NS}\\ExtendsAnnotatedClass"))
    });

    assert_eq!((E_USER_NOTICE, String::new()), last);
}

#[rstest]
fn testInternalsUse(suite: Option<()>) {
    if suite.is_none() {
        return;
    }
    let deprecations =
        deprecations(|| class_exists(&format!("Test\\{NS}\\ExtendsInternals")).map(drop));

    assert_eq!(
        vec![
            "The \"Symfony\\Component\\ErrorHandler\\Tests\\Fixtures\\InternalInterface\" interface is considered internal. It may change without further notice. You should not use it from \"Test\\Symfony\\Component\\ErrorHandler\\Tests\\ExtendsInternalsParent\".",
            "The \"Symfony\\Component\\ErrorHandler\\Tests\\Fixtures\\InternalClass\" class is considered internal. It may change without further notice. You should not use it from \"Test\\Symfony\\Component\\ErrorHandler\\Tests\\ExtendsInternalsParent\".",
            "The \"Symfony\\Component\\ErrorHandler\\Tests\\Fixtures\\InternalTrait\" trait is considered internal. It may change without further notice. You should not use it from \"Test\\Symfony\\Component\\ErrorHandler\\Tests\\ExtendsInternals\".",
            "The \"Symfony\\Component\\ErrorHandler\\Tests\\Fixtures\\InternalClass::internalMethod()\" method is considered internal. It may change without further notice. You should not extend it from \"Test\\Symfony\\Component\\ErrorHandler\\Tests\\ExtendsInternals\".",
        ],
        deprecations
    );
}

#[rstest]
fn testExtendedMethodDefinesNewParameters(suite: Option<()>) {
    if suite.is_none() {
        return;
    }
    let deprecations = deprecations(|| {
        class_exists(&format!("{NS}\\Fixtures\\SubClassWithAnnotatedParameters")).map(drop)
    });

    assert_eq!(
        vec![
            "The \"Symfony\\Component\\ErrorHandler\\Tests\\Fixtures\\SubClassWithAnnotatedParameters::quzMethod()\" method will require a new \"Quz $quz\" argument in the next major version of its parent class \"Symfony\\Component\\ErrorHandler\\Tests\\Fixtures\\ClassWithAnnotatedParameters\", not defining it is deprecated.",
            "The \"Symfony\\Component\\ErrorHandler\\Tests\\Fixtures\\SubClassWithAnnotatedParameters::whereAmI()\" method will require a new \"bool $matrix\" argument in the next major version of its interface \"Symfony\\Component\\ErrorHandler\\Tests\\Fixtures\\InterfaceWithAnnotatedParameters\", not defining it is deprecated.",
            "The \"Symfony\\Component\\ErrorHandler\\Tests\\Fixtures\\SubClassWithAnnotatedParameters::iAmHere()\" method will require a new \"$noType\" argument in the next major version of its interface \"Symfony\\Component\\ErrorHandler\\Tests\\Fixtures\\InterfaceWithAnnotatedParameters\", not defining it is deprecated.",
            "The \"Symfony\\Component\\ErrorHandler\\Tests\\Fixtures\\SubClassWithAnnotatedParameters::iAmHere()\" method will require a new \"callable $callback\" argument in the next major version of its interface \"Symfony\\Component\\ErrorHandler\\Tests\\Fixtures\\InterfaceWithAnnotatedParameters\", not defining it is deprecated.",
            "The \"Symfony\\Component\\ErrorHandler\\Tests\\Fixtures\\SubClassWithAnnotatedParameters::iAmHere()\" method will require a new \"string $param\" argument in the next major version of its interface \"Symfony\\Component\\ErrorHandler\\Tests\\Fixtures\\InterfaceWithAnnotatedParameters\", not defining it is deprecated.",
            "The \"Symfony\\Component\\ErrorHandler\\Tests\\Fixtures\\SubClassWithAnnotatedParameters::iAmHere()\" method will require a new \"callable $anotherOne\" argument in the next major version of its interface \"Symfony\\Component\\ErrorHandler\\Tests\\Fixtures\\InterfaceWithAnnotatedParameters\", not defining it is deprecated.",
            "The \"Symfony\\Component\\ErrorHandler\\Tests\\Fixtures\\SubClassWithAnnotatedParameters::isSymfony()\" method will require a new \"true $yes\" argument in the next major version of its parent class \"Symfony\\Component\\ErrorHandler\\Tests\\Fixtures\\ClassWithAnnotatedParameters\", not defining it is deprecated.",
        ],
        deprecations
    );
}

#[rstest]
fn testUseTraitWithInternalMethod(suite: Option<()>) {
    if suite.is_none() {
        return;
    }
    let deprecations =
        deprecations(|| class_exists(&format!("Test\\{NS}\\UseTraitWithInternalMethod")).map(drop));

    assert_eq!(Vec::<String>::new(), deprecations);
}

/// `'Class "%s" should implement method "%s::%s"'` lines of the
/// `@method` tests, for `class`: `(static, interface, method)`.
fn should_implement(class: &str, methods: &[(bool, &str, &str)]) -> Vec<String> {
    methods
        .iter()
        .map(|(is_static, interface, method)| {
            format!(
                "Class \"Test\\Symfony\\Component\\ErrorHandler\\Tests\\{class}\" should implement method \"{}Symfony\\Component\\ErrorHandler\\Tests\\Fixtures\\{interface}::{method}",
                if *is_static { "static " } else { "" }
            )
        })
        .collect()
}

#[rstest]
fn testVirtualUse(suite: Option<()>) {
    if suite.is_none() {
        return;
    }
    let deprecations =
        deprecations(|| class_exists(&format!("Test\\{NS}\\ExtendsVirtual")).map(drop));

    let mut expected = vec![
        "Method \"Symfony\\Component\\ErrorHandler\\Tests\\Fixtures\\VirtualInterface::staticMethod()\" might add \"Foo&Bar\" as a native return type declaration in the future. Do the same in implementation \"Test\\Symfony\\Component\\ErrorHandler\\Tests\\ExtendsVirtualAbstract\" now to avoid errors or add an explicit @return annotation to suppress this message.".to_owned(),
        "Method \"Symfony\\Component\\ErrorHandler\\Tests\\Fixtures\\VirtualInterface::interfaceMethod()\" might add \"string\" as a native return type declaration in the future. Do the same in implementation \"Test\\Symfony\\Component\\ErrorHandler\\Tests\\ExtendsVirtualAbstract\" now to avoid errors or add an explicit @return annotation to suppress this message.".to_owned(),
    ];
    expected.extend(should_implement(
        "ExtendsVirtualParent",
        &[
            (false, "VirtualInterface", "staticReturningMethod(): static\"."),
            (false, "VirtualInterface", "sameLineInterfaceMethodNoBraces()\"."),
            (false, "VirtualInterface", "newLineInterfaceMethod()\": Some description!"),
            (false, "VirtualInterface", "newLineInterfaceMethodNoBraces(): \\stdClass\": Description."),
            (false, "VirtualInterface", "invalidInterfaceMethod(): unknownType\"."),
            (false, "VirtualInterface", "invalidInterfaceMethodNoBraces(): unknownType|string\"."),
            (false, "VirtualInterface", "complexInterfaceMethod($arg, ...$args)\"."),
            (false, "VirtualInterface", "complexInterfaceMethodTyped($arg, int ...$args): array<string, int>|string[]|int\": Description ..."),
            (true, "VirtualInterface", "staticMethodNoBraces(): mixed\"."),
            (true, "VirtualInterface", "staticMethodTyped(int $arg): \\stdClass\": Description."),
            (true, "VirtualInterface", "staticMethodTypedNoBraces(): \\stdClass[]\"."),
        ],
    ));
    expected.push("Method \"Symfony\\Component\\ErrorHandler\\Tests\\Fixtures\\VirtualInterface::staticMethodNoBraces()\" might add \"mixed\" as a native return type declaration in the future. Do the same in implementation \"Test\\Symfony\\Component\\ErrorHandler\\Tests\\ExtendsVirtualParent\" now to avoid errors or add an explicit @return annotation to suppress this message.".to_owned());
    expected.extend(should_implement(
        "ExtendsVirtual",
        &[(
            false,
            "VirtualSubInterface",
            "subInterfaceMethod(): string\".",
        )],
    ));

    assert_eq!(expected, deprecations);
}

/// The `@method` notices of `VirtualInterface` for a class that
/// implements none of them, from `interfaceMethod()` on.
const VIRTUAL_INTERFACE_METHODS: &[(bool, &str, &str)] = &[
    (false, "VirtualInterface", "interfaceMethod(): string\"."),
    (
        false,
        "VirtualInterface",
        "staticReturningMethod(): static\".",
    ),
    (
        false,
        "VirtualInterface",
        "sameLineInterfaceMethod($arg)\".",
    ),
    (
        false,
        "VirtualInterface",
        "sameLineInterfaceMethodNoBraces()\".",
    ),
    (
        false,
        "VirtualInterface",
        "newLineInterfaceMethod()\": Some description!",
    ),
    (
        false,
        "VirtualInterface",
        "newLineInterfaceMethodNoBraces(): \\stdClass\": Description.",
    ),
    (
        false,
        "VirtualInterface",
        "invalidInterfaceMethod(): unknownType\".",
    ),
    (
        false,
        "VirtualInterface",
        "invalidInterfaceMethodNoBraces(): unknownType|string\".",
    ),
    (
        false,
        "VirtualInterface",
        "complexInterfaceMethod($arg, ...$args)\".",
    ),
    (
        false,
        "VirtualInterface",
        "complexInterfaceMethodTyped($arg, int ...$args): array<string, int>|string[]|int\": Description ...",
    ),
    (true, "VirtualInterface", "staticMethod(): Foo&Bar\"."),
    (true, "VirtualInterface", "staticMethodNoBraces(): mixed\"."),
    (
        true,
        "VirtualInterface",
        "staticMethodTyped(int $arg): \\stdClass\": Description.",
    ),
    (
        true,
        "VirtualInterface",
        "staticMethodTypedNoBraces(): \\stdClass[]\".",
    ),
];

#[rstest]
fn testVirtualUseWithInheritedInterface(suite: Option<()>) {
    if suite.is_none() {
        return;
    }
    // A concrete class implementing a child interface should also receive notices for @method
    // annotations declared on parent interfaces, even without abstract classes in between.
    let deprecations = deprecations(|| {
        class_exists(&format!("Test\\{NS}\\ExtendsVirtualSubInterfaceDirect")).map(drop)
    });

    let mut methods = vec![(
        false,
        "VirtualSubInterface",
        "subInterfaceMethod(): string\".",
    )];
    methods.extend_from_slice(VIRTUAL_INTERFACE_METHODS);
    assert_eq!(
        should_implement("ExtendsVirtualSubInterfaceDirect", &methods),
        deprecations
    );
}

#[rstest]
fn testVirtualUseWithMagicCall(suite: Option<()>) {
    if suite.is_none() {
        return;
    }
    // Like testVirtualUse(), but the class has __call/__callStatic: the notices are triggered.
    let deprecations =
        deprecations(|| class_exists(&format!("Test\\{NS}\\ExtendsVirtualMagicCall")).map(drop));

    assert_eq!(
        should_implement("ExtendsVirtualMagicCall", VIRTUAL_INTERFACE_METHODS),
        deprecations
    );
}

#[rstest]
fn testVirtualUseWithAbstractClass(suite: Option<()>) {
    if suite.is_none() {
        return;
    }
    // An abstract class can announce @method annotations the same way an interface does.
    let deprecations = deprecations(|| {
        class_exists(&format!("Test\\{NS}\\ExtendsVirtualAbstractClass")).map(drop)
    });

    assert_eq!(
        should_implement(
            "ExtendsVirtualAbstractClass",
            &[
                (false, "VirtualAbstract", "abstractClassMethod(): string\"."),
                (
                    true,
                    "VirtualAbstract",
                    "abstractStaticMethod(): \\stdClass\": Description."
                ),
            ]
        ),
        deprecations
    );
}

#[rstest]
fn testVirtualUseWithAbstractClassImplementingTheMethod(suite: Option<()>) {
    if suite.is_none() {
        return;
    }
    // When the concrete subclass already declares the announced @method, no deprecation is raised.
    let deprecations = deprecations(|| {
        class_exists(&format!("Test\\{NS}\\ExtendsVirtualAbstractClassImpl")).map(drop)
    });

    assert_eq!(Vec::<String>::new(), deprecations);
}

#[rstest]
fn testVirtualUseWithMagicCallInterface(suite: Option<()>) {
    if suite.is_none() {
        return;
    }
    // An interface with "@method" annotations that requires __call: no notices.
    let deprecations = deprecations(|| {
        class_exists(&format!("Test\\{NS}\\ExtendsVirtualMagicCallInterface")).map(drop)
    });

    assert_eq!(Vec::<String>::new(), deprecations);
}

#[rstest]
fn testEvaluatedCode(suite: Option<()>) {
    if suite.is_none() {
        return;
    }
    assert!(class_exists(&format!("{NS}\\Fixtures\\DefinitionInEvaluatedCode")).unwrap());
}

const SAME_VENDOR_CLASS: &str =
    "Symfony\\Component\\ErrorHandler\\Tests\\Fixtures\\ExtendsDeprecatedClassInTheSameVendor";
const DEPRECATED_CLASS: &str =
    "Symfony\\Component\\DependencyInjection\\Tests\\Fixtures\\DeprecatedClass";

fn mapping(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    pairs
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect()
}

#[rstest]
#[case::default(false, None)]
#[case::empty(false, Some(vec![]))]
#[case::no_match(false, Some(mapping(&[("No\\Matching", "foo")])))]
#[case::only_class_matched(true, Some(mapping(&[(SAME_VENDOR_CLASS, "foo")])))]
#[case::fixtures_namespace(false, Some(mapping(&[("Symfony\\Component\\ErrorHandler\\Tests\\Fixtures", "foo")])))]
#[case::component_namespace(false, Some(mapping(&[("Symfony\\Component\\ErrorHandler", "foo")])))]
#[case::vendor(false, Some(mapping(&[("Symfony", "foo")])))]
#[case::different_vendors(true, Some(mapping(&[(SAME_VENDOR_CLASS, "foo"), (DEPRECATED_CLASS, "bar")])))]
fn testExposeDeprecations(
    suite: Option<()>,
    #[case] expect_deprecation: bool,
    #[case] deprecations_namespaces_mapping: Option<Vec<(String, String)>>,
) {
    if suite.is_none() {
        return;
    }
    DebugClassLoader::enable(deprecations_namespaces_mapping);

    let deprecations = deprecations(|| engine::lookup(SAME_VENDOR_CLASS));

    let expected: Vec<String> = if expect_deprecation {
        vec!["The \"Symfony\\Component\\ErrorHandler\\Tests\\Fixtures\\ExtendsDeprecatedClassInTheSameVendor\" class extends \"Symfony\\Component\\ErrorHandler\\Tests\\Fixtures\\DeprecatedClass\" that is deprecated but this is a test deprecation notice.".to_owned()]
    } else {
        Vec::new()
    };
    assert_eq!(expected, deprecations);
}

#[rstest]
#[case::default(true, None)]
#[case::empty(true, Some(vec![]))]
#[case::no_match(true, Some(mapping(&[("No\\Matching", "foo")])))]
#[case::only_class_matched(true, Some(mapping(&[("Test", "No\\Matching")])))]
#[case::same_vendor_fqcn(false, Some(mapping(&[("Test\\Symfony\\Component\\ErrorHandler\\Tests\\DeprecatedParentClass", "x"), ("Symfony\\Component\\ErrorHandler\\Tests\\Fixtures\\DeprecatedClass", "x")])))]
#[case::same_vendor_prefix(false, Some(mapping(&[("Test\\Symfony\\Component\\ErrorHandler\\Tests", "x"), ("Symfony\\Component\\ErrorHandler\\Tests\\Fixtures", "x")])))]
#[case::class_mapped_to_use_vendor(false, Some(mapping(&[("Test", "Symfony")])))]
#[case::different_vendors(true, Some(mapping(&[("Test", "one"), ("Symfony", "two")])))]
fn testMuteDeprecations(
    suite: Option<()>,
    #[case] expect_deprecation: bool,
    #[case] deprecations_namespaces_mapping: Option<Vec<(String, String)>>,
) {
    if suite.is_none() {
        return;
    }
    DebugClassLoader::enable(deprecations_namespaces_mapping);

    let deprecations =
        deprecations(|| class_exists(&format!("Test\\{NS}\\DeprecatedParentClass")).map(drop));

    let expected: Vec<String> = if expect_deprecation {
        vec!["The \"Test\\Symfony\\Component\\ErrorHandler\\Tests\\DeprecatedParentClass\" class extends \"Symfony\\Component\\ErrorHandler\\Tests\\Fixtures\\DeprecatedClass\" that is deprecated but this is a test deprecation notice.".to_owned()]
    } else {
        Vec::new()
    };
    assert_eq!(expected, deprecations);
}

#[rstest]
fn testRootNamespaceDontTriggerDeprecations(suite: Option<()>) {
    if suite.is_none() {
        return;
    }
    let deprecations = deprecations(|| {
        php_declarations::include_file(&path(&tests_dir().join("Fixtures/RootNamespace.php")))?;

        engine::spl_autoload_call("RootNamespace")
    });

    assert_eq!(Vec::<String>::new(), deprecations);
}

/// `Method "%s::%s()" might add "%s" as a native return type
/// declaration...` for `(declaring class, method, type, implementation)`.
fn might_add(child: &str, notices: &[(&str, &str, &str, bool)]) -> Vec<String> {
    notices
        .iter()
        .map(|(class, method, r#type, implementation)| {
            format!(
                "Method \"{class}::{method}()\" might add \"{type}\" as a native return type declaration in the future. Do the same in {} \"{child}\" now to avoid errors or add an explicit @return annotation to suppress this message.",
                if *implementation { "implementation" } else { "child class" },
                type = r#type
            )
        })
        .collect()
}

#[rstest]
fn testReturnType(suite: Option<()>) {
    if suite.is_none() {
        return;
    }
    let deprecations = deprecations(|| class_exists(&format!("Test\\{NS}\\ReturnType")).map(drop));

    let fixtures = "Symfony\\Component\\ErrorHandler\\Tests\\Fixtures";
    let parent = format!("{fixtures}\\ReturnTypeParent");
    let parent = parent.as_str();
    let grand_parent = format!("{fixtures}\\ReturnTypeGrandParent");
    let parent_interface = format!("{fixtures}\\ReturnTypeParentInterface");
    let interface = format!("{fixtures}\\ReturnTypeInterface");
    let returnable_parent = format!("int|\\{parent}");
    assert_eq!(
        might_add(
            "Test\\Symfony\\Component\\ErrorHandler\\Tests\\ReturnType",
            &[
                (&grand_parent, "returnTypeGrandParent", "string", false),
                (
                    &parent_interface,
                    "returnTypeParentInterface",
                    "string",
                    true
                ),
                (&interface, "returnTypeInterface", "string", true),
                (parent, "oneNonNullableReturnableType", "void", false),
                (
                    parent,
                    "oneNonNullableReturnableTypeWithNull",
                    "void",
                    false
                ),
                (parent, "oneNullableReturnableType", "array", false),
                (parent, "oneNullableReturnableTypeWithNull", "?bool", false),
                (parent, "oneOtherType", "\\ArrayIterator", false),
                (parent, "oneOtherTypeWithNull", "?\\ArrayIterator", false),
                (
                    parent,
                    "twoNullableReturnableTypes",
                    &returnable_parent,
                    false
                ),
                (parent, "threeReturnTypes", "bool|string|null", false),
                (parent, "manyIterables", "array", false),
                (
                    parent,
                    "nullableReturnableTypeNormalization",
                    "object",
                    false
                ),
                (
                    parent,
                    "nonNullableReturnableTypeNormalization",
                    "void",
                    false
                ),
                (parent, "bracketsNormalization", "array", false),
                (parent, "booleanNormalization", "false", false),
                (parent, "callableNormalization1", "callable", false),
                (parent, "callableNormalization2", "callable", false),
                (parent, "otherTypeNormalization", "\\ArrayIterator", false),
                (parent, "arrayWithLessThanSignNormalization", "array", false),
                (parent, "this", "static", false),
                (parent, "mixed", "mixed", false),
                (parent, "nullableMixed", "mixed", false),
                (parent, "static", "static", false),
                (parent, "false", "false", false),
                (parent, "true", "true", false),
                (parent, "never", "never", false),
                (parent, "null", "null", false),
                (parent, "classConstant", "string", false),
                (&interface, "interfaceClassConstant", "string", true),
            ]
        ),
        deprecations
    );
}

#[rstest]
fn testReturnTypeFromTemplate(suite: Option<()>) {
    if suite.is_none() {
        return;
    }
    let deprecations =
        deprecations(|| class_exists(&format!("Test\\{NS}\\TemplatedReturnType")).map(drop));

    let interface =
        "Symfony\\Component\\ErrorHandler\\Tests\\Fixtures\\TemplatedReturnTypeInterface";
    assert_eq!(
        might_add(
            "Test\\Symfony\\Component\\ErrorHandler\\Tests\\TemplatedReturnType",
            &[
                (interface, "arrayOfTemplates", "array", true),
                (interface, "notTemplated", "string", true),
            ]
        ),
        deprecations
    );
}

#[rstest]
fn testReturnTypeFromTemplateOverridingAnInheritedOne(suite: Option<()>) {
    if suite.is_none() {
        return;
    }
    let deprecations = deprecations(|| {
        class_exists(&format!("Test\\{NS}\\ExtendsTemplatedReturnTypeParent"))?;
        class_exists(&format!("{NS}\\ExtendsTemplatedReturnTypeParent")).map(drop)
    });

    assert_eq!(
        might_add(
            "Symfony\\Component\\ErrorHandler\\Tests\\ExtendsTemplatedReturnTypeParent",
            &[(
                "Test\\Symfony\\Component\\ErrorHandler\\Tests\\TemplatedReturnTypeParent",
                "current",
                "mixed",
                false
            )]
        ),
        deprecations
    );
}

#[rstest]
fn testReturnTypePhp83(suite: Option<()>) {
    if suite.is_none() {
        return;
    }
    let deprecations =
        deprecations(|| class_exists(&format!("Test\\{NS}\\ReturnTypePhp83")).map(drop));

    assert_eq!(
        might_add(
            "Test\\Symfony\\Component\\ErrorHandler\\Tests\\ReturnTypePhp83",
            &[(
                "Symfony\\Component\\ErrorHandler\\Tests\\Fixtures\\ReturnTypeParentPhp83",
                "classConstantWithType",
                "string",
                false
            )]
        ),
        deprecations
    );
}

#[rstest]
fn testClassConstantReturnTypeDoesNotTriggerAutoloading(suite: Option<()>) {
    if suite.is_none() {
        return;
    }
    assert!(class_exists(&format!("{NS}\\Fixtures\\ReturnTypeClassConstant")).unwrap());
    assert!(!engine::class_exists(
        &format!("{NS}\\Fixtures\\ReturnTypeClassConstantHolder"),
        ClassKind::Class
    ));
}

#[rstest]
fn testOverrideFinalProperty(suite: Option<()>) {
    if suite.is_none() {
        return;
    }
    let deprecations = deprecations(|| {
        class_exists(&format!("{NS}\\Fixtures\\OverrideFinalProperty"))?;
        class_exists(&format!(
            "{NS}\\Fixtures\\FinalProperty\\OverrideFinalPropertySameNamespace"
        ))?;
        class_exists(&format!("Test\\{NS}\\OverrideOutsideFinalProperty")).map(drop)
    });

    assert_eq!(
        vec![
            "The \"Symfony\\Component\\ErrorHandler\\Tests\\Fixtures\\FinalProperty\\FinalProperty::$pub\" property is considered final. You should not override it in \"Symfony\\Component\\ErrorHandler\\Tests\\Fixtures\\OverrideFinalProperty\".",
            "The \"Symfony\\Component\\ErrorHandler\\Tests\\Fixtures\\FinalProperty\\FinalProperty::$prot\" property is considered final. You should not override it in \"Symfony\\Component\\ErrorHandler\\Tests\\Fixtures\\OverrideFinalProperty\".",
            "The \"Symfony\\Component\\ErrorHandler\\Tests\\Fixtures\\FinalProperty\\FinalProperty::$implicitlyFinal\" property is considered final. You should not override it in \"Symfony\\Component\\ErrorHandler\\Tests\\Fixtures\\OverrideFinalProperty\".",
            "The \"Test\\Symfony\\Component\\ErrorHandler\\Tests\\FinalProperty\\OutsideFinalProperty::$final\" property is considered final. You should not override it in \"Test\\Symfony\\Component\\ErrorHandler\\Tests\\OverrideOutsideFinalProperty\".",
        ],
        deprecations
    );
}

#[rstest]
fn testOverrideFinalConstant(suite: Option<()>) {
    if suite.is_none() {
        return;
    }
    let deprecations = deprecations(|| {
        class_exists(&format!(
            "{NS}\\Fixtures\\FinalConstant\\OverrideFinalConstant"
        ))
        .map(drop)
    });

    assert_eq!(
        vec![
            "The \"Symfony\\Component\\ErrorHandler\\Tests\\Fixtures\\FinalConstant\\FinalConstants::OVERRIDDEN_FINAL_PARENT_CLASS\" constant is considered final. You should not override it in \"Symfony\\Component\\ErrorHandler\\Tests\\Fixtures\\FinalConstant\\OverrideFinalConstant\".",
            "The \"Symfony\\Component\\ErrorHandler\\Tests\\Fixtures\\FinalConstant\\FinalConstants2::OVERRIDDEN_FINAL_PARENT_PARENT_CLASS\" constant is considered final. You should not override it in \"Symfony\\Component\\ErrorHandler\\Tests\\Fixtures\\FinalConstant\\OverrideFinalConstant\".",
        ],
        deprecations
    );
}

#[rstest]
fn testOverrideFinalConstant81(suite: Option<()>) {
    if suite.is_none() {
        return;
    }
    let deprecations = deprecations(|| {
        class_exists(&format!(
            "{NS}\\Fixtures\\FinalConstant\\OverrideFinalConstant81"
        ))
        .map(drop)
    });

    assert_eq!(
        vec![
            "The \"Symfony\\Component\\ErrorHandler\\Tests\\Fixtures\\FinalConstant\\FinalConstantsInterface::OVERRIDDEN_FINAL_INTERFACE\" constant is considered final. You should not override it in \"Symfony\\Component\\ErrorHandler\\Tests\\Fixtures\\FinalConstant\\OverrideFinalConstant81\".",
            "The \"Symfony\\Component\\ErrorHandler\\Tests\\Fixtures\\FinalConstant\\FinalConstantsInterface2::OVERRIDDEN_FINAL_INTERFACE_2\" constant is considered final. You should not override it in \"Symfony\\Component\\ErrorHandler\\Tests\\Fixtures\\FinalConstant\\OverrideFinalConstant81\".",
        ],
        deprecations
    );
}

/// Upstream's `ClassLoader`: finds a few fixture files, and declares the
/// test's classes with `eval()`.
struct ClassLoader;

/// The notice for `Fixtures\\$attribute`, which does not exist, on
/// `Fixtures\\$target`.
fn missing_attribute(attribute: &str, target: &str) -> String {
    format!(
        "Attribute \"{NS}\\Fixtures\\{attribute}\" used on \"{NS}\\Fixtures\\{target}\" does not exist. Did you forget a \"use\" statement?"
    )
}

/// The notices of `class_exists(Fixtures\\$class, true)`.
fn fixture_deprecations(class: &str) -> Vec<String> {
    deprecations(|| class_exists(&format!("{NS}\\Fixtures\\{class}")).map(drop))
}

#[rstest]
fn testAttributeWithMissingUse(suite: Option<()>) {
    if suite.is_none() {
        return;
    }
    let autoloaded = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&autoloaded);
    let spy = Autoloader::Closure(Arc::new(move |class: &str| {
        sink.lock().unwrap().push(class.to_owned());
        Ok(())
    }));
    engine::spl_autoload_register_prepend(spy.clone());
    let deprecations = fixture_deprecations("AttributeWithMissingUse");
    engine::spl_autoload_unregister(&spy);

    assert_eq!(
        vec![
            missing_attribute("MissingClassAttribute", "AttributeWithMissingUse"),
            missing_attribute("MissingConstantAttribute", "AttributeWithMissingUse::FOO"),
            missing_attribute("MissingPropertyAttribute", "AttributeWithMissingUse::$prop"),
            missing_attribute(
                "MissingParameterAttribute",
                "AttributeWithMissingUse::method($param)"
            ),
        ],
        deprecations
    );
    let autoloaded = autoloaded.lock().unwrap();
    assert!(autoloaded.contains(&format!("{NS}\\Fixtures\\MissingClassAttribute")));
    assert!(!autoloaded.contains(&"Some\\Vendor\\MissingAttribute".to_owned()));
}

#[rstest]
fn testAttributeWithMissingAliasUse(suite: Option<()>) {
    if suite.is_none() {
        return;
    }
    assert_eq!(
        vec![missing_attribute(
            "Assert\\NotBlank",
            "AttributeWithMissingAliasUse::$prop"
        )],
        fixture_deprecations("AttributeWithMissingAliasUse")
    );
}

#[rstest]
fn testAttributeWhoseFileDeclaresAnotherClassThrows(suite: Option<()>) {
    if suite.is_none() {
        return;
    }
    let thrown = class_exists(&format!("{NS}\\Fixtures\\AttributeWithMisnamedClass")).unwrap_err();

    assert_eq!("RuntimeException", thrown.class);
    assert!(message_of(&thrown).contains(&format!(
        "The autoloader expected class \"{NS}\\Fixtures\\MisnamedAttribute\" to be defined in file"
    )));
}

#[rstest]
fn testAttributeWhoseClassCannotBeDeclaredIsReported(suite: Option<()>) {
    if suite.is_none() {
        return;
    }
    assert_eq!(
        vec![format!(
            "Attribute \"{NS}\\Fixtures\\UnloadableAttribute\" used on \"{NS}\\Fixtures\\AttributeWithUnloadableClass\" cannot be loaded: Class \"Some\\Vendor\\MissingParent\" not found"
        )],
        fixture_deprecations("AttributeWithUnloadableClass")
    );
}

#[rstest]
fn testAttributeWithMissingUseInTraitIsReportedOnTheTraitOnly(suite: Option<()>) {
    if suite.is_none() {
        return;
    }
    let on_trait = |attribute: &str, member: &str| {
        missing_attribute(
            attribute,
            &format!("AttributeWithMissingUseTrait::{member}"),
        )
    };
    let on_class = |attribute: &str, member: &str| {
        missing_attribute(
            attribute,
            &format!("UsesAttributeWithMissingUseTrait::{member}"),
        )
    };

    assert_eq!(
        vec![
            on_trait("MissingInheritedConstantAttribute", "INHERITED_CONSTANT"),
            on_trait("MissingTraitPropertyAttribute", "$traitProperty"),
            on_trait("MissingInheritedPropertyAttribute", "$inheritedProperty"),
            on_trait("MissingTraitMethodAttribute", "traitMethod()"),
            on_class("MissingOwnPropertyAttribute", "$traitProperty"),
            on_class("MissingOwnMethodAttribute", "traitMethod()"),
        ],
        fixture_deprecations("UsesAttributeWithMissingUseTrait")
    );
}

#[rstest]
fn testAttributeWithMissingUseOnPromotedPropertyIsReportedOnce(suite: Option<()>) {
    if suite.is_none() {
        return;
    }
    assert_eq!(
        vec![missing_attribute(
            "MissingPromotedPropertyAttribute",
            "AttributeWithMissingUseOnPromotedProperty::__construct($promoted)"
        )],
        fixture_deprecations("AttributeWithMissingUseOnPromotedProperty")
    );
}

impl ClassFinder for ClassLoader {
    fn load_class(&self, _class: &str) -> Result<(), Thrown> {
        Ok(())
    }

    #[expect(
        clippy::too_many_lines,
        reason = "upstream's findFile(): one branch per class"
    )]
    fn find_file(&self, class: &str) -> Result<Option<String>, Thrown> {
        let fixture_dir = tests_dir().join("Fixtures");
        let fixture = |name: &str| Ok(Some(path(&fixture_dir.join(name))));
        let at = file!();
        let eval = |code: &str| php_declarations::eval(code, at).map(|()| None);
        let test = |name: &str| format!("Test\\{NS}\\{name}");
        let fixtures = format!("{NS}\\Fixtures");

        if class == format!("{NS}\\TestingCaseMismatch") {
            eval("namespace Symfony\\Component\\ErrorHandler\\Tests; class TestingCaseMisMatch {}")
        } else if class == format!("{fixtures}\\Psr4CaseMismatch") {
            fixture("psr4/Psr4CaseMismatch.php")
        } else if class == format!("{fixtures}\\NotPSR0") {
            fixture("reallyNotPsr0.php")
        } else if class == format!("{fixtures}\\NotPSR0bis") {
            fixture("notPsr0Bis.php")
        } else if class == "Symfony\\Bridge\\Debug\\Tests\\Fixtures\\ExtendsDeprecatedParent" {
            eval(
                "namespace Symfony\\Bridge\\Debug\\Tests\\Fixtures; class ExtendsDeprecatedParent extends \\Symfony\\Component\\ErrorHandler\\Tests\\Fixtures\\DeprecatedClass {}",
            )
        } else if class == test("DeprecatedParentClass") {
            eval(
                "namespace Test\\Symfony\\Component\\ErrorHandler\\Tests; class DeprecatedParentClass extends \\Symfony\\Component\\ErrorHandler\\Tests\\Fixtures\\DeprecatedClass {}",
            )
        } else if class == test("DeprecatedInterfaceClass") {
            eval(
                "namespace Test\\Symfony\\Component\\ErrorHandler\\Tests; class DeprecatedInterfaceClass implements \\Symfony\\Component\\ErrorHandler\\Tests\\Fixtures\\DeprecatedInterface {}",
            )
        } else if class == test("NonDeprecatedInterfaceClass") {
            eval(
                "namespace Test\\Symfony\\Component\\ErrorHandler\\Tests; class NonDeprecatedInterfaceClass implements \\Symfony\\Component\\ErrorHandler\\Tests\\Fixtures\\NonDeprecatedInterface {}",
            )
        } else if class.starts_with(&test("ExtendsFinalClass")) {
            let short = class.rsplit('\\').next().unwrap_or_default();
            eval(&format!(
                "namespace Test\\Symfony\\Component\\ErrorHandler\\Tests; class {short} extends \\Symfony\\Component\\ErrorHandler\\Tests\\Fixtures\\{} {{}}",
                &short[7..]
            ))
        } else if class == test("ExtendsAnnotatedClass") {
            eval("namespace Test\\Symfony\\Component\\ErrorHandler\\Tests; class ExtendsAnnotatedClass extends \\Symfony\\Component\\ErrorHandler\\Tests\\Fixtures\\AnnotatedClass {
                public function deprecatedMethod() { }
            }")
        } else if class == test("ExtendsInternals") {
            eval("namespace Test\\Symfony\\Component\\ErrorHandler\\Tests; class ExtendsInternals extends ExtendsInternalsParent {
                use \\Symfony\\Component\\ErrorHandler\\Tests\\Fixtures\\InternalTrait;

                public function internalMethod() { }
            }")
        } else if class == test("ExtendsInternalsParent") {
            eval(
                "namespace Test\\Symfony\\Component\\ErrorHandler\\Tests; class ExtendsInternalsParent extends \\Symfony\\Component\\ErrorHandler\\Tests\\Fixtures\\InternalClass implements \\Symfony\\Component\\ErrorHandler\\Tests\\Fixtures\\InternalInterface { }",
            )
        } else if class == test("UseTraitWithInternalMethod") {
            eval(
                "namespace Test\\Symfony\\Component\\ErrorHandler\\Tests; class UseTraitWithInternalMethod { use \\Symfony\\Component\\ErrorHandler\\Tests\\Fixtures\\TraitWithInternalMethod; }",
            )
        } else if class == test("ExtendsVirtual") {
            eval("namespace Test\\Symfony\\Component\\ErrorHandler\\Tests; class ExtendsVirtual extends ExtendsVirtualParent implements \\Symfony\\Component\\ErrorHandler\\Tests\\Fixtures\\VirtualSubInterface {
                public function ownClassMethod() { }
                public function classMethod() { }
                public function sameLineInterfaceMethodNoBraces() { }
            }")
        } else if class == test("ExtendsVirtualParent") {
            eval("namespace Test\\Symfony\\Component\\ErrorHandler\\Tests; class ExtendsVirtualParent extends ExtendsVirtualAbstract {
                public function ownParentMethod() { }
                public function traitMethod() { }
                public function sameLineInterfaceMethod() { }
                public function staticMethodNoBraces() { } // should be static
            }")
        } else if class == test("ExtendsVirtualAbstract") {
            eval("namespace Test\\Symfony\\Component\\ErrorHandler\\Tests; abstract class ExtendsVirtualAbstract extends ExtendsVirtualAbstractBase {
                public static function staticMethod() { }
                public function ownAbstractMethod() { }
                public function interfaceMethod() { }
            }")
        } else if class == test("ExtendsVirtualAbstractBase") {
            eval("namespace Test\\Symfony\\Component\\ErrorHandler\\Tests; abstract class ExtendsVirtualAbstractBase extends \\Symfony\\Component\\ErrorHandler\\Tests\\Fixtures\\VirtualClass implements \\Symfony\\Component\\ErrorHandler\\Tests\\Fixtures\\VirtualInterface {
                public function ownAbstractBaseMethod() { }
            }")
        } else if class == test("ExtendsVirtualSubInterfaceDirect") {
            eval("namespace Test\\Symfony\\Component\\ErrorHandler\\Tests; class ExtendsVirtualSubInterfaceDirect implements \\Symfony\\Component\\ErrorHandler\\Tests\\Fixtures\\VirtualSubInterface {
            }")
        } else if class == test("ExtendsVirtualMagicCall") {
            eval("namespace Test\\Symfony\\Component\\ErrorHandler\\Tests; class ExtendsVirtualMagicCall extends \\Symfony\\Component\\ErrorHandler\\Tests\\Fixtures\\VirtualClassMagicCall implements \\Symfony\\Component\\ErrorHandler\\Tests\\Fixtures\\VirtualInterface {
            }")
        } else if class == test("ExtendsVirtualMagicCallInterface") {
            eval("namespace Test\\Symfony\\Component\\ErrorHandler\\Tests; class ExtendsVirtualMagicCallInterface implements \\Symfony\\Component\\ErrorHandler\\Tests\\Fixtures\\VirtualInterfaceWithCall {
                public function __call(string $name, array $arguments): mixed { return null; }
            }")
        } else if class == test("ExtendsVirtualAbstractClass") {
            eval("namespace Test\\Symfony\\Component\\ErrorHandler\\Tests; class ExtendsVirtualAbstractClass extends \\Symfony\\Component\\ErrorHandler\\Tests\\Fixtures\\VirtualAbstract {
            }")
        } else if class == test("ExtendsVirtualAbstractClassImpl") {
            eval("namespace Test\\Symfony\\Component\\ErrorHandler\\Tests; class ExtendsVirtualAbstractClassImpl extends \\Symfony\\Component\\ErrorHandler\\Tests\\Fixtures\\VirtualAbstract {
                public function abstractClassMethod(): string { return \"\"; }
                public static function abstractStaticMethod(): \\stdClass { return new \\stdClass(); }
            }")
        } else if class == test("ReturnType") {
            fixture("ReturnType.php")
        } else if class == test("ReturnTypePhp83") {
            fixture("ReturnTypePhp83.php")
        } else if class == test("TemplatedReturnType") {
            eval("namespace Test\\Symfony\\Component\\ErrorHandler\\Tests; class TemplatedReturnType implements \\Symfony\\Component\\ErrorHandler\\Tests\\Fixtures\\TemplatedReturnTypeInterface {
                public function classTemplate() { }
                public function nullableClassTemplate() { }
                public function methodTemplate($value) { }
                public function phpStanClassTemplate() { }
                public function psalmClassTemplate() { }
                public function psalmMethodTemplate($value) { }
                public function arrayOfTemplates() { }
                public function notTemplated() { }
                public function virtualMethod() { }
            }")
        } else if class == test("TemplatedReturnTypeParent") {
            fixture("TemplatedReturnTypeParent.php")
        } else if class == test("ExtendsTemplatedReturnTypeParent") {
            eval("namespace Test\\Symfony\\Component\\ErrorHandler\\Tests; class ExtendsTemplatedReturnTypeParent extends TemplatedReturnTypeParent implements \\Symfony\\Component\\ErrorHandler\\Tests\\Fixtures\\ReturnTypeParentInterface {
                #[\\ReturnTypeWillChange]
                public function current() { }
                public function returnTypeGrandParent() { }
                public function returnTypeParentInterface() { }
            }")
        } else if class == format!("{NS}\\ExtendsTemplatedReturnTypeParent") {
            eval("namespace Symfony\\Component\\ErrorHandler\\Tests; class ExtendsTemplatedReturnTypeParent extends \\Test\\Symfony\\Component\\ErrorHandler\\Tests\\TemplatedReturnTypeParent {
                #[\\ReturnTypeWillChange]
                public function current() { }
            }")
        } else if class == format!("Test\\{fixtures}\\OutsideInterface") {
            fixture("OutsideInterface.php")
        } else if class == test("OverrideOutsideFinalProperty") {
            fixture("OverrideOutsideFinalProperty.php")
        } else if class
            == "Test\\Symfony\\Component\\ErrorHandler\\Tests\\FinalProperty\\OutsideFinalProperty"
        {
            fixture("FinalProperty/OutsideFinalProperty.php")
        } else {
            Ok(None)
        }
    }
}
