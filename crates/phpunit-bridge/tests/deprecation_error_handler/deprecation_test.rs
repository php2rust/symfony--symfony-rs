//! Upstream: symfony/phpunit-bridge Tests/DeprecationErrorHandler/DeprecationTest.php
//!
//! PHP builds traces with `debug_backtrace()` and points the bridge at
//! its own sources by rewriting Composer's loader (`setUpBeforeClass()`);
//! here [`debug_backtrace`] builds a trace of the shape PHPUnit 9 gives
//! and [`set_up_before_class`] registers a vendor directory and the
//! crate's directory as Composer's autoloader would.

use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::{env, fs, process};

use php2rs_compatibility_tools::value::reflection::{ClassInfo, MethodInfo};
use php2rs_compatibility_tools::value::serialize::serialize;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_phpunit_bridge::deprecation_error_handler::deprecation::{
    Arg, Deprecation, DeprecationType, Frame, register_composer_autoloader, reset_environment,
};
use rstest::rstest;
use symfony_php_classes::UserClass;

/// The deprecation environment (vendor directories, the class table) is
/// process-wide.
static LOCK: Mutex<()> = Mutex::new(());

/// `self::class`.
const SELF_CLASS: &str =
    "Symfony\\Bridge\\PhpUnit\\Tests\\DeprecationErrorHandler\\DeprecationTest";
/// `__FILE__`.
const FILE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/deprecation_error_handler/deprecation_test.rs"
);
/// `SymfonyTestsListenerTrait::class` as the test's namespace resolves it.
const SYMFONY_TESTS_LISTENER_TRAIT: &str =
    "Symfony\\Bridge\\PhpUnit\\Tests\\DeprecationErrorHandler\\SymfonyTestsListenerTrait";
/// `SymfonyTestsListenerForV7::class`.
const SYMFONY_TESTS_LISTENER_FOR_V7: &str =
    "Symfony\\Bridge\\PhpUnit\\Legacy\\SymfonyTestsListenerForV7";
/// `DeprecationErrorHandler::class`.
const DEPRECATION_ERROR_HANDLER: &str = "Symfony\\Bridge\\PhpUnit\\DeprecationErrorHandler";

/// A vendor directory of Composer's, in the temporary directory.
fn vendor_dir() -> String {
    env::temp_dir()
        .join(format!("sf-phpunit-bridge-deprecation-{}", process::id()))
        .join("vendor")
        .to_string_lossy()
        .into_owned()
}

/// What `setUpBeforeClass()` and `getVendorDir()` set up, undone as
/// `tearDownAfterClass()` does when dropped.
struct Fixture {
    _lock: MutexGuard<'static, ()>,
    root: PathBuf,
}

impl Drop for Fixture {
    fn drop(&mut self) {
        reset_environment();
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn set_up_before_class() -> Fixture {
    let lock = LOCK.lock().unwrap_or_else(PoisonError::into_inner);
    reset_environment();
    let vendor_dir = PathBuf::from(vendor_dir());
    let root = vendor_dir.parent().unwrap().to_path_buf();
    fs::create_dir_all(vendor_dir.join("composer")).unwrap();
    fs::write(vendor_dir.join("composer/installed.json"), "[]").unwrap();
    fs::create_dir_all(vendor_dir.join("myfakevendor/myfakepackage1")).unwrap();
    fs::create_dir_all(vendor_dir.join("myfakevendor/myfakepackage2")).unwrap();
    fs::write(
        vendor_dir.join("myfakevendor/myfakepackage1/MyFakeFile1.php"),
        "",
    )
    .unwrap();
    fs::write(
        vendor_dir.join("myfakevendor/myfakepackage1/MyFakeFile2.php"),
        "",
    )
    .unwrap();
    fs::write(
        vendor_dir.join("myfakevendor/myfakepackage2/MyFakeFile.php"),
        "",
    )
    .unwrap();
    // $currentValue['Symfony\\Bridge\\PhpUnit\\'] = [realpath(__DIR__.'/../..')];
    assert!(register_composer_autoloader(
        &vendor_dir.to_string_lossy(),
        &[env!("CARGO_MANIFEST_DIR")]
    ));

    Fixture { _lock: lock, root }
}

/// This method is here to simulate the extra level from the piece of code
/// triggering an error to the error handler: the trace `debug_backtrace()`
/// gives in `debugBacktrace()` called by the test method `test` under
/// PHPUnit 9.
fn debug_backtrace(test: &str) -> Vec<Frame> {
    let phpunit = "/project/vendor/phpunit/phpunit";
    let test_case = Arg::Test {
        class: SELF_CLASS.to_owned(),
        name: test.to_owned(),
    };
    vec![
        Frame::new()
            .file(FILE)
            .line(60)
            .function("debugBacktrace")
            .class(SELF_CLASS)
            .object(SELF_CLASS)
            .call_type("->")
            .args(vec![]),
        Frame::new()
            .file(&format!("{phpunit}/src/Framework/TestCase.php"))
            .line(1548)
            .function(test)
            .class(SELF_CLASS)
            .object(SELF_CLASS)
            .call_type("->")
            .args(vec![]),
        Frame::new()
            .file(&format!("{phpunit}/src/Framework/TestCase.php"))
            .line(1154)
            .function("runTest")
            .class("PHPUnit\\Framework\\TestCase")
            .object(SELF_CLASS)
            .call_type("->")
            .args(vec![]),
        Frame::new()
            .file(&format!("{phpunit}/src/Framework/TestResult.php"))
            .line(728)
            .function("runBare")
            .class("PHPUnit\\Framework\\TestCase")
            .object(SELF_CLASS)
            .call_type("->")
            .args(vec![]),
        Frame::new()
            .file(&format!("{phpunit}/src/Framework/TestCase.php"))
            .line(904)
            .function("run")
            .class("PHPUnit\\Framework\\TestResult")
            .object("PHPUnit\\Framework\\TestResult")
            .call_type("->")
            .args(vec![test_case]),
        Frame::new()
            .file(&format!("{phpunit}/src/Framework/TestSuite.php"))
            .line(675)
            .function("run")
            .class("PHPUnit\\Framework\\TestCase")
            .object(SELF_CLASS)
            .call_type("->")
            .args(vec![Arg::Object(
                "PHPUnit\\Framework\\TestResult".to_owned(),
            )]),
        Frame::new()
            .file(&format!("{phpunit}/src/TextUI/TestRunner.php"))
            .line(661)
            .function("run")
            .class("PHPUnit\\Framework\\TestSuite")
            .object("PHPUnit\\Framework\\TestSuite")
            .call_type("->")
            .args(vec![Arg::Object(
                "PHPUnit\\Framework\\TestResult".to_owned(),
            )]),
        Frame::new()
            .file(&format!("{phpunit}/src/TextUI/Command.php"))
            .line(144)
            .function("run")
            .class("PHPUnit\\TextUI\\TestRunner")
            .object("PHPUnit\\TextUI\\TestRunner")
            .call_type("->")
            .args(vec![
                Arg::Object("PHPUnit\\Framework\\TestSuite".to_owned()),
                Arg::Array,
                Arg::Array,
                Arg::Bool(true),
            ]),
        Frame::new()
            .file(&format!("{phpunit}/src/TextUI/Command.php"))
            .line(97)
            .function("run")
            .class("PHPUnit\\TextUI\\Command")
            .object("PHPUnit\\TextUI\\Command")
            .call_type("->")
            .args(vec![Arg::Array, Arg::Bool(true)]),
        Frame::new()
            .file(&format!("{phpunit}/phpunit"))
            .line(107)
            .function("main")
            .class("PHPUnit\\TextUI\\Command")
            .call_type("::")
            .args(vec![]),
    ]
}

/// `serialize($array)` of string keys.
fn serialize_array(entries: Vec<(&str, Value)>) -> String {
    let mut array = PhpArray::new();
    for (key, value) in entries {
        array.insert(Key::from_bytes(key.as_bytes()), value);
    }
    serialize(&Value::Array(array))
        .to_string_lossy()
        .into_owned()
}

fn string(s: &str) -> Value {
    Value::String(s.into())
}

#[test]
fn testItCanDetermineTheClassWhereTheDeprecationHappened() {
    let _fixture = set_up_before_class();
    let deprecation = Deprecation::new(
        "💩",
        debug_backtrace("testItCanDetermineTheClassWhereTheDeprecationHappened"),
        FILE,
        false,
    );
    assert!(deprecation.originates_from_an_object());
    assert_eq!(SELF_CLASS, deprecation.originating_class().unwrap());
    assert_eq!(
        "testItCanDetermineTheClassWhereTheDeprecationHappened",
        deprecation.originating_method().unwrap()
    );
}

#[test]
fn testItCanTellWhetherItIsInternal() {
    let _fixture = set_up_before_class();
    let deprecation = Deprecation::new(
        "💩",
        debug_backtrace("testItCanTellWhetherItIsInternal"),
        FILE,
        false,
    );
    assert_eq!(Deprecation::TYPE_SELF, deprecation.get_type());
}

#[test]
fn testLegacyTestMethodIsDetectedAsSuch() {
    let _fixture = set_up_before_class();
    let deprecation = Deprecation::new(
        "💩",
        debug_backtrace("testLegacyTestMethodIsDetectedAsSuch"),
        FILE,
        false,
    );
    assert!(deprecation.is_legacy().unwrap());
}

#[test]
fn testMethodInheritedFromAnInternalClassIsNotLegacy() {
    let _fixture = set_up_before_class();
    // $object = new class extends \ArrayObject {};
    let array_object = ClassInfo::new("ArrayObject")
        .internal()
        .method(MethodInfo::new("count"));
    let object = format!("ArrayObject@anonymous\0{FILE}:72$0");
    symfony_php_classes::declare(UserClass::new(array_object.clone()));
    symfony_php_classes::declare(UserClass::new(
        ClassInfo::new(&object).extends(&array_object),
    ));
    let deprecation = Deprecation::new(
        "💩",
        vec![
            Frame::new(),
            Frame::new(),
            Frame::new(),
            Frame::new()
                .class("ArrayObject")
                .function("count")
                .object(&object)
                .file(FILE),
        ],
        FILE,
        false,
    );

    assert!(!deprecation.is_legacy().unwrap());
}

#[test]
fn testItCanBeConvertedToAString() {
    let _fixture = set_up_before_class();
    let deprecation = Deprecation::new(
        "💩",
        debug_backtrace("testItCanBeConvertedToAString"),
        FILE,
        false,
    );
    assert!(deprecation.to_string().contains("💩"));
    assert!(
        deprecation
            .to_string()
            .contains("testItCanBeConvertedToAString")
    );
}

#[test]
fn testItRulesOutFilesOutsideVendorsAsIndirect() {
    let _fixture = set_up_before_class();
    let deprecation = Deprecation::new(
        "💩",
        debug_backtrace("testItRulesOutFilesOutsideVendorsAsIndirect"),
        FILE,
        false,
    );
    assert_ne!(Deprecation::TYPE_INDIRECT, deprecation.get_type());
}

#[rstest]
#[case::not_from_phpunit_and_not_a_whitelisted_message(
    false,
    "My\\Source\\Code",
    "Self deprecating humor is deprecated by itself"
)]
#[case::from_phpunit_but_not_a_whitelisted_message(
    false,
    "PHPUnit\\Random\\Piece\\Of\\Code",
    "Self deprecating humor is deprecated by itself"
)]
#[case::whitelisted_message_but_not_from_phpunit(
    false,
    "My\\Source\\Code",
    "Function ReflectionType::__toString() is deprecated"
)]
#[case::from_phpunit_and_whitelisted_message(
    true,
    "PHPUnit\\Random\\Piece\\Of\\Code",
    "Function ReflectionType::__toString() is deprecated"
)]
fn testItMutesOnlySpecificErrorMessagesWhenTheCallingCodeIsInPhpunit(
    #[case] muted: bool,
    #[case] calling_class: &str,
    #[case] message: &str,
) {
    let _fixture = set_up_before_class();
    let mut trace =
        debug_backtrace("testItMutesOnlySpecificErrorMessagesWhenTheCallingCodeIsInPhpunit");
    trace.insert(0, Frame::new().class(calling_class));
    trace.insert(0, Frame::new().class(DEPRECATION_ERROR_HANDLER));
    let deprecation = Deprecation::new(message, trace, "should_not_matter.php", false);
    assert_eq!(muted, deprecation.is_muted());
}

#[test]
fn testNotMutedIfNotCalledFromAClassButARandomFile() {
    let _fixture = set_up_before_class();
    let deprecation = Deprecation::new(
        "Function ReflectionType::__toString() is deprecated",
        vec![
            Frame::new().file("should_not_matter.php"),
            Frame::new().file("should_not_matter_either.php"),
        ],
        "my-procedural-controller.php",
        false,
    );
    assert!(!deprecation.is_muted());
}

#[test]
fn testItTakesMutesDeprecationFromPhpUnitFiles() {
    let _fixture = set_up_before_class();
    let separator = std::path::MAIN_SEPARATOR;
    let deprecation = Deprecation::new(
        "Function ReflectionType::__toString() is deprecated",
        vec![
            Frame::new().file("should_not_matter.php"),
            Frame::new().file("should_not_matter_either.php"),
        ],
        &format!("random_path{separator}vendor{separator}phpunit{separator}whatever.php"),
        false,
    );
    assert!(deprecation.is_muted());
}

#[rstest]
#[case::not_from_vendors_file(Deprecation::TYPE_SELF, String::new(), "MyClass1", FILE)]
#[case::nonexistent_file(
    Deprecation::TYPE_UNDETERMINED,
    String::new(),
    "MyClass1",
    "dummy_vendor_path"
)]
#[case::serialized_trace_with_nonexistent_triggering_file(
    Deprecation::TYPE_UNDETERMINED,
    serialize_array(vec![
        ("class", string("")),
        ("method", string("")),
        ("deprecation", string("")),
        ("triggering_file", string("dummy_vendor_path")),
        ("files_stack", Value::Array(PhpArray::new())),
    ]),
    SYMFONY_TESTS_LISTENER_FOR_V7,
    ""
)]
fn testGetTypeDetectsSelf(
    #[case] expected_type: DeprecationType,
    #[case] message: String,
    #[case] trace_class: &str,
    #[case] file: &str,
) {
    let _fixture = set_up_before_class();
    let trace = vec![
        Frame::new().class("MyClass1").function("myMethod"),
        Frame::new().function("trigger_error"),
        Frame::new()
            .class(SYMFONY_TESTS_LISTENER_TRAIT)
            .function("endTest"),
        Frame::new().class(trace_class).function("myMethod"),
    ];
    let deprecation = Deprecation::new(&message, trace, file, false);
    assert_eq!(expected_type, deprecation.get_type());
}

/// `providerGetTypeUsesRightTrace()`'s `$fakeTrace`.
fn fake_trace() -> Vec<Frame> {
    vec![
        Frame::new().function("trigger_error"),
        Frame::new()
            .class(SYMFONY_TESTS_LISTENER_TRAIT)
            .function("endTest"),
        Frame::new()
            .class(SYMFONY_TESTS_LISTENER_FOR_V7)
            .function("endTest"),
    ]
}

/// `serialize()` of a report whose files are in the fake packages.
fn serialized_report(files: &[&str]) -> String {
    let vendor_dir = vendor_dir();
    serialize_array(vec![
        ("deprecation", string("My deprecation message")),
        ("class", string("MyClass")),
        ("method", string("myMethod")),
        (
            "files_stack",
            Value::Array(PhpArray::list(
                files
                    .iter()
                    .map(|file| string(&format!("{vendor_dir}/myfakevendor/{file}"))),
            )),
        ),
    ])
}

#[rstest]
#[case::no_file_in_stack(
    Deprecation::TYPE_DIRECT,
    String::new(),
    vec![Frame::new().function("myfunc1"), Frame::new().function("myfunc2")]
)]
#[case::files_in_stack_from_various_packages(
    Deprecation::TYPE_INDIRECT,
    String::new(),
    vec![
        Frame::new()
            .function("myfunc1")
            .file(&format!("{}/myfakevendor/myfakepackage1/MyFakeFile1.php", vendor_dir())),
        Frame::new()
            .function("myfunc2")
            .file(&format!("{}/myfakevendor/myfakepackage2/MyFakeFile.php", vendor_dir())),
    ]
)]
#[case::serialized_stack_files_from_same_package(
    Deprecation::TYPE_DIRECT,
    serialized_report(&[
        "myfakepackage1/MyFakeFile1.php",
        "myfakepackage1/MyFakeFile2.php",
    ]),
    fake_trace()
)]
#[case::serialized_stack_files_from_various_packages(
    Deprecation::TYPE_INDIRECT,
    serialized_report(&[
        "myfakepackage1/MyFakeFile1.php",
        "myfakepackage2/MyFakeFile.php",
    ]),
    fake_trace()
)]
fn testGetTypeUsesRightTrace(
    #[case] expected_type: DeprecationType,
    #[case] message: String,
    #[case] trace: Vec<Frame>,
) {
    let _fixture = set_up_before_class();
    let deprecation = Deprecation::new(
        &message,
        trace,
        &format!(
            "{}/myfakevendor/myfakepackage2/MyFakeFile.php",
            vendor_dir()
        ),
        false,
    );
    assert_eq!(expected_type, deprecation.get_type());
}
