//! What `FrameworkBundle`'s test assertion traits use of PHPUnit: `fail()`,
//! `assertThat()`, the `LogicalNot` and `LogicalAnd` operators, and the
//! constraints of http-foundation, browser-kit and dom-crawler behind one
//! [`Constraint`] trait.
//!
//! PHPUnit's exporter is not ported: where PHPUnit prints the whole value
//! (a `LogicalAnd` that fails, `assertNotEmpty()`), the value is described
//! as `Class Object (...)` with its string form, not as sebastian/exporter
//! prints it.
//!
//! Upstream: none

use std::fmt;
use std::fmt::Write as _;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_browser_kit::test::constraint::{Browser, Constraint as BrowserKitConstraintTrait};
use symfony_dom_crawler::crawler::Crawler;
use symfony_dom_crawler::test::constraint::Constraint as DomCrawlerConstraintTrait;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::response::Response;
use symfony_http_foundation::test::constraint::Constraint as HttpFoundationConstraintTrait;

/// An exception thrown by `matches()`.
pub type Thrown = Box<dyn std::error::Error + Send + Sync>;

/// `\ErrorException`: the server-side exception a failed response
/// assertion reports as its previous exception.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ErrorException {
    /// `getMessage()`.
    pub message: String,
    /// `getFile()`.
    pub file: String,
    /// `getLine()`.
    pub line: i64,
}

/// What an assertion throws.
#[derive(Debug)]
pub enum AssertionError {
    /// `ExpectationFailedException` (an `AssertionFailedError`), with its
    /// previous exception.
    ExpectationFailed {
        /// `getMessage()`.
        message: String,
        /// `getPrevious()`.
        previous: Option<ErrorException>,
    },
    /// `AssertionFailedError`, from `fail()`.
    Failed(String),
    /// Another exception, from the value's methods.
    Thrown(Thrown),
}

impl AssertionError {
    /// `getMessage()`.
    #[must_use]
    pub fn message(&self) -> String {
        match self {
            Self::ExpectationFailed { message, .. } | Self::Failed(message) => message.clone(),
            Self::Thrown(thrown) => thrown.to_string(),
        }
    }

    /// `instanceof AssertionFailedError`.
    #[must_use]
    pub fn is_assertion_failed(&self) -> bool {
        !matches!(self, Self::Thrown(_))
    }

    /// An `ExpectationFailedException` without a previous exception.
    #[must_use]
    pub fn expectation_failed(message: String) -> Self {
        Self::ExpectationFailed {
            message,
            previous: None,
        }
    }
}

impl fmt::Display for AssertionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message())
    }
}

impl std::error::Error for AssertionError {}

/// `Assert::fail($message)`.
///
/// # Errors
///
/// Always: the `AssertionFailedError`.
pub fn fail<T>(message: impl Into<String>) -> Result<T, AssertionError> {
    Err(AssertionError::Failed(message.into()))
}

/// What PHPUnit prints of a value it describes.
pub trait Exported {
    /// `$exporter->export($value)`.
    fn export(&self) -> String;
}

/// `Class Object (\n    text\n)`.
fn object(class: &str, text: &str) -> String {
    format!("{class} Object (\n    {text}\n)")
}

impl Exported for Response {
    fn export(&self) -> String {
        object(
            "Symfony\\Component\\HttpFoundation\\Response",
            &self.to_php_string().to_string_lossy(),
        )
    }
}

impl Exported for Request {
    fn export(&self) -> String {
        object("Symfony\\Component\\HttpFoundation\\Request", "...")
    }
}

impl Exported for Crawler {
    fn export(&self) -> String {
        object(
            "Symfony\\Component\\DomCrawler\\Crawler",
            &format!("{} node(s)", self.count()),
        )
    }
}

impl Exported for dyn Browser + '_ {
    fn export(&self) -> String {
        object("Symfony\\Component\\BrowserKit\\AbstractBrowser", "...")
    }
}

/// `Value` as PHPUnit's exporter prints a scalar: strings quoted with `'`
/// (`\` and `'` escaped), `null`, `true`, `false`, numbers.
#[must_use]
pub fn export_value(value: &Value) -> String {
    match value {
        Value::Null => "null".to_owned(),
        Value::Bool(b) => if *b { "true" } else { "false" }.to_owned(),
        Value::String(s) => {
            let text = s.to_string_lossy();
            format!("'{}'", text.replace('\\', "\\\\").replace('\'', "\\'"))
        }
        Value::Array(_) => "Array (...)".to_owned(),
        Value::Object(o) => object(o.class(), "..."),
        other => other
            .to_php_string()
            .map_or_else(String::new, |s| s.to_string_lossy().into_owned()),
    }
}

/// PHPUnit's `Constraint`, on a `S`.
pub trait Constraint<S: ?Sized + Exported> {
    /// `toString()`.
    fn to_string(&mut self) -> String;

    /// `matches($other)`.
    ///
    /// # Errors
    ///
    /// What the value's methods throw.
    fn matches(&mut self, other: &mut S) -> Result<bool, AssertionError>;

    /// `failureDescription($other)`: PHPUnit's is the exported value and
    /// `toString()`.
    ///
    /// # Errors
    ///
    /// What the value's methods throw.
    fn failure_description(&mut self, other: &mut S) -> Result<String, AssertionError> {
        Ok(format!("{} {}", other.export(), self.to_string()))
    }

    /// `additionalFailureDescription($other)`.
    fn additional_failure_description(&mut self, other: &mut S) -> String {
        let _ = other;
        String::new()
    }

    /// The number of operands of an operator (`count()` of
    /// `BinaryOperator`); 0 for a constraint that is not an operator.
    fn arity(&self) -> usize {
        0
    }

    /// `evaluate($other, $description, $returnResult)`.
    ///
    /// # Errors
    ///
    /// The `ExpectationFailedException` (without `return_result`), or what
    /// the value's methods throw.
    fn evaluate(
        &mut self,
        other: &mut S,
        description: &str,
        return_result: bool,
    ) -> Result<bool, AssertionError> {
        let success = self.matches(other)?;
        if return_result || success {
            return Ok(success);
        }
        let mut message = format!(
            "Failed asserting that {}.",
            self.failure_description(other)?
        );
        let additional = self.additional_failure_description(other);
        if !additional.is_empty() {
            message.push('\n');
            message.push_str(&additional);
        }
        if !description.is_empty() {
            message = format!("{description}\n{message}");
        }
        Err(AssertionError::expectation_failed(message))
    }
}

/// `Assert::assertThat($value, $constraint, $message)`.
///
/// # Errors
///
/// The constraint fails, or `matches()` threw.
pub fn assert_that<S: ?Sized + Exported>(
    value: &mut S,
    constraint: &mut dyn Constraint<S>,
    message: &str,
) -> Result<(), AssertionError> {
    constraint.evaluate(value, message, false).map(|_| ())
}

/// An http-foundation constraint.
pub struct HttpFoundation<C>(pub C);

impl<S: Exported, C: HttpFoundationConstraintTrait<S>> Constraint<S> for HttpFoundation<C> {
    fn to_string(&mut self) -> String {
        self.0.to_string()
    }

    fn matches(&mut self, other: &mut S) -> Result<bool, AssertionError> {
        self.0
            .matches(other)
            .map_err(|e| AssertionError::Thrown(Box::new(e)))
    }

    fn failure_description(&mut self, other: &mut S) -> Result<String, AssertionError> {
        Ok(self.0.failure_description(other))
    }

    fn additional_failure_description(&mut self, other: &mut S) -> String {
        self.0.additional_failure_description(other)
    }
}

/// A browser-kit constraint.
pub struct BrowserKit<C>(pub C);

impl<C: BrowserKitConstraintTrait> Constraint<dyn Browser> for BrowserKit<C> {
    fn to_string(&mut self) -> String {
        self.0.to_string()
    }

    fn matches(&mut self, other: &mut (dyn Browser + 'static)) -> Result<bool, AssertionError> {
        Ok(self.0.matches(other))
    }

    fn failure_description(
        &mut self,
        _other: &mut (dyn Browser + 'static),
    ) -> Result<String, AssertionError> {
        Ok(self.0.failure_description())
    }
}

/// A dom-crawler constraint.
pub struct DomCrawler<C>(pub C);

impl<C: DomCrawlerConstraintTrait> Constraint<Crawler> for DomCrawler<C> {
    fn to_string(&mut self) -> String {
        self.0.to_string()
    }

    fn matches(&mut self, other: &mut Crawler) -> Result<bool, AssertionError> {
        self.0
            .matches(other)
            .map_err(|e| AssertionError::Thrown(Box::new(e)))
    }

    fn failure_description(&mut self, other: &mut Crawler) -> Result<String, AssertionError> {
        self.0
            .failure_description(other)
            .map_err(|e| AssertionError::Thrown(Box::new(e)))
    }
}

/// `LogicalNot`.
pub struct LogicalNot<'c, S: ?Sized> {
    constraint: Box<dyn Constraint<S> + 'c>,
}

impl<'c, S: ?Sized + Exported> LogicalNot<'c, S> {
    /// `new LogicalNot($constraint)`.
    pub fn new(constraint: impl Constraint<S> + 'c) -> Self {
        Self {
            constraint: Box::new(constraint),
        }
    }

    /// `LogicalNot::negate($string)`: "has " becomes "does not have ", and
    /// so on, outside the quoted text when the string has a `'...'` part
    /// before a `"..."` one.
    #[must_use]
    pub fn negate(string: &str) -> String {
        match quoted_middle(string) {
            Some(middle) if !middle.is_empty() => {
                string.replace(middle, &replace_positives(middle))
            }
            Some(_) => string.to_owned(),
            None => replace_positives(string),
        }
    }
}

const POSITIVES: [(&str, &str); 10] = [
    ("contains ", "does not contain "),
    ("exists", "does not exist"),
    ("has ", "does not have "),
    ("is ", "is not "),
    ("are ", "are not "),
    ("matches ", "does not match "),
    ("starts with ", "starts not with "),
    ("ends with ", "ends not with "),
    ("reference ", "don't reference "),
    ("not not ", "not "),
];

/// `preg_replace($positives, $negatives, $string)`, each pattern
/// `/\bword/` in turn.
fn replace_positives(string: &str) -> String {
    let mut text = string.to_owned();
    for (positive, negative) in POSITIVES {
        let mut out = String::with_capacity(text.len());
        let mut rest = text.as_str();
        let mut previous: Option<char> = None;
        while let Some(at) = rest.find(positive) {
            let before = rest[..at].chars().next_back().or(previous);
            let boundary = before.is_none_or(|c| !(c.is_ascii_alphanumeric() || c == '_'));
            if boundary {
                out.push_str(&rest[..at]);
                out.push_str(negative);
            } else {
                out.push_str(&rest[..at + positive.len()]);
            }
            previous = positive.chars().next_back();
            rest = &rest[at + positive.len()..];
        }
        out.push_str(rest);
        text = out;
    }
    text
}

/// The second group of `/('[\w\W]*')([\w\W]*)("[\w\W]*")/` on `string`:
/// from after the last `'` with two `"` after it, to the `"` before the
/// last one.
fn quoted_middle(string: &str) -> Option<&str> {
    let first = string.find('\'')?;
    let quotes: Vec<usize> = string.match_indices('"').map(|(i, _)| i).collect();
    let [.., open, _close] = quotes[..] else {
        return None;
    };
    let end = string[first + 1..open].rfind('\'')? + first + 1;
    Some(&string[end + 1..open])
}

impl<S: ?Sized + Exported> Constraint<S> for LogicalNot<'_, S> {
    fn to_string(&mut self) -> String {
        let string = self.constraint.to_string();
        if self.constraint.arity() > 1 {
            return format!("not( {string} )");
        }
        Self::negate(&string)
    }

    fn matches(&mut self, other: &mut S) -> Result<bool, AssertionError> {
        Ok(!self.constraint.evaluate(other, "", true)?)
    }

    fn failure_description(&mut self, other: &mut S) -> Result<String, AssertionError> {
        let description = self.constraint.failure_description(other)?;
        if self.constraint.arity() > 0 {
            return Ok(format!("not( {description} )"));
        }
        Ok(Self::negate(&description))
    }

    fn arity(&self) -> usize {
        1
    }
}

/// `LogicalAnd`.
pub struct LogicalAnd<'c, S: ?Sized> {
    constraints: Vec<Box<dyn Constraint<S> + 'c>>,
}

impl<'c, S: ?Sized + Exported> LogicalAnd<'c, S> {
    /// `LogicalAnd::fromConstraints(...$constraints)`.
    #[must_use]
    pub fn from_constraints(constraints: Vec<Box<dyn Constraint<S> + 'c>>) -> Self {
        Self { constraints }
    }
}

impl<S: ?Sized + Exported> Constraint<S> for LogicalAnd<'_, S> {
    fn to_string(&mut self) -> String {
        if let [only] = &mut self.constraints[..] {
            return only.to_string();
        }
        let mut text = String::new();
        for (position, constraint) in self.constraints.iter_mut().enumerate() {
            if position > 0 {
                text.push_str(" and ");
            }
            let string = constraint.to_string();
            if constraint.arity() > 1 {
                let _ = write!(text, "( {string} )");
            } else {
                text.push_str(&string);
            }
        }
        text
    }

    fn matches(&mut self, other: &mut S) -> Result<bool, AssertionError> {
        for constraint in &mut self.constraints {
            if !constraint.evaluate(other, "", true)? {
                return Ok(false);
            }
        }
        Ok(!self.constraints.is_empty())
    }

    fn failure_description(&mut self, other: &mut S) -> Result<String, AssertionError> {
        if let [only] = &mut self.constraints[..] {
            return only.failure_description(other);
        }
        Ok(format!("{} {}", other.export(), self.to_string()))
    }

    fn additional_failure_description(&mut self, other: &mut S) -> String {
        if let [only] = &mut self.constraints[..] {
            return only.additional_failure_description(other);
        }
        String::new()
    }

    fn arity(&self) -> usize {
        if let [only] = &self.constraints[..] {
            return only.arity();
        }
        self.constraints.len()
    }
}

/// `assertSame($expected, $actual, $message)` for a string and a value.
///
/// # Errors
///
/// They are not identical.
pub fn assert_same_string(
    expected: &str,
    actual: &Value,
    message: &str,
) -> Result<(), AssertionError> {
    if Value::string(expected).identical(actual) {
        return Ok(());
    }
    let failure = if matches!(actual, Value::String(_)) {
        "Failed asserting that two strings are identical.".to_owned()
    } else {
        format!(
            "Failed asserting that {} is identical to {}.",
            export_value(actual),
            export_value(&Value::string(expected))
        )
    };
    Err(AssertionError::expectation_failed(prefixed(
        message, failure,
    )))
}

/// `assertArrayHasKey($key, $array, $message)`.
///
/// # Errors
///
/// The key is missing.
pub fn assert_array_has_key(
    key: &str,
    array: &PhpArray,
    message: &str,
) -> Result<(), AssertionError> {
    if array.contains_key(&php2rs_compatibility_tools::value::Key::from(key)) {
        return Ok(());
    }
    Err(AssertionError::expectation_failed(prefixed(
        message,
        format!(
            "Failed asserting that an array has the key {}.",
            export_value(&Value::string(key))
        ),
    )))
}

/// `assertArrayNotHasKey($key, $array, $message)`.
///
/// # Errors
///
/// The key is there.
pub fn assert_array_not_has_key(
    key: &str,
    array: &PhpArray,
    message: &str,
) -> Result<(), AssertionError> {
    if !array.contains_key(&php2rs_compatibility_tools::value::Key::from(key)) {
        return Ok(());
    }
    Err(AssertionError::expectation_failed(prefixed(
        message,
        format!(
            "Failed asserting that an array does not have the key {}.",
            export_value(&Value::string(key))
        ),
    )))
}

/// `assertNotEmpty($crawler, $message)` (a `\Countable`).
///
/// # Errors
///
/// The crawler is empty.
pub fn assert_not_empty(crawler: &Crawler, message: &str) -> Result<(), AssertionError> {
    if crawler.count() > 0 {
        return Ok(());
    }
    Err(AssertionError::expectation_failed(prefixed(
        message,
        format!(
            "Failed asserting that {} is not empty.",
            "a Symfony\\Component\\DomCrawler\\Crawler object"
        ),
    )))
}

/// `assertCount($count, $array, $message)` of an array of `actual`
/// elements.
///
/// # Errors
///
/// The array has another number of elements.
pub fn assert_count(count: usize, actual: usize, message: &str) -> Result<(), AssertionError> {
    if actual == count {
        return Ok(());
    }
    Err(AssertionError::expectation_failed(prefixed(
        message,
        format!("Failed asserting that actual size {actual} matches expected size {count}."),
    )))
}

/// The failure of `assertEmpty($array, $message)`.
pub(crate) fn not_empty_array(message: &str) -> AssertionError {
    AssertionError::expectation_failed(prefixed(
        message,
        "Failed asserting that an array is empty.".to_owned(),
    ))
}

/// The failure of `assertNotEmpty($array, $message)`.
pub(crate) fn empty_array(message: &str) -> AssertionError {
    AssertionError::expectation_failed(prefixed(
        message,
        "Failed asserting that an array is not empty.".to_owned(),
    ))
}

/// The assertion's message, on its own line before the failure.
fn prefixed(message: &str, failure: String) -> String {
    if message.is_empty() {
        failure
    } else {
        format!("{message}\n{failure}")
    }
}
