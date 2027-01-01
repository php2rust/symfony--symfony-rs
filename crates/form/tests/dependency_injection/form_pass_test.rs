//! Port of Symfony\Component\Form\Tests\DependencyInjection\FormPassTest.php.
//!
//! The type extension classes of the test file are declared in the
//! container's class registry, with the value their static
//! `getExtendedTypes()` returns. `assertEquals()` on definitions and
//! arguments compares their classes, tags and arguments (`==`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Tests/DependencyInjection/FormPassTest.php

#![allow(
    clippy::expect_used,
    reason = "test helpers; a panic is a test failure"
)]

use std::sync::Arc;

use php2rs_compatibility_tools::value::compare::loose_equals;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_form::data_class_type;
use php2rs_rustfony_form::dependency_injection::FormPass;
use php2rs_rustfony_form::extension::core::types::textarea_type;
use symfony_dependency_injection::argument::{IteratorArgument, ServiceClosureArgument};
use symfony_dependency_injection::class_metadata::{
    ClassMetadata, ClassRegistry, MethodMetadata, ParameterMetadata,
};
use symfony_dependency_injection::compiler::{CompilerPassInterface, Pass, PassType};
use symfony_dependency_injection::{ContainerBuilder, Definition, Reference};

use crate::common::assert_same;
use crate::fixtures::as_form_type::{
    self, ADDRESS_TRAIT, ADMIN_DATA, BAD_FIELD_TYPE, CAR_DATA, CONTACT_DATA, DATA_CLASS_OPTION,
    DUPLICATE_FIELD, DUPLICATE_PARENT_FIELD, KEYNOTE_SPEAKER_DATA, NAME_PATH_CONFLICT,
    OBJECT_OPTION, PARENT_WITH_PUBLIC_FIELD, PERSON_DATA, SPEAKER_DATA, USER_DATA, VEHICLE_DATA,
};

const CLASS: &str = "Symfony\\Component\\Form\\Tests\\DependencyInjection\\FormPassTest";
const NAMESPACE: &str = "Symfony\\Component\\Form\\Tests\\DependencyInjection";
const DI_EXTENSION: &str =
    "Symfony\\Component\\Form\\Extension\\DependencyInjection\\DependencyInjectionExtension";
const SERVICE_LOCATOR: &str = "Symfony\\Component\\DependencyInjection\\ServiceLocator";
const DEBUG_COMMAND: &str = "Symfony\\Component\\Form\\Command\\DebugCommand";
const FORM_REGISTRY: &str = "Symfony\\Component\\Form\\FormRegistry";
const CSRF_EXTENSION: &str =
    "Symfony\\Component\\Form\\Extension\\Csrf\\Type\\FormTypeCsrfExtension";
const FORM_TYPE: &str = "Symfony\\Component\\Form\\Extension\\Core\\Type\\FormType";

fn type1_type_extension() -> String {
    format!("{NAMESPACE}\\Type1TypeExtension")
}

fn type2_type_extension() -> String {
    format!("{NAMESPACE}\\Type2TypeExtension")
}

fn type1_type2_type_extension() -> String {
    format!("{NAMESPACE}\\Type1Type2TypeExtension")
}

fn without_extended_types_type_extension() -> String {
    format!("{NAMESPACE}\\WithoutExtendedTypesTypeExtension")
}

/// A type extension class whose `getExtendedTypes()` returns `types`.
fn type_extension(class: &str, types: &[&str]) -> ClassMetadata {
    ClassMetadata::class(class)
        .with_parent("Symfony\\Component\\Form\\AbstractTypeExtension")
        .with_method(
            MethodMetadata::public("getExtendedTypes")
                .with_static(true)
                .with_return_type("iterable")
                .with_returns(Value::Array(PhpArray::list(
                    types.iter().map(|t| Value::from(*t)),
                ))),
        )
}

/// The classes of the test file.
fn registry() -> Arc<ClassRegistry> {
    let mut registry = ClassRegistry::new();
    registry.add_class(ClassMetadata::class("stdClass"));
    registry.add_class(
        ClassMetadata::class("Symfony\\Component\\Form\\AbstractTypeExtension").with_abstract(true),
    );
    registry.add_class(type_extension(&type1_type_extension(), &["type1"]));
    registry.add_class(type_extension(&type2_type_extension(), &["type2"]));
    registry.add_class(type_extension(
        &type1_type2_type_extension(),
        &["type1", "type2"],
    ));
    registry.add_class(type_extension(
        &without_extended_types_type_extension(),
        &[],
    ));
    let parameters = [
        "formRegistry",
        "namespaces",
        "types",
        "extensions",
        "guessers",
        "fileLinkFormatter",
        "dataClassTypes",
    ];
    registry.add_class(
        ClassMetadata::class(DEBUG_COMMAND).with_method(
            MethodMetadata::public("__construct").with_parameters(
                parameters
                    .map(|name| ParameterMetadata::new(name, None))
                    .to_vec(),
            ),
        ),
    );
    as_form_type::reflect(&mut registry);
    Arc::new(registry)
}

/// `createExtensionDefinition()`.
fn create_extension_definition() -> Definition {
    let definition = Definition::new(Some(DI_EXTENSION), PhpArray::new());
    definition.set_public(true);
    definition.set_arguments(PhpArray::list([
        Value::Array(PhpArray::new()),
        Value::Array(PhpArray::new()),
        Value::from(IteratorArgument::new(PhpArray::new())),
    ]));
    definition
}

/// `new ContainerBuilder()`, with the test file's classes.
fn new_container() -> ContainerBuilder {
    let mut container = ContainerBuilder::new();
    container.set_class_registry(registry());
    container
}

/// `createContainerBuilder()`.
fn create_container_builder() -> ContainerBuilder {
    let mut container = new_container();
    if let Err(error) =
        container.add_compiler_pass(Pass::new(FormPass::new()), PassType::BeforeOptimization, 0)
    {
        panic!("addCompilerPass: {error:?}");
    }
    container
}

fn reference(id: &str) -> Value {
    Value::from(Reference::new(id))
}

/// `new IteratorArgument([new Reference($id), ...])`.
fn iterator(ids: &[&str]) -> Value {
    Value::from(IteratorArgument::new(PhpArray::list(
        ids.iter().map(|id| reference(id)),
    )))
}

/// `assertEquals($expected, $actual)` for arguments.
fn assert_equals(expected: &Value, actual: &Value) {
    assert!(
        loose_equals(expected, actual),
        "assertEquals: expected {expected:?}, got {actual:?}"
    );
}

/// `assertEquals($expectedDefinition, $actual)`.
fn assert_definition_equals(expected: &Definition, actual: &Definition) {
    assert_eq!(expected.class(), actual.class());
    assert_equals(&Value::Array(expected.tags()), &Value::Array(actual.tags()));
    assert_equals(
        &Value::Array(expected.arguments()),
        &Value::Array(actual.arguments()),
    );
}

fn argument(container: &ContainerBuilder, id: &str, index: i64) -> Value {
    match container
        .get_definition(id)
        .and_then(|definition| definition.argument(index))
    {
        Ok(argument) => argument,
        Err(error) => panic!("getArgument: {error:?}"),
    }
}

#[test]
fn testDoNothingIfFormExtensionNotLoaded() {
    let mut container = create_container_builder();

    container.compile(false).expect("compile");

    assert!(!container.has_definition("form.extension"));
}

#[test]
fn testDoNothingIfDebugCommandNotLoaded() {
    let mut container = create_container_builder();

    container.compile(false).expect("compile");

    assert!(!container.has_definition("console.command.form_debug"));
}

#[test]
fn testAddTaggedTypes() {
    let mut container = create_container_builder();

    container
        .set_definition("form.extension", create_extension_definition())
        .expect("setDefinition");
    container
        .register("my.type1", Some(&format!("{CLASS}_Type1")))
        .expect("register")
        .add_tag("form.type", PhpArray::new())
        .set_public(true);
    container
        .register("my.type2", Some(&format!("{CLASS}_Type2")))
        .expect("register")
        .add_tag("form.type", PhpArray::new())
        .set_public(true);

    container.compile(false).expect("compile");

    let locator = argument(&container, "form.extension", 0);
    let locator = Definition::from_value(&locator).expect("a Definition");
    assert!(locator.is_private());
    let expected = Definition::new(
        Some(SERVICE_LOCATOR),
        PhpArray::list([Value::Array(php_array![
            format!("{CLASS}_Type1") => ServiceClosureArgument::new(reference("my.type1")).to_value(),
            format!("{CLASS}_Type2") => ServiceClosureArgument::new(reference("my.type2")).to_value(),
        ])]),
    );
    expected.add_tag("container.service_locator", PhpArray::new());
    assert_definition_equals(&expected, &locator);
}

#[test]
fn testAddTaggedTypesToDebugCommand() {
    let mut container = create_container_builder();

    container
        .register("form.registry", Some(FORM_REGISTRY))
        .expect("register");
    let command_definition = Definition::new(
        Some(DEBUG_COMMAND),
        PhpArray::list([reference("form.registry")]),
    );
    command_definition.set_public(true);

    container
        .set_definition("form.extension", create_extension_definition())
        .expect("setDefinition");
    container
        .set_definition("console.command.form_debug", command_definition)
        .expect("setDefinition");
    container
        .register("my.type1", Some(&format!("{CLASS}_Type1")))
        .expect("register")
        .add_tag("form.type", PhpArray::new())
        .set_public(true);
    container
        .register("my.type2", Some(&format!("{CLASS}_Type2")))
        .expect("register")
        .add_tag("form.type", PhpArray::new())
        .set_public(true);

    container.compile(false).expect("compile");

    assert_equals(
        &Value::Array(PhpArray::list([
            Value::from("Symfony\\Component\\Form\\Extension\\Core\\Type"),
            Value::from(NAMESPACE),
        ])),
        &argument(&container, "console.command.form_debug", 1),
    );
}

/// `$container->register($class, $class)->addResourceTag('form.data_class')`.
fn register_data_class(container: &mut ContainerBuilder, class: &str) {
    container
        .register(class, Some(class))
        .expect("register")
        .add_resource_tag("form.data_class", PhpArray::new());
}

/// The abstract `VehicleData` service.
fn register_vehicle_data(container: &mut ContainerBuilder) {
    container
        .register(&format!(".abstract.{VEHICLE_DATA}"), Some(VEHICLE_DATA))
        .expect("register")
        .set_abstract(true)
        .add_resource_tag("form.data_class", PhpArray::new());
}

/// A container with `form.extension`.
fn container_with_extension() -> ContainerBuilder {
    let mut container = create_container_builder();
    container
        .set_definition("form.extension", create_extension_definition())
        .expect("setDefinition");
    container
}

/// `$container->getDefinition('.form.data_class_type.'.$class)`.
fn data_class_definition(container: &ContainerBuilder, class: &str) -> Definition {
    container
        .get_definition(&format!(".form.data_class_type.{class}"))
        .expect("getDefinition")
}

/// `[null, $options]`: a field with a guessed type.
fn guessed(options: PhpArray) -> PhpArray {
    list![Value::Null, options]
}

#[test]
fn testDataClassTypes() {
    let mut container = container_with_extension();
    register_data_class(&mut container, USER_DATA);
    register_data_class(&mut container, ADMIN_DATA);
    register_vehicle_data(&mut container);
    register_data_class(&mut container, CAR_DATA);

    container.compile(false).expect("compile");

    let user_type = data_class_definition(&container, USER_DATA);
    assert_eq!(Some(data_class_type::CLASS.to_owned()), user_type.class());
    assert_same(
        &list![
            USER_DATA,
            FORM_TYPE,
            "user_data",
            arr![
                "name" => guessed(PhpArray::new()),
                "bio" => list![textarea_type::CLASS, arr!["label" => "Bio"]],
                "publicName" => guessed(arr!["property_path" => "internalName"]),
            ],
            arr!["label" => "User"],
        ],
        &user_type.arguments(),
    );

    for (class, parent) in [
        (ADMIN_DATA, USER_DATA),
        (VEHICLE_DATA, FORM_TYPE),
        (CAR_DATA, VEHICLE_DATA),
    ] {
        let definition = data_class_definition(&container, class);
        assert_eq!(
            Value::from(parent),
            definition.argument(1_i64).expect("getArgument")
        );
    }
}

#[test]
fn testDataClassTypesReadTheFieldsOfParentClassesWithoutAsFormType() {
    let mut container = container_with_extension();
    register_data_class(&mut container, SPEAKER_DATA);
    register_data_class(&mut container, KEYNOTE_SPEAKER_DATA);

    container.compile(false).expect("compile");

    let plain = || guessed(PhpArray::new());
    assert_same(
        &list![
            SPEAKER_DATA,
            FORM_TYPE,
            "speaker_data",
            arr![
                "email" => plain(),
                "phoneNumber" => guessed(arr!["property_path" => "phone"]),
                "city" => plain(),
                "name" => plain(),
                "company" => guessed(arr!["label" => "Organization"]),
                "bio" => plain(),
            ],
            PhpArray::new(),
        ],
        &data_class_definition(&container, SPEAKER_DATA).arguments(),
    );
    assert_same(
        &list![
            KEYNOTE_SPEAKER_DATA,
            SPEAKER_DATA,
            "keynote_speaker_data",
            arr!["talk" => plain()],
            PhpArray::new(),
        ],
        &data_class_definition(&container, KEYNOTE_SPEAKER_DATA).arguments(),
    );
}

#[test]
fn testDataClassTypesTrackTheFilesOfTheClassesAndTraitsTheyRead() {
    let directory =
        std::env::temp_dir().join(format!("symfony-form-data-classes-{}", std::process::id()));
    std::fs::create_dir_all(&directory).expect("a directory");
    let mut classes = (*registry()).clone();
    let mut files = Vec::new();
    for class in [SPEAKER_DATA, PERSON_DATA, CONTACT_DATA, ADDRESS_TRAIT] {
        let name = class.rsplit('\\').next().unwrap_or(class);
        let file = directory.join(format!("{name}.php"));
        std::fs::write(&file, "").expect("a file");
        let file =
            php2rs_compatibility_tools::value::path::realpath(file.to_string_lossy().as_bytes());
        let file = String::from_utf8(file.expect("a path")).expect("UTF-8");
        let metadata = classes.class(class).expect("a class");
        classes.add_class((*metadata).clone().with_file(&file));
        files.push(file);
    }

    let mut container = container_with_extension();
    container.set_class_registry(Arc::new(classes));
    register_data_class(&mut container, SPEAKER_DATA);

    container.compile(false).expect("compile");

    let resources: Vec<String> = container
        .get_resources()
        .iter()
        .map(|resource| String::from_utf8_lossy(&resource.to_string()).into_owned())
        .collect();
    std::fs::remove_dir_all(&directory).expect("remove the directory");
    for file in files {
        assert!(resources.contains(&file), "{file} is not in {resources:?}");
    }
}

#[test]
fn testDataClassTypesListTheGuessedFieldsToTheTypeInfoCacheWarmer() {
    const CACHE_WARMER: &str = "form.type_guesser.type_info.cache_warmer";
    let mut container = container_with_extension();
    container
        .register(
            CACHE_WARMER,
            Some("Symfony\\Component\\Form\\CacheWarmer\\TypeInfoFormTypeGuesserCacheWarmer"),
        )
        .expect("register")
        .set_arguments(list![PhpArray::new(), "form_type_guesser.php"])
        .set_public(true);
    register_data_class(&mut container, USER_DATA);
    register_data_class(&mut container, ADMIN_DATA);
    register_vehicle_data(&mut container);
    register_data_class(&mut container, CAR_DATA);
    register_data_class(&mut container, SPEAKER_DATA);
    register_data_class(&mut container, KEYNOTE_SPEAKER_DATA);

    container.compile(false).expect("compile");

    let expected = arr![
        USER_DATA => list!["name", "internalName"],
        ADMIN_DATA => list!["role", "name", "internalName"],
        VEHICLE_DATA => list!["name"],
        CAR_DATA => list!["name"],
        SPEAKER_DATA => list!["email", "phone", "city", "name", "company", "bio"],
        KEYNOTE_SPEAKER_DATA =>
            list!["talk", "email", "phone", "city", "name", "company", "bio"],
    ];
    match argument(&container, CACHE_WARMER, 0) {
        Value::Array(fields) => assert_same(&expected, &fields),
        other => panic!("{other:?} is not an array"),
    }
}

#[test]
fn testDataClassTypesAreAddedToTheDebugCommand() {
    let mut container = container_with_extension();
    container
        .register("form.registry", Some(FORM_REGISTRY))
        .expect("register");
    let command = Definition::new(
        Some(DEBUG_COMMAND),
        PhpArray::list([reference("form.registry")]),
    );
    command.set_public(true);
    container
        .set_definition("console.command.form_debug", command)
        .expect("setDefinition");
    register_data_class(&mut container, USER_DATA);

    container.compile(false).expect("compile");

    let arguments = container
        .get_definition("console.command.form_debug")
        .expect("getDefinition")
        .arguments();
    let contains = |expected: PhpArray| {
        let expected = Value::Array(expected);
        arguments.values().any(|value| value.identical(&expected))
    };
    assert!(contains(list![USER_DATA]));
    assert!(contains(list![
        "Symfony\\Component\\Form\\Extension\\Core\\Type",
        "Symfony\\Component\\Form\\Tests\\Fixtures\\AsFormType",
    ]));
}

/// `invalidDataClassProvider()`.
fn invalid_data_class_provider() -> [(&'static str, String); 7] {
    [
        (
            "stdClass",
            "The class \"stdClass\" is tagged \"form.data_class\" but has no #[AsFormType] attribute.".to_owned(),
        ),
        (
            DATA_CLASS_OPTION,
            format!("The \"data_class\" option cannot be set on the #[AsFormType] attribute of class \"{DATA_CLASS_OPTION}\", the class itself is the data class."),
        ),
        (
            BAD_FIELD_TYPE,
            format!("The form type \"{NAMESPACE}\\NotAClass\" declared on the #[FormField] attribute of property \"{BAD_FIELD_TYPE}::$name\" does not exist."),
        ),
        (
            NAME_PATH_CONFLICT,
            format!("The \"name\" argument of the #[FormField] attribute of property \"{NAME_PATH_CONFLICT}::$name\" cannot be combined with the \"property_path\" option."),
        ),
        (
            DUPLICATE_FIELD,
            format!("Duplicate field \"email\" declared on the #[FormField] attribute of property \"{DUPLICATE_FIELD}::$contact\"."),
        ),
        (
            DUPLICATE_PARENT_FIELD,
            format!("Duplicate field \"email\" declared on the #[FormField] attribute of property \"{PARENT_WITH_PUBLIC_FIELD}::$email\"."),
        ),
        (
            OBJECT_OPTION,
            format!("The \"choice_filter\" option declared on the #[FormField] attribute of property \"{OBJECT_OPTION}::$name\" contains a value of type \"stdClass\"; only scalar, array, enum and service reference values can be compiled. Use a form type class or a type extension for dynamic options."),
        ),
    ]
}

#[test]
fn testInvalidDataClass() {
    for (class, message) in invalid_data_class_provider() {
        let mut container = container_with_extension();
        register_data_class(&mut container, class);

        let error = container.compile(false).expect_err("an exception");

        assert_eq!(
            "Symfony\\Component\\DependencyInjection\\Exception\\InvalidArgumentException",
            error.class()
        );
        assert_eq!(message, error.message());
    }
}

#[test]
fn testAddTaggedTypesToCsrfTypeExtension() {
    let mut container = create_container_builder();

    container
        .register("form.registry", Some(FORM_REGISTRY))
        .expect("register");
    container
        .register("form.type_extension.csrf", Some(CSRF_EXTENSION))
        .expect("register")
        .set_arguments(PhpArray::list([
            Value::Null,
            Value::Bool(true),
            Value::from("_token"),
            Value::Null,
            Value::from("validator.translation_domain"),
            Value::Null,
            Value::Array(PhpArray::new()),
            Value::Null,
        ]))
        .set_public(true);

    container
        .set_definition("form.extension", create_extension_definition())
        .expect("setDefinition");
    container
        .register("my.type1", Some(&format!("{CLASS}_Type1")))
        .expect("register")
        .add_tag("form.type", php_array!["csrf_token_id" => "the_token_id"]);
    container
        .register("my.type2", Some(&format!("{CLASS}_Type2")))
        .expect("register")
        .add_tag("form.type", PhpArray::new());

    container.compile(false).expect("compile");

    let mut expected = PhpArray::new();
    expected.insert(
        Key::from(format!("{CLASS}_Type1")),
        Value::from("the_token_id"),
    );
    assert!(Value::Array(expected).identical(&argument(&container, "form.type_extension.csrf", 7)));
}

/// One case of `addTaggedTypeExtensionsDataProvider()`: the services
/// (id, class, tag), the expected extensions, the parameters.
type ExtensionsCase = (
    Vec<(String, String, PhpArray)>,
    Vec<(&'static str, Vec<String>)>,
    Vec<(&'static str, String)>,
);

#[expect(clippy::too_many_lines, reason = "upstream's data provider")]
fn add_tagged_type_extensions_data_provider() -> Vec<ExtensionsCase> {
    let type1 = type1_type_extension();
    let type2 = type2_type_extension();
    let type1_type2 = type1_type2_type_extension();
    vec![
        (
            vec![
                (
                    type1.clone(),
                    type1.clone(),
                    php_array!["extended_type" => "type1"],
                ),
                (
                    type1_type2.clone(),
                    type1_type2.clone(),
                    php_array!["extended_type" => "type2"],
                ),
            ],
            vec![
                ("type1", vec![type1.clone()]),
                ("type2", vec![type1_type2.clone()]),
            ],
            vec![],
        ),
        (
            vec![
                (type1.clone(), type1.clone(), PhpArray::new()),
                (type1_type2.clone(), type1_type2.clone(), PhpArray::new()),
            ],
            vec![
                ("type1", vec![type1.clone(), type1_type2.clone()]),
                ("type2", vec![type1_type2]),
            ],
            vec![],
        ),
        (
            vec![
                (
                    "my.type_extension1".to_owned(),
                    type1.clone(),
                    php_array!["extended_type" => "type1", "priority" => 1],
                ),
                (
                    "my.type_extension2".to_owned(),
                    type1.clone(),
                    php_array!["extended_type" => "type1", "priority" => 2],
                ),
                (
                    "my.type_extension3".to_owned(),
                    type1.clone(),
                    php_array!["extended_type" => "type1", "priority" => -1],
                ),
                (
                    "my.type_extension4".to_owned(),
                    type2.clone(),
                    php_array!["extended_type" => "type2", "priority" => 2],
                ),
                (
                    "my.type_extension5".to_owned(),
                    type2.clone(),
                    php_array!["extended_type" => "type2", "priority" => 1],
                ),
                (
                    "my.type_extension6".to_owned(),
                    type2,
                    php_array!["extended_type" => "type2", "priority" => 1],
                ),
            ],
            vec![
                (
                    "type1",
                    vec![
                        "my.type_extension2".to_owned(),
                        "my.type_extension1".to_owned(),
                        "my.type_extension3".to_owned(),
                    ],
                ),
                (
                    "type2",
                    vec![
                        "my.type_extension4".to_owned(),
                        "my.type_extension5".to_owned(),
                        "my.type_extension6".to_owned(),
                    ],
                ),
            ],
            vec![],
        ),
        (
            vec![
                (
                    "my.type_extension1".to_owned(),
                    "%type1_extension_class%".to_owned(),
                    php_array!["extended_type" => "type1"],
                ),
                (
                    "my.type_extension2".to_owned(),
                    "%type1_extension_class%".to_owned(),
                    PhpArray::new(),
                ),
            ],
            vec![(
                "type1",
                vec![
                    "my.type_extension1".to_owned(),
                    "my.type_extension2".to_owned(),
                ],
            )],
            vec![("type1_extension_class", type1)],
        ),
    ]
}

#[test]
fn testAddTaggedTypeExtensions() {
    for (extensions, expected_registered_extensions, parameters) in
        add_tagged_type_extensions_data_provider()
    {
        let mut container = create_container_builder();

        for (name, value) in parameters {
            container.set_parameter(name, value).expect("setParameter");
        }

        container
            .set_definition("form.extension", create_extension_definition())
            .expect("setDefinition");

        for (service_id, class, tag) in extensions {
            container
                .register(&service_id, Some(&class))
                .expect("register")
                .add_tag("form.type_extension", tag);
        }

        container.compile(false).expect("compile");

        let mut expected = PhpArray::new();
        for (extended_type, ids) in expected_registered_extensions {
            let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
            expected.insert(Key::from(extended_type), iterator(&ids));
        }
        assert_equals(
            &Value::Array(expected),
            &argument(&container, "form.extension", 1),
        );
    }
}

#[test]
fn testAddTaggedFormTypeExtensionWithoutExtendingAnyType() {
    let mut container = create_container_builder();

    container
        .set_definition("form.extension", create_extension_definition())
        .expect("setDefinition");
    container
        .register(
            "my.type_extension",
            Some(&without_extended_types_type_extension()),
        )
        .expect("register")
        .set_public(true)
        .add_tag("form.type_extension", PhpArray::new());

    let error = container.compile(false).expect_err("an exception");
    // `expectException(\InvalidArgumentException::class)`: the
    // container's `InvalidArgumentException` extends it.
    assert!(error.class().ends_with("\\InvalidArgumentException"));
    assert_eq!(
        "The getExtendedTypes() method for service \"my.type_extension\" does not return any extended types.",
        error.message()
    );
}

#[test]
fn testAddTaggedGuessers() {
    let mut container = create_container_builder();

    let definition1 = Definition::new(Some("stdClass"), PhpArray::new());
    definition1.add_tag("form.type_guesser", PhpArray::new());
    let definition2 = Definition::new(Some("stdClass"), PhpArray::new());
    definition2.add_tag("form.type_guesser", PhpArray::new());

    container
        .set_definition("form.extension", create_extension_definition())
        .expect("setDefinition");
    container
        .set_definition("my.guesser1", definition1)
        .expect("setDefinition")
        .set_public(true);
    container
        .set_definition("my.guesser2", definition2)
        .expect("setDefinition")
        .set_public(true);

    container.compile(false).expect("compile");

    assert_equals(
        &iterator(&["my.guesser1", "my.guesser2"]),
        &argument(&container, "form.extension", 2),
    );
}

/// `privateTaggedServicesProvider()`: id, class, tag name, tag
/// attributes, and the assertion.
type PrivateCase = (
    &'static str,
    String,
    &'static str,
    fn(&ContainerBuilder),
    PhpArray,
);

fn private_tagged_services_provider() -> Vec<PrivateCase> {
    vec![
        (
            "my.type",
            "stdClass".to_owned(),
            "form.type",
            |container| {
                let form_types = argument(container, "form.extension", 0);

                // assertInstanceOf(Reference::class, $formTypes)
                let Some(form_types) = Reference::from_value(&form_types) else {
                    panic!("not a Reference: {form_types:?}");
                };

                let expected_locator_map = php_array![
                    "stdClass" => ServiceClosureArgument::new(reference("my.type")).to_value(),
                ];

                assert_equals(
                    &Value::Array(expected_locator_map),
                    &argument(container, form_types.id(), 0),
                );
            },
            PhpArray::new(),
        ),
        (
            "my.type_extension",
            type1_type_extension(),
            "form.type_extension",
            |container| {
                assert_equals(
                    &Value::Array(php_array![FORM_TYPE => iterator(&["my.type_extension"])]),
                    &argument(container, "form.extension", 1),
                );
            },
            php_array!["extended_type" => FORM_TYPE],
        ),
        (
            "my.guesser",
            "stdClass".to_owned(),
            "form.type_guesser",
            |container| {
                assert_equals(
                    &iterator(&["my.guesser"]),
                    &argument(container, "form.extension", 2),
                );
            },
            PhpArray::new(),
        ),
    ]
}

#[test]
fn testPrivateTaggedServices() {
    for (id, class, tag_name, assertion, tag_attributes) in private_tagged_services_provider() {
        let mut form_pass = FormPass::new();
        let mut container = new_container();

        container
            .set_definition("form.extension", create_extension_definition())
            .expect("setDefinition");
        container
            .register(id, Some(&class))
            .expect("register")
            .set_public(false)
            .add_tag(tag_name, tag_attributes);
        form_pass.process(&mut container).expect("process");

        assertion(&container);
    }
}
