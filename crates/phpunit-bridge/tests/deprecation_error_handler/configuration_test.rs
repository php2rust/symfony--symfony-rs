//! Upstream: symfony/phpunit-bridge Tests/DeprecationErrorHandler/ConfigurationTest.php
//!
//! PHP builds the deprecations' traces with `debug_backtrace()`; here
//! [`debug_backtrace`] builds one of the shape PHPUnit 9 gives.

use std::fs::{self, OpenOptions};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::{env, process};

use php2rs_compatibility_tools::regex::Pcre;
use php2rs_compatibility_tools::value::json::{JSON_PRETTY_PRINT, JSON_UNESCAPED_SLASHES, encode};
use php2rs_compatibility_tools::value::url::urlencode;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_phpunit_bridge::deprecation_error_handler::configuration::{
    Configuration, Error,
};
use php2rs_rustfony_phpunit_bridge::deprecation_error_handler::deprecation::{
    Arg, Deprecation, Frame,
};
use php2rs_rustfony_phpunit_bridge::deprecation_error_handler::deprecation_group::DeprecationGroup;
use rstest::rstest;

/// `self::class`.
const SELF_CLASS: &str =
    "Symfony\\Bridge\\PhpUnit\\Tests\\DeprecationErrorHandler\\ConfigurationTest";
/// `DebugClassLoader::class`.
const DEBUG_CLASS_LOADER: &str = "Symfony\\Component\\ErrorHandler\\DebugClassLoader";
/// The location of the deprecations of the tests' traces.
const RUN_TEST: &str =
    "Symfony\\Bridge\\PhpUnit\\Tests\\DeprecationErrorHandler\\ConfigurationTest::runTest";

/// The trace `debug_backtrace()` gives in the test method `test` under
/// PHPUnit 9.
fn debug_backtrace(test: &str) -> Vec<Frame> {
    let phpunit = "/project/vendor/phpunit/phpunit";
    vec![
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
            .args(vec![Arg::Test {
                class: SELF_CLASS.to_owned(),
                name: test.to_owned(),
            }]),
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
            .file(&format!("{phpunit}/phpunit"))
            .line(107)
            .function("main")
            .class("PHPUnit\\TextUI\\Command")
            .call_type("::")
            .args(vec![]),
    ]
}

/// `$this->files`: the files `createFile()` made, removed when dropped
/// (`tearDown()`).
#[derive(Default)]
struct Files(Vec<PathBuf>);

impl Files {
    /// `createFile()`: `tempnam(sys_get_temp_dir(), 'sf-')`.
    fn create_file(&mut self) -> String {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let filename = env::temp_dir().join(format!(
            "sf-{}-{}",
            process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        fs::write(&filename, "").unwrap();
        self.0.push(filename.clone());

        filename.to_string_lossy().into_owned()
    }
}

impl Drop for Files {
    fn drop(&mut self) {
        for file in &self.0 {
            if let Ok(metadata) = fs::metadata(file) {
                let mut permissions = metadata.permissions();
                #[expect(
                    clippy::permissions_set_readonly_false,
                    reason = "the test made it read-only; it is removed right after"
                )]
                permissions.set_readonly(false);
                let _ = fs::set_permissions(file, permissions);
                let _ = fs::remove_file(file);
            }
        }
    }
}

fn url(filename: &str) -> String {
    String::from_utf8(urlencode(filename.as_bytes())).unwrap()
}

/// `json_encode($list, $flags)` of `location`, `message`, `count` arrays.
fn json_encode(entries: &[(&str, &str, i64)], flags: i64) -> String {
    let list = PhpArray::list(entries.iter().map(|(location, message, count)| {
        let mut entry = PhpArray::new();
        entry.insert(
            Key::from_bytes(b"location"),
            Value::String((*location).into()),
        );
        entry.insert(
            Key::from_bytes(b"message"),
            Value::String((*message).into()),
        );
        entry.insert(Key::from_bytes(b"count"), Value::Int(*count));
        Value::Array(entry)
    }));
    encode(&Value::Array(list), flags, 512)
        .unwrap()
        .json
        .unwrap()
}

fn build_groups(counts: &[(&'static str, usize)]) -> Vec<(&'static str, DeprecationGroup)> {
    counts
        .iter()
        .map(|&(name, count)| {
            let mut group = DeprecationGroup::new();
            let mut i = 0;
            while i < count {
                i += 1;
                group.add_notice();
            }
            (name, group)
        })
        .collect()
}

#[track_caller]
fn assert_invalid_argument(result: Result<Configuration, Error>, message: &str) {
    match result {
        Err(Error::InvalidArgument(m)) => assert!(m.contains(message), "{m}"),
        other => panic!("expected an InvalidArgumentException, got {other:?}"),
    }
}

#[test]
fn testItThrowsOnStringishValue() {
    assert_invalid_argument(Configuration::from_url_encoded_string("hi"), "hi");
}

#[test]
fn testItThrowsOnUnknownConfigurationOption() {
    assert_invalid_argument(
        Configuration::from_url_encoded_string("min[total]=42"),
        "min",
    );
}

#[test]
fn testItThrowsOnUnknownThreshold() {
    assert_invalid_argument(
        Configuration::from_url_encoded_string("max[deep]=42"),
        "deep",
    );
}

#[test]
fn testItThrowsOnStringishThreshold() {
    assert_invalid_argument(
        Configuration::from_url_encoded_string("max[total]=forty-two"),
        "forty-two",
    );
}

#[test]
fn testItNoticesExceededTotalThreshold() {
    let configuration = Configuration::from_url_encoded_string("max[total]=3").unwrap();
    assert!(configuration.tolerates(&build_groups(&[
        ("unsilenced", 1),
        ("self", 0),
        ("legacy", 1),
        ("other", 0),
        ("direct", 1),
        ("indirect", 1),
    ])));
    assert!(!configuration.tolerates(&build_groups(&[
        ("unsilenced", 1),
        ("self", 1),
        ("legacy", 1),
        ("other", 0),
        ("direct", 1),
        ("indirect", 1),
    ])));
}

#[test]
fn testItNoticesExceededSelfThreshold() {
    let configuration = Configuration::from_url_encoded_string("max[self]=1").unwrap();
    assert!(configuration.tolerates(&build_groups(&[
        ("unsilenced", 1234),
        ("self", 1),
        ("legacy", 23),
        ("other", 13),
        ("direct", 124),
        ("indirect", 3244),
    ])));
    assert!(!configuration.tolerates(&build_groups(&[
        ("unsilenced", 1234),
        ("self", 2),
        ("legacy", 23),
        ("other", 13),
        ("direct", 124),
        ("indirect", 3244),
    ])));
}

#[test]
fn testItNoticesExceededDirectThreshold() {
    let configuration =
        Configuration::from_url_encoded_string("max[direct]=1&max[self]=999999").unwrap();
    assert!(configuration.tolerates(&build_groups(&[
        ("unsilenced", 1234),
        ("self", 123),
        ("legacy", 23),
        ("other", 13),
        ("direct", 1),
        ("indirect", 3244),
    ])));
    assert!(!configuration.tolerates(&build_groups(&[
        ("unsilenced", 1234),
        ("self", 124),
        ("legacy", 23),
        ("other", 13),
        ("direct", 2),
        ("indirect", 3244),
    ])));
}

#[test]
fn testItNoticesExceededIndirectThreshold() {
    let configuration = Configuration::from_url_encoded_string(
        "max[indirect]=1&max[direct]=999999&max[self]=999999",
    )
    .unwrap();
    assert!(configuration.tolerates(&build_groups(&[
        ("unsilenced", 1234),
        ("self", 123),
        ("legacy", 23),
        ("other", 13),
        ("direct", 1234),
        ("indirect", 1),
    ])));
    assert!(!configuration.tolerates(&build_groups(&[
        ("unsilenced", 1234),
        ("self", 124),
        ("legacy", 23),
        ("other", 13),
        ("direct", 2324),
        ("indirect", 2),
    ])));
}

#[test]
fn testIndirectThresholdIsUsedAsADefaultForDirectAndSelfThreshold() {
    let configuration = Configuration::from_url_encoded_string("max[indirect]=1").unwrap();
    assert!(configuration.tolerates(&build_groups(&[
        ("unsilenced", 0),
        ("self", 1),
        ("legacy", 0),
        ("other", 0),
        ("direct", 0),
        ("indirect", 0),
    ])));
    assert!(!configuration.tolerates(&build_groups(&[
        ("unsilenced", 0),
        ("self", 2),
        ("legacy", 0),
        ("other", 0),
        ("direct", 0),
        ("indirect", 0),
    ])));
    assert!(configuration.tolerates(&build_groups(&[
        ("unsilenced", 0),
        ("self", 0),
        ("legacy", 0),
        ("other", 0),
        ("direct", 1),
        ("indirect", 0),
    ])));
    assert!(!configuration.tolerates(&build_groups(&[
        ("unsilenced", 0),
        ("self", 0),
        ("legacy", 0),
        ("other", 0),
        ("direct", 2),
        ("indirect", 0),
    ])));
}

#[test]
fn testItCanTellWhetherToDisplayAStackTrace() {
    let configuration = Configuration::from_url_encoded_string("").unwrap();
    assert!(!configuration.should_display_stack_trace("interesting"));

    let configuration = Configuration::from_regex("/^interesting/");
    assert!(!configuration.should_display_stack_trace("uninteresting"));
    assert!(configuration.should_display_stack_trace("interesting"));
}

#[rstest]
#[case::case_1("disabled", false)]
#[case::case_2("disabled=1", false)]
#[case::case_3("disabled=0", true)]
fn testItCanBeDisabled(#[case] encoded_string: &str, #[case] expected_enabled: bool) {
    let configuration = Configuration::from_url_encoded_string(encoded_string).unwrap();
    assert_eq!(expected_enabled, configuration.is_enabled());
}

#[test]
fn testItCanBeShushed() {
    let configuration = Configuration::from_url_encoded_string("verbose").unwrap();
    assert!(!configuration.verbose_output("unsilenced"));
    assert!(!configuration.verbose_output("direct"));
    assert!(!configuration.verbose_output("indirect"));
    assert!(!configuration.verbose_output("self"));
    assert!(!configuration.verbose_output("other"));
}

#[test]
fn testItCanBePartiallyShushed() {
    let configuration =
        Configuration::from_url_encoded_string("quiet[]=unsilenced&quiet[]=indirect&quiet[]=other")
            .unwrap();
    assert!(!configuration.verbose_output("unsilenced"));
    assert!(configuration.verbose_output("direct"));
    assert!(!configuration.verbose_output("indirect"));
    assert!(configuration.verbose_output("self"));
    assert!(!configuration.verbose_output("other"));
}

#[test]
fn testItThrowsOnUnknownVerbosityGroup() {
    assert_invalid_argument(
        Configuration::from_url_encoded_string("quiet[]=made-up"),
        "made-up",
    );
}

#[test]
fn testOutputIsNotVerboseInWeakMode() {
    let configuration = Configuration::in_weak_mode();
    assert!(!configuration.verbose_output("unsilenced"));
    assert!(!configuration.verbose_output("direct"));
    assert!(!configuration.verbose_output("indirect"));
    assert!(!configuration.verbose_output("self"));
    assert!(!configuration.verbose_output("other"));
}

#[rstest]
#[case::total_threshold_not_reached(
    "max[total]=1",
    &[
        ("unsilenced", 0),
        ("self", 0),
        ("legacy", 1), // Legacy group is ignored in total threshold
        ("other", 0),
        ("direct", 1),
        ("indirect", 0),
    ],
    &[
        ("unsilenced", true),
        ("self", true),
        ("legacy", true),
        ("other", true),
        ("direct", true),
        ("indirect", true),
    ]
)]
#[case::total_threshold_reached(
    "max[total]=1",
    &[
        ("unsilenced", 0),
        ("self", 0),
        ("legacy", 1),
        ("other", 0),
        ("direct", 1),
        ("indirect", 1),
    ],
    &[
        ("unsilenced", false),
        ("self", false),
        ("legacy", false),
        ("other", false),
        ("direct", false),
        ("indirect", false),
    ]
)]
#[case::direct_threshold_reached(
    "max[total]=99&max[direct]=0",
    &[
        ("unsilenced", 0),
        ("self", 0),
        ("legacy", 1),
        ("other", 0),
        ("direct", 1),
        ("indirect", 1),
    ],
    &[
        ("unsilenced", true),
        ("self", true),
        ("legacy", true),
        ("other", true),
        ("direct", false),
        ("indirect", true),
    ]
)]
#[case::indirect_self_threshold_reached(
    "max[total]=99&max[direct]=0&max[self]=0",
    &[
        ("unsilenced", 0),
        ("self", 1),
        ("legacy", 1),
        ("other", 1),
        ("direct", 1),
        ("indirect", 1),
    ],
    &[
        ("unsilenced", true),
        ("self", false),
        ("legacy", true),
        ("other", true),
        ("direct", false),
        ("indirect", true),
    ]
)]
#[case::indirect_self_threshold_not_reached(
    "max[total]=99&max[direct]=2&max[self]=2",
    &[
        ("unsilenced", 0),
        ("self", 1),
        ("legacy", 1),
        ("other", 1),
        ("direct", 1),
        ("indirect", 1),
    ],
    &[
        ("unsilenced", true),
        ("self", true),
        ("legacy", true),
        ("other", true),
        ("direct", true),
        ("indirect", true),
    ]
)]
fn testToleratesForIndividualGroups(
    #[case] deprecations_helper: &str,
    #[case] deprecations_per_type: &[(&'static str, usize)],
    #[case] expected: &[(&str, bool)],
) {
    let configuration = Configuration::from_url_encoded_string(deprecations_helper).unwrap();

    let groups = build_groups(deprecations_per_type);

    for &(group_name, tolerates) in expected {
        assert_eq!(
            tolerates,
            configuration.tolerates_for_group(group_name, &groups),
            "Deprecation type \"{group_name}\" is {}",
            if tolerates {
                "tolerated"
            } else {
                "not tolerated"
            }
        );
    }
}

#[test]
fn testBaselineGenerationEmptyFile() {
    let mut files = Files::default();
    let filename = files.create_file();
    let mut configuration = Configuration::from_url_encoded_string(&format!(
        "generateBaseline=true&baselineFile={}",
        url(&filename)
    ))
    .unwrap();
    assert!(configuration.is_generating_baseline());
    let trace = debug_backtrace("testBaselineGenerationEmptyFile");
    assert!(
        configuration
            .is_baseline_deprecation(&Deprecation::new(
                "Test message 1",
                trace.clone(),
                "",
                false
            ))
            .unwrap()
    );
    assert!(
        configuration
            .is_baseline_deprecation(&Deprecation::new(
                "Test message 2",
                trace.clone(),
                "",
                false
            ))
            .unwrap()
    );
    assert!(
        configuration
            .is_baseline_deprecation(&Deprecation::new("Test message 1", trace, "", false))
            .unwrap()
    );
    configuration.write_baseline().unwrap();
    assert_eq!(filename, configuration.get_baseline_file());
    let expected = [
        (RUN_TEST, "Test message 1", 2),
        (RUN_TEST, "Test message 2", 1),
    ];
    assert_eq!(
        json_encode(&expected, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES),
        fs::read_to_string(&filename).unwrap()
    );
}

#[test]
fn testBaselineGenerationNoFile() {
    let mut files = Files::default();
    let filename = files.create_file();
    let mut configuration = Configuration::from_url_encoded_string(&format!(
        "generateBaseline=true&baselineFile={}",
        url(&filename)
    ))
    .unwrap();
    assert!(configuration.is_generating_baseline());
    let trace = debug_backtrace("testBaselineGenerationNoFile");
    assert!(
        configuration
            .is_baseline_deprecation(&Deprecation::new(
                "Test message 1",
                trace.clone(),
                "",
                false
            ))
            .unwrap()
    );
    assert!(
        configuration
            .is_baseline_deprecation(&Deprecation::new(
                "Test message 2",
                trace.clone(),
                "",
                false
            ))
            .unwrap()
    );
    assert!(
        configuration
            .is_baseline_deprecation(&Deprecation::new(
                "Test message 2",
                trace.clone(),
                "",
                false
            ))
            .unwrap()
    );
    assert!(
        configuration
            .is_baseline_deprecation(&Deprecation::new("Test message 1", trace, "", false))
            .unwrap()
    );
    configuration.write_baseline().unwrap();
    assert_eq!(filename, configuration.get_baseline_file());
    let expected = [
        (RUN_TEST, "Test message 1", 2),
        (RUN_TEST, "Test message 2", 2),
    ];
    assert_eq!(
        json_encode(&expected, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES),
        fs::read_to_string(&filename).unwrap()
    );
}

#[test]
fn testExistingBaseline() {
    let mut files = Files::default();
    let filename = files.create_file();
    let baseline = [
        (RUN_TEST, "Test message 1", 1),
        (RUN_TEST, "Test message 2", 1),
    ];
    fs::write(&filename, json_encode(&baseline, 0)).unwrap();

    let mut configuration =
        Configuration::from_url_encoded_string(&format!("baselineFile={}", url(&filename)))
            .unwrap();
    assert!(!configuration.is_generating_baseline());
    let trace = debug_backtrace("testExistingBaseline");
    assert!(
        configuration
            .is_baseline_deprecation(&Deprecation::new(
                "Test message 1",
                trace.clone(),
                "",
                false
            ))
            .unwrap()
    );
    assert!(
        configuration
            .is_baseline_deprecation(&Deprecation::new(
                "Test message 2",
                trace.clone(),
                "",
                false
            ))
            .unwrap()
    );
    assert!(
        !configuration
            .is_baseline_deprecation(&Deprecation::new("Test message 3", trace, "", false))
            .unwrap()
    );
    assert_eq!(filename, configuration.get_baseline_file());
}

#[test]
fn testExistingBaselineAndGeneration() {
    let mut files = Files::default();
    let filename = files.create_file();
    let baseline = [
        (RUN_TEST, "Test message 1", 1),
        (RUN_TEST, "Test message 2", 1),
    ];
    fs::write(&filename, json_encode(&baseline, 0)).unwrap();
    let mut configuration = Configuration::from_url_encoded_string(&format!(
        "generateBaseline=true&baselineFile={}",
        url(&filename)
    ))
    .unwrap();
    assert!(configuration.is_generating_baseline());
    let trace = debug_backtrace("testExistingBaselineAndGeneration");
    assert!(
        configuration
            .is_baseline_deprecation(&Deprecation::new(
                "Test message 2",
                trace.clone(),
                "",
                false
            ))
            .unwrap()
    );
    assert!(
        configuration
            .is_baseline_deprecation(&Deprecation::new("Test message 3", trace, "", false))
            .unwrap()
    );
    configuration.write_baseline().unwrap();
    assert_eq!(filename, configuration.get_baseline_file());
    let expected = [
        (RUN_TEST, "Test message 2", 1),
        (RUN_TEST, "Test message 3", 1),
    ];
    assert_eq!(
        json_encode(&expected, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES),
        fs::read_to_string(&filename).unwrap()
    );
}

#[test]
fn testBaselineGenerationWithDeprecationTriggeredByDebugClassLoader() {
    let mut files = Files::default();
    let filename = files.create_file();
    let mut configuration = Configuration::from_url_encoded_string(&format!(
        "generateBaseline=true&baselineFile={}",
        url(&filename)
    ))
    .unwrap();

    let mut trace =
        debug_backtrace("testBaselineGenerationWithDeprecationTriggeredByDebugClassLoader");
    assert!(
        configuration
            .is_baseline_deprecation(&Deprecation::new(
                "Regular deprecation",
                trace.clone(),
                "",
                false
            ))
            .unwrap()
    );

    trace[2] = Frame::new()
        .class(DEBUG_CLASS_LOADER)
        .function("testBaselineGenerationWithDeprecationTriggeredByDebugClassLoader")
        .args(vec![Arg::String(SELF_CLASS.to_owned())]);

    let deprecation = Deprecation::new("Deprecation by debug class loader", trace, "", false);

    assert!(deprecation.originates_from_debug_class_loader());

    assert!(configuration.is_baseline_deprecation(&deprecation).unwrap());

    configuration.write_baseline().unwrap();
    assert_eq!(filename, configuration.get_baseline_file());
    let expected = [
        (RUN_TEST, "Regular deprecation", 1),
        (SELF_CLASS, "Deprecation by debug class loader", 1),
    ];
    assert_eq!(
        json_encode(&expected, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES),
        fs::read_to_string(&filename).unwrap()
    );
}

#[test]
fn testBaselineArgumentException() {
    assert_invalid_argument(
        Configuration::from_url_encoded_string("generateBaseline=true"),
        "You cannot use the \"generateBaseline\" configuration option without providing a \"baselineFile\" configuration option.",
    );
}

#[test]
fn testBaselineFileException() {
    let mut files = Files::default();
    let filename = files.create_file();
    fs::remove_file(&filename).unwrap();
    assert_invalid_argument(
        Configuration::from_url_encoded_string(&format!("baselineFile={}", url(&filename))),
        &format!("The baselineFile \"{filename}\" does not exist."),
    );
}

#[test]
fn testBaselineFileWriteError() {
    let mut files = Files::default();
    let filename = files.create_file();
    let mut permissions = fs::metadata(&filename).unwrap().permissions();
    permissions.set_readonly(true);
    fs::set_permissions(&filename, permissions).unwrap();
    // chmod() does not keep a superuser (root in a container) from
    // writing: there the write cannot fail
    if OpenOptions::new().write(true).open(&filename).is_ok() {
        return;
    }
    let configuration = Configuration::from_url_encoded_string(&format!(
        "generateBaseline=true&baselineFile={}",
        url(&filename)
    ))
    .unwrap();

    match configuration.write_baseline() {
        Err(Error::Warning(message)) => assert!(
            Pcre::new(b"/[Ff]ailed to open stream: Permission denied/")
                .unwrap()
                .is_match(message.as_bytes())
                .unwrap(),
            "{message}"
        ),
        other => panic!("expected an ErrorException, got {other:?}"),
    }
}

#[test]
fn testExistingIgnoreFile() {
    let mut files = Files::default();
    let filename = files.create_file();
    let ignore_patterns = ["/Test message .*/", "/^\\d* occurrences/"];
    fs::write(&filename, ignore_patterns.join("\n")).unwrap();

    let configuration =
        Configuration::from_url_encoded_string(&format!("ignoreFile={}", url(&filename))).unwrap();
    let trace = debug_backtrace("testExistingIgnoreFile");
    let ignored = |message: &str| {
        configuration
            .is_ignored_deprecation(&Deprecation::new(message, trace.clone(), "", false))
            .unwrap()
    };
    assert!(ignored("Test message 1"));
    assert!(ignored("Test message 2"));
    assert!(!ignored("Test mexxage 3"));
    assert!(ignored("1 occurrences"));
    assert!(ignored("1200 occurrences and more"));
    assert!(!ignored("Many occurrences"));
}

#[test]
fn testIgnoreFilePatternInvalid() {
    let mut files = Files::default();
    let filename = files.create_file();
    let ignore_patterns = ["/Test message (.*/"];
    fs::write(&filename, ignore_patterns.join("\n")).unwrap();

    match Configuration::from_url_encoded_string(&format!("ignoreFile={}", url(&filename))) {
        Err(Error::Runtime(message)) => {
            assert!(message.contains("missing closing parenthesis"), "{message}");
        }
        other => panic!("expected a RuntimeException, got {other:?}"),
    }
}

#[test]
fn testIgnoreFileException() {
    let mut files = Files::default();
    let filename = files.create_file();
    fs::remove_file(&filename).unwrap();
    assert_invalid_argument(
        Configuration::from_url_encoded_string(&format!("ignoreFile={}", url(&filename))),
        &format!("The ignoreFile \"{filename}\" does not exist."),
    );
}
