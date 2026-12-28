//! Port of AbstractDescriptorTestCase.php: the three describe tests, run
//! by `TextDescriptorTest` and `JsonDescriptorTest`, and their type
//! fixtures.
//!
//! The expected descriptions are upstream's `Tests/Fixtures/Descriptor`
//! files, read from the fetched upstream tree. The test closures carry
//! their PHP declarations (this file's lines), as `debug:form` dumps them.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Tests/Console/Descriptor/AbstractDescriptorTestCase.php

use std::any::Any;
use std::path::PathBuf;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_form::console::descriptor::{
    Describable, DescribeOptions, DescriptorInterface,
};
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::types::{ChoiceType, FormType};
use php2rs_rustfony_form::extension::csrf::types::FormTypeCsrfExtension;
use php2rs_rustfony_form::form_type_extension_interface::FormTypeExtensionInterface;
use php2rs_rustfony_form::form_type_interface::{FormTypeInterface, FormTypeRef};
use php2rs_rustfony_form::php::{OPTIONS, closure_declaration};
use php2rs_rustfony_form::resolved_form_type::ResolvedFormType;
use php2rs_rustfony_form::resolved_form_type_interface::ResolvedFormTypeRef;
use symfony_console::env::putenv;
use symfony_console::input::input::Input;
use symfony_console::output::output::BufferedOutput;
use symfony_console::style::symfony_style::SymfonyStyle;
use symfony_options_resolver::{
    DEFAULT_DEPRECATION_MESSAGE, DefaultValue, NestedClosure, OptionClosure, OptionsResolver,
};
use symfony_security_csrf::values::token_manager_value;
use symfony_security_csrf::{CsrfTokenManager, Namespace};

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// The namespace of the fixtures.
const NAMESPACE: &str = "Symfony\\Component\\Form\\Tests\\Console\\Descriptor\\";

/// This file, as the closures' declarations name it.
const FILE: &str = "Tests/Console/Descriptor/AbstractDescriptorTestCase.php";

/// An options resolver error, as a form error.
pub fn resolver_error(error: &symfony_options_resolver::exception::Error) -> Error {
    Error::php(php2rs_compatibility_tools::value::Thrown::new(
        error.class().name(),
        error.message().clone(),
        0,
    ))
}

/// `FooType`.
#[derive(Debug, Default, Clone, Copy)]
pub struct FooType;

impl FormTypeInterface for FooType {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Form\\Tests\\Console\\Descriptor\\FooType"
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        (|| {
            resolver.set_required("foo")?;
            resolver.set_defined("bar")?;
            resolver.set_deprecated("bar", "vendor/package", "1.1", DEFAULT_DEPRECATION_MESSAGE)?;
            resolver.set_default(
                "empty_data",
                DefaultValue::lazy_with_previous(|options, _value| {
                    let foo_value = options.offset_get("foo")?;

                    Ok(
                        php2rs_rustfony_form::callable::Callable::new(move |arguments| {
                            let compound = arguments
                                .first()
                                .and_then(php2rs_rustfony_form::form_interface::form_of)
                                .is_some_and(|form| form.get_config().get_compound());
                            Ok(if compound {
                                Value::Array(PhpArray::list([foo_value.clone()]))
                            } else {
                                foo_value.clone()
                            })
                        })
                        .to_value(),
                    )
                })
                .declared(closure_declaration(
                    self.class(),
                    FILE,
                    (181, 185),
                    &[(OPTIONS, "options"), ("", "value")],
                )),
            )?;
            resolver.set_allowed_types("foo", "string")?;
            resolver.set_allowed_values(
                "foo",
                PhpArray::list([Value::from("bar"), Value::from("baz")]),
            )?;
            resolver.set_normalizer(
                "foo",
                OptionClosure::new(|_options, value| {
                    php2rs_compatibility_tools::value::ops::to_string(&value)
                        .map(Value::String)
                        .map_err(|thrown| {
                            symfony_options_resolver::exception::Error::other(
                                thrown.class,
                                thrown.message,
                            )
                        })
                })
                .declared(closure_declaration(
                    self.class(),
                    FILE,
                    (188, 188),
                    &[(OPTIONS, "options"), ("", "value")],
                )),
            )?;
            resolver.set_options(
                "baz",
                NestedClosure::new(|nested, _parent| {
                    nested.set_required("foo")?;
                    nested
                        .set_defaults([("foo", Value::Bool(true)), ("bar", Value::Bool(true))])?;
                    Ok(())
                }),
            )?;
            Ok(())
        })()
        .map_err(|e| resolver_error(&e))
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// `ExtendedParentType`.
#[derive(Debug, Default, Clone, Copy)]
pub struct ExtendedParentType;

impl FormTypeInterface for ExtendedParentType {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Form\\Tests\\Console\\Descriptor\\ExtendedParentType"
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        resolver
            .set_defined("parent_option")
            .map(drop)
            .map_err(|e| resolver_error(&e))
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// `ExtendedChildType`.
#[derive(Debug, Default, Clone, Copy)]
pub struct ExtendedChildType;

impl FormTypeInterface for ExtendedChildType {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Form\\Tests\\Console\\Descriptor\\ExtendedChildType"
    }

    fn get_parent(&self) -> Option<String> {
        Some(ExtendedParentType.class().to_owned())
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        resolver
            .set_defined("child_option")
            .map(drop)
            .map_err(|e| resolver_error(&e))
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// `NormalizedOptionChildType`.
#[derive(Debug, Default, Clone, Copy)]
pub struct NormalizedOptionChildType;

impl FormTypeInterface for NormalizedOptionChildType {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Form\\Tests\\Console\\Descriptor\\NormalizedOptionChildType"
    }

    fn get_parent(&self) -> Option<String> {
        Some(ExtendedParentType.class().to_owned())
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        resolver
            .set_normalizer(
                "parent_option",
                OptionClosure::new(|_options, value| Ok(value)),
            )
            .and_then(|resolver| resolver.set_default("parent_option", "foo"))
            .map(drop)
            .map_err(|e| resolver_error(&e))
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// `SharedTypeExtension`.
#[derive(Debug, Default, Clone, Copy)]
pub struct SharedTypeExtension;

impl FormTypeExtensionInterface for SharedTypeExtension {
    fn get_extended_types(&self) -> Vec<String> {
        vec![
            ExtendedParentType.class().to_owned(),
            ExtendedChildType.class().to_owned(),
        ]
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        resolver
            .set_defined("shared_extension_option")
            .map(drop)
            .map_err(|e| resolver_error(&e))
    }

    fn class(&self) -> &'static str {
        "Symfony\\Component\\Form\\Tests\\Console\\Descriptor\\SharedTypeExtension"
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// The format a descriptor test checks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Txt,
    Json,
}

impl Format {
    fn extension(self) -> &'static str {
        match self {
            Self::Txt => "txt",
            Self::Json => "json",
        }
    }
}

/// `setUp()`/`tearDown()`: `COLUMNS=120` while the test runs.
struct Columns;

impl Columns {
    fn set() -> Self {
        putenv("COLUMNS", Some(&(119 + 1).to_string()));
        Self
    }
}

impl Drop for Columns {
    fn drop(&mut self) {
        putenv("COLUMNS", None);
    }
}

/// The object a data set describes.
enum Object {
    Defaults,
    Type(ResolvedFormTypeRef),
    Resolver(OptionsResolver),
}

/// One data set: the object, the options and the fixture name.
type DataSet = (Object, DescribeOptions, &'static str);

fn strings(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| (*s).to_owned()).collect()
}

/// `new ResolvedFormType($type, $extensions, $parent)`.
fn resolved(
    inner_type: FormTypeRef,
    type_extensions: Vec<Arc<dyn FormTypeExtensionInterface>>,
    parent: Option<ResolvedFormTypeRef>,
) -> ResolvedFormTypeRef {
    ResolvedFormType::new(inner_type, type_extensions, parent)
}

/// `getDescribeDefaultsTestData()`.
fn get_describe_defaults_test_data() -> Vec<DataSet> {
    let mut options = DescribeOptions {
        core_types: strings(&["Symfony\\Component\\Form\\Extension\\Core\\Type\\FormType"]),
        service_types: strings(&["Symfony\\Bridge\\Doctrine\\Form\\Type\\EntityType"]),
        extensions: strings(&[
            "Symfony\\Component\\Form\\Extension\\Csrf\\Type\\FormTypeCsrfExtension",
        ]),
        guessers: strings(&[
            "Symfony\\Component\\Form\\Extension\\Validator\\ValidatorTypeGuesser",
        ]),
        show_deprecated: false,
        ..DescribeOptions::default()
    };
    let mut data = vec![(Object::Defaults, options.clone(), "defaults_1")];

    options.core_types = Vec::new();
    options.service_types = vec![format!("{NAMESPACE}FooType")];
    options.show_deprecated = true;
    data.push((Object::Defaults, options, "types_with_deprecated_options"));
    data
}

/// `getDescribeResolvedFormTypeTestData()`.
fn get_describe_resolved_form_type_test_data() -> Vec<DataSet> {
    let token_manager = Arc::new(CsrfTokenManager::new(
        None,
        None,
        Namespace::String(String::new()),
    ));
    let type_extensions: Vec<Arc<dyn FormTypeExtensionInterface>> = vec![Arc::new(
        FormTypeCsrfExtension::new(token_manager_value(token_manager)),
    )];
    let parent = resolved(Arc::new(FormType::default()), type_extensions, None);
    let hidden = |show_deprecated| DescribeOptions {
        show_deprecated,
        ..DescribeOptions::default()
    };

    let shared_extension: Arc<dyn FormTypeExtensionInterface> = Arc::new(SharedTypeExtension);
    let extended_parent = resolved(
        Arc::new(ExtendedParentType),
        vec![Arc::clone(&shared_extension)],
        None,
    );

    vec![
        (
            Object::Type(resolved(
                Arc::new(ChoiceType::default()),
                Vec::new(),
                Some(Arc::clone(&parent)),
            )),
            hidden(false),
            "resolved_form_type_1",
        ),
        (
            Object::Type(resolved(Arc::new(FormType::default()), Vec::new(), None)),
            hidden(false),
            "resolved_form_type_2",
        ),
        (
            Object::Type(resolved(Arc::new(FooType), Vec::new(), Some(parent))),
            hidden(true),
            "deprecated_options_of_type",
        ),
        (
            Object::Type(resolved(
                Arc::new(ExtendedChildType),
                vec![shared_extension],
                Some(extended_parent),
            )),
            hidden(false),
            "resolved_form_type_with_shared_type_extension",
        ),
        (
            Object::Type(resolved(
                Arc::new(NormalizedOptionChildType),
                Vec::new(),
                Some(resolved(Arc::new(ExtendedParentType), Vec::new(), None)),
            )),
            hidden(false),
            "resolved_form_type_with_normalized_overridden_option",
        ),
    ]
}

/// `getDescribeOptionTestData()`.
fn get_describe_option_test_data() -> Result<Vec<DataSet>, Error> {
    let parent = resolved(Arc::new(FormType::default()), Vec::new(), None);
    let mut options = DescribeOptions::default();
    let mut data = Vec::new();

    let resolved_type = resolved(
        Arc::new(ChoiceType::default()),
        Vec::new(),
        Some(Arc::clone(&parent)),
    );
    options.type_ = Some(resolved_type.get_inner_type());
    options.option = Some("choice_translation_domain".to_owned());
    data.push((
        Object::Resolver(resolved_type.get_options_resolver()?),
        options.clone(),
        "default_option_with_normalizer",
    ));

    let resolved_type = resolved(Arc::new(FooType), Vec::new(), Some(Arc::clone(&parent)));
    options.type_ = Some(resolved_type.get_inner_type());
    options.option = Some("foo".to_owned());
    data.push((
        Object::Resolver(resolved_type.get_options_resolver()?),
        options.clone(),
        "required_option_with_allowed_values",
    ));

    options.option = Some("empty_data".to_owned());
    data.push((
        Object::Resolver(resolved_type.get_options_resolver()?),
        options.clone(),
        "overridden_option_with_default_closures",
    ));

    let resolved_type = resolved(Arc::new(FooType), Vec::new(), Some(Arc::clone(&parent)));
    options.type_ = Some(resolved_type.get_inner_type());
    options.option = Some("bar".to_owned());
    options.show_deprecated = true;
    data.push((
        Object::Resolver(resolved_type.get_options_resolver()?),
        options.clone(),
        "deprecated_option",
    ));

    let resolved_type = resolved(Arc::new(FooType), Vec::new(), Some(parent));
    options.type_ = Some(resolved_type.get_inner_type());
    options.option = Some("baz".to_owned());
    data.push((
        Object::Resolver(resolved_type.get_options_resolver()?),
        options,
        "nested_option",
    ));

    Ok(data)
}

/// The description of the type `resolved_type`, undecorated.
pub fn describe_type(
    descriptor: &mut dyn DescriptorInterface,
    resolved_type: ResolvedFormTypeRef,
) -> Result<String, Box<dyn std::error::Error>> {
    let options = DescribeOptions::default();
    describe(descriptor, &Object::Type(resolved_type), &options, false)
}

/// The description of `option` of `resolver`, for a type without options.
pub fn describe_option(
    descriptor: &mut dyn DescriptorInterface,
    resolver: OptionsResolver,
    option: &str,
    decorated: bool,
) -> Result<String, Box<dyn std::error::Error>> {
    let options = DescribeOptions {
        type_: Some(Arc::new(ExtendedParentType)),
        option: Some(option.to_owned()),
        ..DescribeOptions::default()
    };
    describe(descriptor, &Object::Resolver(resolver), &options, decorated)
}

/// `getObjectDescription($object, $options)`: undecorated.
fn get_object_description(
    descriptor: &mut dyn DescriptorInterface,
    object: &Object,
    options: &DescribeOptions,
) -> Result<String, Box<dyn std::error::Error>> {
    describe(descriptor, object, options, false)
}

fn describe(
    descriptor: &mut dyn DescriptorInterface,
    object: &Object,
    options: &DescribeOptions,
    decorated: bool,
) -> Result<String, Box<dyn std::error::Error>> {
    let mut output = BufferedOutput::new(None, decorated, None);
    let input = Input::array(PhpArray::new(), None)?;
    {
        let mut io = SymfonyStyle::new(&input, &mut output)?;
        let object = match object {
            Object::Defaults => Describable::Defaults,
            Object::Type(type_) => Describable::ResolvedFormType(&**type_),
            Object::Resolver(resolver) => Describable::OptionsResolver(resolver),
        };
        descriptor.describe(&mut io, object, options)?;
    }
    Ok(output.fetch())
}

/// The fixture directory, `None` (with a note) when upstream is not
/// fetched.
fn fixtures_dir() -> Option<PathBuf> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../upstream/symfony/form/Tests/Fixtures/Descriptor");
    if dir.is_dir() {
        Some(dir)
    } else {
        eprintln!("skipped: upstream/ is not fetched (scripts/fetch-upstream.sh)");
        None
    }
}

/// `json_encode(json_decode($json), \JSON_PRETTY_PRINT)`.
fn normalize_json(json: &str) -> Result<String, Box<dyn std::error::Error>> {
    let value =
        php2rs_compatibility_tools::value::json::decode_object(json.as_bytes(), 512, false)?;
    Ok(php2rs_compatibility_tools::value::json::encode(
        &value,
        php2rs_compatibility_tools::value::json::JSON_PRETTY_PRINT,
        512,
    )
    .map_err(|_| "json_encode() failed")?
    .json
    .unwrap_or_default())
}

/// `assertStringMatchesFormat()`: `%s` is one or more characters other
/// than a line end, `%A` any characters, `%w` any whitespace and `%e` the
/// directory separator (`/` in the paths the ported code shows, on Windows
/// too).
pub fn string_matches_format(format: &str, string: &str) -> bool {
    fn matches(format: &[u8], s: &[u8]) -> bool {
        match format {
            [] => s.is_empty(),
            [b'%', b's', rest @ ..] => (1..=s.len())
                .take_while(|&n| !matches!(s[n - 1], b'\n' | b'\r'))
                .any(|n| matches(rest, &s[n..])),
            [b'%', b'A', rest @ ..] => (0..=s.len()).any(|n| matches(rest, &s[n..])),
            [b'%', b'w', rest @ ..] => (0..=s.len())
                .take_while(|&n| n == 0 || s[n - 1].is_ascii_whitespace())
                .any(|n| matches(rest, &s[n..])),
            [b'%', b'e', rest @ ..] => {
                s.first()
                    .is_some_and(|&c| php2rs_compatibility_tools::value::path::is_separator(c))
                    && matches(rest, &s[1..])
            }
            [c, rest @ ..] => s.first() == Some(c) && matches(rest, &s[1..]),
        }
    }
    matches(format.as_bytes(), string.as_bytes())
}

/// Runs one describe test over its data sets: `matches_format` is
/// `assertStringMatchesFormat()` for the text format (else
/// `assertEquals()` of the trimmed texts).
fn run(
    descriptor: &mut dyn DescriptorInterface,
    format: Format,
    data: Vec<DataSet>,
    matches_format: bool,
) -> TestResult {
    let _columns = Columns::set();
    let Some(dir) = fixtures_dir() else {
        return Ok(());
    };
    for (object, options, fixture_name) in data {
        let described_object = get_object_description(descriptor, &object, &options)?;
        let expected_description =
            std::fs::read_to_string(dir.join(format!("{fixture_name}.{}", format.extension())))?;

        match format {
            Format::Json => assert_eq!(
                normalize_json(&expected_description)?,
                normalize_json(&described_object)?,
                "{fixture_name}"
            ),
            Format::Txt if matches_format => assert!(
                string_matches_format(expected_description.trim(), described_object.trim()),
                "{fixture_name}: {described_object:?} does not match format {expected_description:?}"
            ),
            Format::Txt => assert_eq!(
                expected_description.trim(),
                described_object.trim(),
                "{fixture_name}"
            ),
        }
    }
    Ok(())
}

/// `testDescribeDefaults()`.
pub fn test_describe_defaults(
    descriptor: &mut dyn DescriptorInterface,
    format: Format,
) -> TestResult {
    run(descriptor, format, get_describe_defaults_test_data(), false)
}

/// `testDescribeResolvedFormType()`.
pub fn test_describe_resolved_form_type(
    descriptor: &mut dyn DescriptorInterface,
    format: Format,
) -> TestResult {
    run(
        descriptor,
        format,
        get_describe_resolved_form_type_test_data(),
        false,
    )
}

/// `testDescribeOption()`.
pub fn test_describe_option(
    descriptor: &mut dyn DescriptorInterface,
    format: Format,
) -> TestResult {
    run(descriptor, format, get_describe_option_test_data()?, true)
}
