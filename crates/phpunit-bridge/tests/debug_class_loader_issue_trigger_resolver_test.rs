//! The fixture classes are declared in the engine's class table with the
//! files that upstream has for them.
//!
//! Not applicable: the two tests that run the `phpunit` program with the
//! resolver in its configuration.
//!
//! Upstream: symfony/phpunit-bridge Tests/DebugClassLoaderIssueTriggerResolverTest.php

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_phpunit_bridge::debug_class_loader_issue_trigger_resolver::{
    DebugClassLoaderIssueTriggerResolver, Frame, Resolution,
};
use rstest::rstest;
use symfony_error_handler::debug_class_loader::DebugClassLoader;
use symfony_error_handler::engine::{
    self, Autoloader, ClassEntry, ClassKind, E_ALL, E_USER_DEPRECATED, ErrorCallable, Origin,
};

const NS: &str = "Symfony\\Bridge\\PhpUnit\\Tests\\Fixtures\\IssueTriggerResolver";
const LOADER: &str = "Symfony\\Component\\ErrorHandler\\DebugClassLoader";
const TEST: &str = "Symfony\\Bridge\\PhpUnit\\Tests\\DebugClassLoaderIssueTriggerResolverTest";
const E_USER_WARNING: i64 = 512;

/// The class of the fixture file `$name.php`.
fn class(name: &str) -> String {
    format!("{NS}\\{name}")
}

/// Its file.
fn file(name: &str) -> String {
    format!("/Fixtures/IssueTriggerResolver/{name}.php")
}

/// `__FILE__`.
fn this_file() -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/debug_class_loader_issue_trigger_resolver_test.rs");
    let path = php2rs_compatibility_tools::value::path::from_path(&path.canonicalize().unwrap());
    String::from_utf8(path).unwrap()
}

/// Declares the fixture classes on this thread.
fn declare() {
    for (name, kind) in [
        ("Caller", ClassKind::Class),
        ("TriggeringClass", ClassKind::Class),
        ("TriggeringInterface", ClassKind::Interface),
        ("TriggeringTrait", ClassKind::Trait),
    ] {
        engine::declare_class(ClassEntry {
            kind,
            file: Some(file(name)),
            ..ClassEntry::class(&class(name))
        });
    }
    engine::declare_class(ClassEntry {
        kind: ClassKind::Interface,
        origin: Origin::Internal,
        ..ClassEntry::class("Countable")
    });
}

/// The message with the fixture classes in place of `{C}` (the caller),
/// `{T}`, `{I}` and `{U}` (the triggering class, interface and trait).
fn message(text: &str) -> String {
    text.replace("{C}", &class("Caller"))
        .replace("{T}", &class("TriggeringClass"))
        .replace("{I}", &class("TriggeringInterface"))
        .replace("{U}", &class("TriggeringTrait"))
}

fn trigger(message: &str, level: i64) -> Frame {
    Frame {
        class: None,
        function: "trigger_error".to_owned(),
        args: vec![Value::from(message), Value::Int(level)],
    }
}

/// A frame of a method of `DebugClassLoader`.
fn loader(function: &str, args: &[&str]) -> Frame {
    Frame {
        class: Some(LOADER.to_owned()),
        function: function.to_owned(),
        args: args.iter().copied().map(Value::from).collect(),
    }
}

/// `$this->trace($message, $caller, $file)`.
fn trace(message: &str, args: &[&str]) -> Vec<Frame> {
    vec![
        trigger(message, E_USER_DEPRECATED),
        loader("checkClass", args),
    ]
}

fn resolve(trace: &[Frame], message: &str) -> Option<Resolution> {
    DebugClassLoaderIssueTriggerResolver::resolve(trace, message)
}

fn assert_resolves(text: &str, callee: &str) {
    declare();
    let message = message(text);

    assert_eq!(
        Some(Resolution {
            callee: file(callee),
            caller: file("Caller"),
        }),
        resolve(&trace(&message, &[&class("Caller")]), &message)
    );
}

#[rstest]
#[case::final_class(
    "The \"{T}\" class is considered final. It may change without further notice as of its next major version. You should not extend it from \"{C}\".",
    "TriggeringClass"
)]
#[case::deprecated_class(
    "The \"{C}\" class extends \"{T}\" that is deprecated.",
    "TriggeringClass"
)]
#[case::deprecated_interface(
    "The \"{C}\" class implements \"{I}\" that is deprecated.",
    "TriggeringInterface"
)]
#[case::deprecated_trait(
    "The \"{C}\" class uses \"{U}\" that is deprecated.",
    "TriggeringTrait"
)]
#[case::internal_class(
    "The \"{T}\" class is considered internal. It may change without further notice. You should not use it from \"{C}\".",
    "TriggeringClass"
)]
#[case::internal_interface(
    "The \"{I}\" interface is considered internal. It may change without further notice. You should not use it from \"{C}\".",
    "TriggeringInterface"
)]
#[case::internal_trait(
    "The \"{U}\" trait is considered internal. It may change without further notice. You should not use it from \"{C}\".",
    "TriggeringTrait"
)]
#[case::virtual_method(
    "Class \"{C}\" should implement method \"{I}::method()\".",
    "TriggeringInterface"
)]
#[case::static_virtual_method(
    "Class \"{C}\" should implement method \"static {I}::method(): string\".",
    "TriggeringInterface"
)]
#[case::final_method(
    "The \"{T}::method()\" method is considered final. It may change without further notice as of its next major version. You should not extend it from \"{C}\".",
    "TriggeringClass"
)]
#[case::internal_method(
    "The \"{T}::method()\" method is considered internal. It may change without further notice. You should not extend it from \"{C}\".",
    "TriggeringClass"
)]
#[case::virtual_method_like_final_description(
    "The \"{T}::method()\" method is considered final because it should implement method \"{C}::other()\". It may change without further notice as of its next major version. You should not extend it from \"{C}\".",
    "TriggeringClass"
)]
#[case::final_property(
    "The \"{T}::$property\" property is considered final. You should not override it in \"{C}\".",
    "TriggeringClass"
)]
#[case::final_constant(
    "The \"{T}::CONSTANT\" constant is considered final. You should not override it in \"{C}\".",
    "TriggeringClass"
)]
fn testResolvesDebugClassLoaderDeprecations(#[case] message: &str, #[case] triggering_class: &str) {
    assert_resolves(message, triggering_class);
}

#[rstest]
#[case::new_parameter_from_parent_class(
    "The \"{C}::method()\" method will require a new \"string $value\" argument in the next major version of its parent class \"{T}\", not defining it is deprecated."
)]
#[case::new_parameter_from_interface(
    "The \"{C}::method()\" method will require a new \"string $value\" argument in the next major version of its interface \"{I}\", not defining it is deprecated."
)]
#[case::unrecognized_debug_class_loader_message("A future DebugClassLoader deprecation")]
fn testUsesLoadedClassAsCalleeForDeprecationsAboutThatClass(#[case] message: &str) {
    assert_resolves(message, "Caller");
}

#[rstest]
#[case::native_return_type_from_parent_class(
    "Method \"{T}::method()\" might add \"string\" as a native return type declaration in the future. Do the same in child class \"{C}\" now to avoid errors or add an explicit @return annotation to suppress this message.",
    "TriggeringClass"
)]
#[case::native_return_type_from_interface(
    "Method \"{I}::method()\" might add \"string\" as a native return type declaration in the future. Do the same in implementation \"{C}\" now to avoid errors or add an explicit @return annotation to suppress this message.",
    "TriggeringInterface"
)]
#[case::legacy_native_return_type(
    "Method \"{T}::method()\" will return \"string\" as of its next major version. Doing the same in child class \"{C}\" will be required when upgrading.",
    "TriggeringClass"
)]
fn testUsesDeclaringClassAsCalleeForReturnTypeDeprecations(
    #[case] message: &str,
    #[case] declaring_class: &str,
) {
    assert_resolves(message, declaring_class);
}

const FINAL: &str = "The \"{T}\" class is considered final. It may change without further notice as of its next major version. You should not extend it from \"{C}\".";

#[test]
fn testResolvesDeprecationTriggeredWhileLoadingAnAnonymousClass() {
    declare();
    let caller = format!("class@anonymous\0{}:210$0", this_file());
    engine::declare_class(ClassEntry {
        file: Some(this_file()),
        ..ClassEntry::class(&caller)
    });
    let message = message(FINAL).replace(&class("Caller"), "class@anonymous");

    assert_eq!(
        Some(Resolution {
            callee: file("TriggeringClass"),
            caller: this_file(),
        }),
        resolve(&trace(&message, &[&caller]), &message)
    );
}

#[test]
fn testUsesFilePassedToDebugClassLoaderAsCaller() {
    declare();
    let message = message(FINAL);

    let trace = trace(&message, &[&class("Caller"), &this_file()]);
    let resolution = resolve(&trace, &message).unwrap();

    assert_eq!(this_file(), resolution.caller);
}

#[test]
fn testUsesLoadedClassAsCalleeForPhpInternalCallee() {
    assert_resolves(
        "Method \"Countable::count()\" might add \"int\" as a native return type declaration in the future. Do the same in implementation \"{C}\" now to avoid errors or add an explicit @return annotation to suppress this message.",
        "Caller",
    );
}

#[test]
fn testUsesInnermostRecursiveDebugClassLoaderFrame() {
    declare();
    let message = message(FINAL);
    let trace = [
        trigger(&message, E_USER_DEPRECATED),
        loader("checkClass", &[&class("Caller")]),
        loader("checkAnnotations", &[]),
        loader("checkClass", &[&class("TriggeringClass")]),
    ];

    let resolution = resolve(&trace, &message).unwrap();

    assert_eq!(file("Caller"), resolution.caller);
}

/// `provideUnrelatedOrIncompleteTraces()`: the frames of a case.
fn unrelated_trace(name: &str, message: &str) -> Vec<Frame> {
    let deprecated = trigger(message, E_USER_DEPRECATED);
    let check = loader("checkClass", &[&class("Caller")]);
    let of_test = |frame: Frame| Frame {
        class: Some(TEST.to_owned()),
        ..frame
    };
    match name {
        "empty trace" => vec![],
        "without DebugClassLoader frame" => vec![deprecated],
        "without trigger_error frame" => vec![check],
        "different DebugClassLoader method" => {
            vec![deprecated, loader("loadClass", &[&class("Caller")])]
        }
        "dependency between trigger and DebugClassLoader" => {
            vec![deprecated, of_test(loader("dependency", &[])), check]
        }
        "object method named trigger_error" => vec![of_test(deprecated), check],
        "different message" => vec![trigger("another message", E_USER_DEPRECATED), check],
        "different error level" => vec![trigger(message, E_USER_WARNING), check],
        "missing loaded class" => vec![deprecated, loader("checkClass", &[])],
        "unknown loaded class" => vec![deprecated, loader("checkClass", &["Missing\\LoadedClass"])],
        "unknown triggering class" => vec![deprecated, check],
        other => panic!("unknown case {other}"),
    }
}

#[rstest]
#[case("empty trace")]
#[case("without DebugClassLoader frame")]
#[case("without trigger_error frame")]
#[case("different DebugClassLoader method")]
#[case("dependency between trigger and DebugClassLoader")]
#[case("object method named trigger_error")]
#[case("different message")]
#[case("different error level")]
#[case("missing loaded class")]
#[case("unknown loaded class")]
#[case("unknown triggering class")]
fn testDoesNotResolveUnrelatedOrIncompleteTraces(#[case] name: &str) {
    declare();
    let message = if name == "unknown triggering class" {
        "The \"Missing\\TriggeringClass\" class is considered final.".to_owned()
    } else {
        message(FINAL)
    };

    assert_eq!(None, resolve(&unrelated_trace(name, &message), &message));
}

/// The loader of the test: `require` declares the class of the file.
fn load(name: &str) {
    let entry = if name == class("FinalParent") {
        ClassEntry {
            doc: Some(format!(
                "/**\n * @final because \"{}\" that is deprecated\n */",
                class("ExtendsFinalParent")
            )),
            file: Some(file("FinalParent")),
            ..ClassEntry::class(name)
        }
    } else {
        ClassEntry {
            file: Some(file("ExtendsFinalParent")),
            ..ClassEntry::class(name).extends(&class("FinalParent"))
        }
    };
    engine::declare_class(entry);
}

#[test]
fn testResolvesAnActualDebugClassLoaderDeprecation() {
    let loader = DebugClassLoader::new(Autoloader::Closure(Arc::new(|class| {
        load(class);
        Ok(())
    })));
    let resolved = Arc::new(Mutex::new(None));
    let sink = Arc::clone(&resolved);
    engine::set_error_handler(
        Some(ErrorCallable::closure(Arc::new(move |_, message, _, _| {
            let message = String::from_utf8_lossy(message).into_owned();
            let trace = DebugClassLoaderIssueTriggerResolver::trace(&message);
            let resolution = resolve(&trace, &message);
            *sink.lock().unwrap() = Some((message, resolution));
            Ok(true)
        }))),
        E_ALL,
    );

    loader.load_class(&class("FinalParent")).unwrap();
    loader.load_class(&class("ExtendsFinalParent")).unwrap();
    engine::restore_error_handler();

    let (message, resolution) = resolved.lock().unwrap().take().expect("a deprecation");
    assert!(message.contains("class is considered final"), "{message}");
    assert_eq!(
        Some(Resolution {
            callee: file("FinalParent"),
            caller: file("ExtendsFinalParent"),
        }),
        resolution
    );
    assert!(DebugClassLoaderIssueTriggerResolver::trace(&message).is_empty());
}
