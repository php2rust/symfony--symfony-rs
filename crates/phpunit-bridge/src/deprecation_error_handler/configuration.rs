//! Port of `Symfony\Bridge\PhpUnit\DeprecationErrorHandler\Configuration`:
//! the deprecation handler's settings, read from
//! `SYMFONY_DEPRECATIONS_HELPER` (`max[total]=1234&max[indirect]=42`,
//! `disabled`, `weak`, a number or a regex): the thresholds per group, the
//! groups whose deprecations are shown, the ignore file, the baseline file
//! and the log file.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/phpunit-bridge DeprecationErrorHandler/Configuration.php

use std::collections::HashMap;
use std::path::Path;
use std::{fs, io};

use php2rs_compatibility_tools::regex::{Pcre, PcreError};
use php2rs_compatibility_tools::value::filter::{FILTER_VALIDATE_BOOLEAN, filter_var};
use php2rs_compatibility_tools::value::json::{
    JSON_PRETTY_PRINT, JSON_UNESCAPED_SLASHES, decode_assoc, encode,
};
use php2rs_compatibility_tools::value::numeric::{int_cast, is_numeric};
use php2rs_compatibility_tools::value::vars::parse_str;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};

use super::deprecation::Deprecation;
pub use super::deprecation::Error;
use super::deprecation_group::DeprecationGroup;

/// The threshold groups, in PHP's order.
const GROUPS: [&str; 4] = ["total", "indirect", "direct", "self"];
const TOTAL: usize = 0;
const INDIRECT: usize = 1;
const DIRECT: usize = 2;
const SELF: usize = 3;

/// The verbosity groups, in PHP's order.
const VERBOSE_GROUPS: [&str; 5] = ["unsilenced", "direct", "indirect", "self", "other"];

/// The options `SYMFONY_DEPRECATIONS_HELPER` takes.
const OPTIONS: [&str; 8] = [
    "max",
    "disabled",
    "verbose",
    "quiet",
    "ignoreFile",
    "generateBaseline",
    "baselineFile",
    "logFile",
];

/// The constructor's name in PHP's `TypeError` messages.
const CONSTRUCTOR: &str =
    "Symfony\\Bridge\\PhpUnit\\DeprecationErrorHandler\\Configuration::__construct()";

/// The baseline's counts: by location, then by message, in the order
/// PHP's nested arrays keep them.
#[derive(Debug, Clone, Default)]
struct Baseline {
    locations: Vec<(String, Vec<(String, i64)>)>,
    index: HashMap<String, (usize, HashMap<String, usize>)>,
}

impl Baseline {
    fn get(&self, location: &str, message: &str) -> Option<i64> {
        let (at, messages) = self.index.get(location)?;
        let &k = messages.get(message)?;
        Some(self.locations[*at].1[k].1)
    }

    /// `$baseline[$location][$message]`, created as 0 when not set.
    fn entry(&mut self, location: &str, message: &str) -> &mut i64 {
        let locations = &mut self.locations;
        let (at, messages) = self.index.entry(location.to_owned()).or_insert_with(|| {
            locations.push((location.to_owned(), Vec::new()));
            (locations.len() - 1, HashMap::new())
        });
        let list = &mut self.locations[*at].1;
        let k = *messages.entry(message.to_owned()).or_insert_with(|| {
            list.push((message.to_owned(), 0));
            list.len() - 1
        });
        &mut list[k].1
    }
}

/// The deprecation handler's configuration.
#[derive(Debug, Clone)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "PHP's properties: enabled and generateBaseline are independent"
)]
pub struct Configuration {
    /// `total`, `indirect`, `direct`, `self`.
    thresholds: [i64; 4],
    regex: String,
    /// `regex` compiled; `None` where `preg_match()` fails on it.
    regex_pattern: Option<Pcre>,
    enabled: bool,
    /// `unsilenced`, `direct`, `indirect`, `self`, `other`.
    verbose_output: [bool; 5],
    ignore_deprecation_patterns: Vec<Pcre>,
    generate_baseline: bool,
    baseline_file: String,
    baseline_deprecations: Baseline,
    log_file: Option<String>,
}

/// PHP's truthiness of a string.
fn is_truthy(s: &str) -> bool {
    !s.is_empty() && s != "0"
}

/// `filter_var($value, FILTER_VALIDATE_BOOLEAN)`.
fn filter_bool(value: &Value) -> bool {
    matches!(
        filter_var(value, FILTER_VALIDATE_BOOLEAN, &Value::Int(0)),
        Ok(Value::Bool(true))
    )
}

/// `(string) $value` of a scalar; `Array` for an array, as `sprintf()`
/// writes it.
fn php_string(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_else(|| "Array".to_owned(), |s| s.to_string_lossy().into_owned())
}

fn key_string(key: &Key) -> String {
    String::from_utf8_lossy(&key.bytes()).into_owned()
}

/// What `strerror()` says about `error` (Rust adds the error number, and
/// on Windows has the system's text instead of the C library's).
fn strerror(error: &io::Error) -> String {
    if cfg!(windows) {
        match error.kind() {
            io::ErrorKind::NotFound => return "No such file or directory".to_owned(),
            io::ErrorKind::PermissionDenied => return "Permission denied".to_owned(),
            _ => {}
        }
    }
    let text = error.to_string();
    match text.rfind(" (os error ") {
        Some(at) => text[..at].to_owned(),
        None => text,
    }
}

/// The warning `preg_match()` emits for a pattern it rejects, after
/// `preg_match()`.
fn preg_warning(error: &PcreError) -> String {
    match error {
        PcreError::Compile(message)
            if [
                "Empty regular expression",
                "Delimiter must",
                "No ending",
                "Unknown modifier",
                "NUL",
                "The /e modifier",
            ]
            .iter()
            .any(|prefix| message.starts_with(prefix)) =>
        {
            format!(": {message}")
        }
        PcreError::Compile(message) => format!(": Compilation failed: {message}"),
        PcreError::Unsupported(_) => format!(": {error}"),
    }
}

/// The thresholds once the given ones fill the others: `self` defaults to
/// `direct`, `direct` and `self` to `indirect`, the rest to `total`
/// (999999 when not given).
fn fill_thresholds(mut given: [Option<i64>; 4]) -> [i64; 4] {
    if let Some(direct) = given[DIRECT] {
        given[SELF].get_or_insert(direct);
    }
    if let Some(indirect) = given[INDIRECT] {
        given[DIRECT].get_or_insert(indirect);
        given[SELF].get_or_insert(indirect);
    }
    let total = given[TOTAL].unwrap_or(999_999);
    given.map(|threshold| threshold.unwrap_or(total))
}

impl Configuration {
    /// The configuration of `new self()` with `$thresholds` already
    /// checked: everything else as PHP's defaults.
    fn with_thresholds(thresholds: [Option<i64>; 4]) -> Self {
        Self {
            thresholds: fill_thresholds(thresholds),
            regex: String::new(),
            regex_pattern: None,
            enabled: true,
            verbose_output: [true; 5],
            ignore_deprecation_patterns: Vec::new(),
            generate_baseline: false,
            baseline_file: String::new(),
            baseline_deprecations: Baseline::default(),
            log_file: None,
        }
    }

    /// `new self($thresholds, '', $verboseOutput, $ignoreFile,
    /// $generateBaseline, $baselineFile, $logFile)`.
    fn new(
        thresholds: &PhpArray,
        verbose_output: &[(String, bool)],
        ignore_file: &str,
        generate_baseline: bool,
        baseline_file: &str,
        log_file: Option<&str>,
    ) -> Result<Self, Error> {
        let mut given = [None; 4];
        for (group, threshold) in thresholds.iter() {
            let name = key_string(group);
            let Some(at) = GROUPS
                .iter()
                .position(|g| group.as_str().is_some() && *g == name)
            else {
                return Err(Error::InvalidArgument(format!(
                    "Unrecognized threshold \"{name}\", expected one of \"{}\".",
                    GROUPS.join("\", \"")
                )));
            };
            let numeric = match threshold {
                Value::String(s) => is_numeric(s.as_bytes()),
                Value::Int(_) | Value::Float(_) => true,
                _ => false,
            };
            if !numeric {
                return Err(Error::InvalidArgument(format!(
                    "Threshold for group \"{name}\" has invalid value \"{}\".",
                    php_string(threshold)
                )));
            }
            given[at] = Some(int_cast(threshold));
        }
        let mut configuration = Self::with_thresholds(given);

        for (group, status) in verbose_output {
            let Some(at) = VERBOSE_GROUPS.iter().position(|g| g == group) else {
                return Err(Error::InvalidArgument(format!(
                    "Unsupported verbosity group \"{group}\", expected one of \"{}\".",
                    VERBOSE_GROUPS.join("\", \"")
                )));
            };
            configuration.verbose_output[at] = *status;
        }

        if is_truthy(ignore_file) {
            configuration.ignore_deprecation_patterns = Self::read_ignore_file(ignore_file)?;
        }

        if generate_baseline && !is_truthy(baseline_file) {
            return Err(Error::InvalidArgument(
                "You cannot use the \"generateBaseline\" configuration option without providing a \"baselineFile\" configuration option."
                    .into(),
            ));
        }
        configuration.generate_baseline = generate_baseline;
        baseline_file.clone_into(&mut configuration.baseline_file);
        if is_truthy(baseline_file) && !generate_baseline {
            if !Path::new(baseline_file).is_file() {
                return Err(Error::InvalidArgument(format!(
                    "The baselineFile \"{baseline_file}\" does not exist."
                )));
            }
            configuration.read_baseline();
        }

        configuration.log_file = log_file.map(str::to_owned);

        Ok(configuration)
    }

    /// The patterns of the ignore file: one per line, `#` comments and
    /// blank lines skipped; a pattern `preg_match()` rejects is a
    /// `\RuntimeException`.
    fn read_ignore_file(ignore_file: &str) -> Result<Vec<Pcre>, Error> {
        if !Path::new(ignore_file).is_file() {
            return Err(Error::InvalidArgument(format!(
                "The ignoreFile \"{ignore_file}\" does not exist."
            )));
        }
        let invalid = |line: usize, warning: &str| {
            Error::Runtime(format!(
                "Invalid pattern found in \"{ignore_file}\" on line \"{line}\"{warning}"
            ))
        };
        let contents = fs::read(ignore_file).map_err(|error| {
            // file()'s warning, without its first 12 bytes as PHP cuts it
            let warning = format!(
                "file({ignore_file}): Failed to open stream: {}",
                strerror(&error)
            );
            invalid(1, warning.get(12..).unwrap_or_default())
        })?;
        let mut patterns = Vec::new();
        for (line, pattern) in contents.split_inclusive(|&b| b == b'\n').enumerate() {
            if php2rs_compatibility_tools::value::string::trim(pattern)
                .first()
                .is_none_or(|&c| c == b'#')
            {
                continue;
            }
            match Pcre::new(pattern) {
                Ok(compiled) => patterns.push(compiled),
                Err(error) => return Err(invalid(1 + line, &preg_warning(&error))),
            }
        }

        Ok(patterns)
    }

    /// Reads the baseline file: a JSON list of `location`, `message` and
    /// `count`.
    fn read_baseline(&mut self) {
        let Ok(contents) = fs::read(&self.baseline_file) else {
            return;
        };
        let Ok(Value::Array(map)) = decode_assoc(&contents, 512, false) else {
            return;
        };
        let property = |entry: &Value, name: &str| match entry {
            Value::Array(entry) => entry
                .get(&Key::from_bytes(name.as_bytes()))
                .cloned()
                .unwrap_or_default(),
            _ => Value::Null,
        };
        for baseline_deprecation in map.values() {
            let key = |name| {
                Key::from_value(&property(baseline_deprecation, name))
                    .map_or_else(String::new, |key| key_string(&key))
            };
            let (location, message) = (key("location"), key("message"));
            *self.baseline_deprecations.entry(&location, &message) =
                int_cast(&property(baseline_deprecation, "count"));
        }
    }

    /// `isEnabled()`.
    pub const fn is_enabled(&self) -> bool {
        self.enabled
    }

    /// The groups' total, the legacy group excluded.
    fn grand_total<K: AsRef<str>>(deprecation_groups: &[(K, DeprecationGroup)]) -> usize {
        deprecation_groups
            .iter()
            .filter(|(name, _)| "legacy" != name.as_ref())
            .map(|(_, group)| group.count())
            .sum()
    }

    /// The count of the group `name`; 0 for a group that is not there
    /// (where PHP fails calling `count()` on `null`).
    fn group_count<K: AsRef<str>>(
        deprecation_groups: &[(K, DeprecationGroup)],
        name: &str,
    ) -> usize {
        deprecation_groups
            .iter()
            .find(|(group, _)| group.as_ref() == name)
            .map_or(0, |(_, group)| group.count())
    }

    fn exceeds(count: usize, threshold: i64) -> bool {
        i64::try_from(count).unwrap_or(i64::MAX) > threshold
    }

    /// `tolerates($deprecationGroups)`: whether no threshold is exceeded;
    /// the groups by name.
    pub fn tolerates<K: AsRef<str>>(&self, deprecation_groups: &[(K, DeprecationGroup)]) -> bool {
        if Self::exceeds(
            Self::grand_total(deprecation_groups),
            self.thresholds[TOTAL],
        ) {
            return false;
        }

        for (deprecation_type, threshold) in [
            ("self", self.thresholds[SELF]),
            ("direct", self.thresholds[DIRECT]),
            ("indirect", self.thresholds[INDIRECT]),
        ] {
            if Self::exceeds(
                Self::group_count(deprecation_groups, deprecation_type),
                threshold,
            ) {
                return false;
            }
        }

        true
    }

    /// `isIgnoredDeprecation($deprecation)`: whether a pattern of the
    /// ignore file matches its message; a pattern that fails while
    /// matching (the backtracking limit) is a `\RuntimeException` with
    /// `preg_last_error_msg()`.
    pub fn is_ignored_deprecation(&self, deprecation: &Deprecation) -> Result<bool, Error> {
        if self.ignore_deprecation_patterns.is_empty() {
            return Ok(false);
        }
        let message = deprecation.get_message();
        let mut matched = false;
        for pattern in &self.ignore_deprecation_patterns {
            matched |= pattern
                .is_match(message.as_bytes())
                .map_err(|error| Error::Runtime(error.0))?;
        }

        // preg_filter() returns the message ('$0' keeps it) when a pattern
        // matched, null when none did
        Ok(matched && is_truthy(message))
    }

    /// `toleratesForGroup($groupName, $deprecationGroups)`: true if the
    /// threshold is not reached for the deprecation type nor for the total.
    pub fn tolerates_for_group<K: AsRef<str>>(
        &self,
        group_name: &str,
        deprecation_groups: &[(K, DeprecationGroup)],
    ) -> bool {
        if Self::exceeds(
            Self::grand_total(deprecation_groups),
            self.thresholds[TOTAL],
        ) {
            return false;
        }

        let threshold = match group_name {
            "self" => self.thresholds[SELF],
            "direct" => self.thresholds[DIRECT],
            "indirect" => self.thresholds[INDIRECT],
            _ => return true,
        };

        !Self::exceeds(Self::group_count(deprecation_groups, group_name), threshold)
    }

    /// `isBaselineDeprecation($deprecation)`: whether the baseline allows
    /// it (and counts it off), or, when generating the baseline, counts it
    /// in.
    pub fn is_baseline_deprecation(&mut self, deprecation: &Deprecation) -> Result<bool, Error> {
        if deprecation.is_legacy()? {
            return Ok(false);
        }

        let location = if deprecation.originates_from_debug_class_loader() {
            deprecation.triggering_class()?.to_owned()
        } else if deprecation.originates_from_an_object() {
            format!(
                "{}::{}",
                deprecation.originating_class()?,
                deprecation.originating_method()?
            )
        } else {
            "procedural code".to_owned()
        };
        // PHP's array keys: a location or message like "12" is the key 12,
        // which reads back as "12"
        let location = key_string(&Key::from_bytes(location.as_bytes()));
        let message = key_string(&Key::from_bytes(deprecation.get_message().as_bytes()));

        let mut result = self
            .baseline_deprecations
            .get(&location, &message)
            .is_some_and(|count| count > 0);
        if self.generate_baseline {
            let count = self.baseline_deprecations.entry(&location, &message);
            if result {
                *count += 1;
            } else {
                *count = 1;
                result = true;
            }
        } else if result {
            *self.baseline_deprecations.entry(&location, &message) -= 1;
        }

        Ok(result)
    }

    /// `isGeneratingBaseline()`.
    pub const fn is_generating_baseline(&self) -> bool {
        self.generate_baseline
    }

    /// `getBaselineFile()`.
    pub fn get_baseline_file(&self) -> &str {
        &self.baseline_file
    }

    /// `writeBaseline()`: writes the baseline as pretty-printed JSON. A file
    /// that cannot be written is `file_put_contents()`'s warning.
    pub fn write_baseline(&self) -> Result<(), Error> {
        let field = |name: &str| Key::from_bytes(name.as_bytes());
        let map = PhpArray::list(self.baseline_deprecations.locations.iter().flat_map(
            |(location, messages)| {
                messages.iter().map(move |(message, count)| {
                    let mut entry = PhpArray::new();
                    entry.insert(
                        field("location"),
                        Key::from_bytes(location.as_bytes()).to_value(),
                    );
                    entry.insert(
                        field("message"),
                        Key::from_bytes(message.as_bytes()).to_value(),
                    );
                    entry.insert(field("count"), Value::Int(*count));
                    Value::Array(entry)
                })
            },
        ));
        // json_encode() is false (written as '') for a message that is not
        // UTF-8
        let json = encode(
            &Value::Array(map),
            JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES,
            512,
        )
        .ok()
        .and_then(|encoded| encoded.json)
        .unwrap_or_default();
        fs::write(&self.baseline_file, json).map_err(|error| {
            Error::Warning(format!(
                "file_put_contents({}): Failed to open stream: {}",
                self.baseline_file,
                strerror(&error)
            ))
        })
    }

    /// `shouldDisplayStackTrace($message)`: whether the regex matches.
    pub fn should_display_stack_trace(&self, message: &str) -> bool {
        !self.regex.is_empty()
            && self
                .regex_pattern
                .as_ref()
                .is_some_and(|pattern| pattern.is_match(message.as_bytes()).unwrap_or(false))
    }

    /// `isInRegexMode()`.
    pub const fn is_in_regex_mode(&self) -> bool {
        !self.regex.is_empty()
    }

    /// `verboseOutput($group)`: whether the group's deprecations are shown;
    /// false for a group that does not exist (PHP fails there).
    pub fn verbose_output(&self, group: &str) -> bool {
        VERBOSE_GROUPS
            .iter()
            .position(|g| *g == group)
            .is_some_and(|at| self.verbose_output[at])
    }

    /// `shouldWriteToLogFile()`.
    pub const fn should_write_to_log_file(&self) -> bool {
        self.log_file.is_some()
    }

    /// `getLogFile()`.
    pub fn get_log_file(&self) -> Option<&str> {
        self.log_file.as_deref()
    }

    /// `fromUrlEncodedString($serializedConfiguration)`: an encoded string,
    /// for instance `max[total]=1234&max[indirect]=42`.
    pub fn from_url_encoded_string(serialized_configuration: &str) -> Result<Self, Error> {
        let normalized_configuration = parse_str(serialized_configuration.as_bytes());
        for key in normalized_configuration.keys() {
            let name = key_string(key);
            if key.as_str().is_none() || !OPTIONS.contains(&name.as_str()) {
                return Err(Error::InvalidArgument(format!(
                    "Unknown configuration option \"{name}\"."
                )));
            }
        }
        let option = |name: &str| normalized_configuration.get(&Key::from_bytes(name.as_bytes()));

        if let Some(disabled) = option("disabled")
            && (matches!(disabled, Value::String(s) if s.as_bytes().is_empty())
                || filter_bool(disabled))
        {
            return Ok(Self::in_disabled_mode());
        }

        let verbose = option("verbose").is_none_or(filter_bool);
        let mut verbose_output: Vec<(String, bool)> = VERBOSE_GROUPS
            .iter()
            .map(|&group| (group.to_owned(), verbose))
            .collect();

        if let Some(Value::Array(quiet)) = option("quiet") {
            for shushed_group in quiet.values() {
                let Some(key) = Key::from_value(shushed_group) else {
                    return Err(Error::Type(
                        "Cannot access offset of type array on array".into(),
                    ));
                };
                let shushed_group = key_string(&key);
                match verbose_output
                    .iter_mut()
                    .find(|(group, _)| *group == shushed_group)
                {
                    Some((_, status)) => *status = false,
                    None => verbose_output.push((shushed_group, false)),
                }
            }
        }

        let string_argument = |name: &str, position: u8, nullable: bool| match option(name) {
            None => Ok(None),
            Some(Value::Array(_)) => Err(Error::Type(format!(
                "{CONSTRUCTOR}: Argument #{position} (${name}) must be of type {}string, array given",
                if nullable { "?" } else { "" }
            ))),
            Some(value) => Ok(Some(php_string(value))),
        };

        let generate_baseline = option("generateBaseline").is_some_and(filter_bool);
        let thresholds = match option("max") {
            None => {
                let mut total = PhpArray::new();
                total.insert(Key::from_bytes(b"total"), Value::Int(0));
                total
            }
            Some(Value::Array(max)) => max.clone(),
            Some(_) => {
                return Err(Error::Type(format!(
                    "{CONSTRUCTOR}: Argument #1 ($thresholds) must be of type array, string given"
                )));
            }
        };
        let ignore_file = string_argument("ignoreFile", 4, false)?.unwrap_or_default();
        let baseline_file = string_argument("baselineFile", 6, false)?.unwrap_or_default();
        let log_file = string_argument("logFile", 7, true)?;

        Self::new(
            &thresholds,
            &verbose_output,
            &ignore_file,
            generate_baseline,
            &baseline_file,
            log_file.as_deref(),
        )
    }

    /// `inDisabledMode()`.
    pub fn in_disabled_mode() -> Self {
        let mut configuration = Self::with_thresholds([None; 4]);
        configuration.enabled = false;

        configuration
    }

    /// `inStrictMode()`: no deprecation tolerated.
    pub fn in_strict_mode() -> Self {
        Self::with_thresholds([Some(0), None, None, None])
    }

    /// `inWeakMode()`: every deprecation tolerated and none shown.
    pub fn in_weak_mode() -> Self {
        let mut configuration = Self::with_thresholds([None; 4]);
        configuration.verbose_output = [false; 5];

        configuration
    }

    /// `fromNumber($upperBound)`: at most this many deprecations.
    pub fn from_number(upper_bound: i64) -> Self {
        Self::with_thresholds([Some(upper_bound), None, None, None])
    }

    /// `fromRegex($regex)`: a stack trace for the deprecations whose
    /// message matches.
    pub fn from_regex(regex: &str) -> Self {
        let mut configuration = Self::with_thresholds([None; 4]);
        regex.clone_into(&mut configuration.regex);
        configuration.regex_pattern = Pcre::new(regex.as_bytes()).ok();

        configuration
    }
}
