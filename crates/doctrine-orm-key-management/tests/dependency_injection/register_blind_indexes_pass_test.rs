//! Port of `RegisterBlindIndexesPassTest`.
//!
//! Upstream: symfony/doctrine-orm-key-management Tests/DependencyInjection/RegisterBlindIndexesPassTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_doctrine_orm_key_management::dependency_injection::RegisterBlindIndexesPass;
use php2rs_rustfony_doctrine_orm_key_management::event_listener::BlindIndexListener;
use rstest::rstest;
use symfony_dependency_injection::class_metadata::{
    ClassMetadata, ClassRegistry, MethodMetadata, ParameterMetadata,
};
use symfony_dependency_injection::compiler::{CompilerPassInterface as _, Pass, PassType};
use symfony_dependency_injection::{ContainerBuilder, Definition, Reference, Result};
use symfony_key_management::blind_index::{BlindIndex, StoredKeyBlindIndex};

const TAG: &str = "key_management.blind_index";
const LISTENER: &str = "key_management.blind_index_listener";
const BLIND_INDEX_INTERFACE: &str = "Symfony\\Component\\KeyManagement\\BlindIndexInterface";
const EMAIL: &str = "Symfony\\Component\\KeyManagement\\BlindIndex\\Projection\\Email";
const CIPHERTEXT: &str = "Symfony\\Component\\KeyManagement\\Ciphertext";

/// `createContainer()`.
fn create_container() -> ContainerBuilder {
    let mut container = ContainerBuilder::new();
    container
        .register(LISTENER, Some(BlindIndexListener::CLASS))
        .unwrap()
        .set_arguments(php_array![Value::Array(php_array![])]);
    container
}

fn index(name: &str) -> PhpArray {
    php_array!["index" => name]
}

/// `$container->register($id, $class)->addTag('key_management.blind_index', ['index' => $name])`.
fn register(container: &mut ContainerBuilder, id: &str, class: &str, name: &str) -> Definition {
    let definition = container.register(id, Some(class)).unwrap();
    definition.add_tag(TAG, index(name));
    definition
}

fn process(container: &mut ContainerBuilder) -> Result<()> {
    RegisterBlindIndexesPass::default().process(container)
}

/// `array_keys($this->indexesOf($container))`.
fn index_names(container: &ContainerBuilder) -> Vec<Key> {
    let listener = container.get_definition(LISTENER).unwrap();
    let locator = listener.argument(0).unwrap();
    let locator = Reference::from_value(&locator).unwrap().id().to_owned();
    let indexes = container
        .get_definition(&locator)
        .unwrap()
        .argument(0)
        .unwrap();
    indexes.as_array().unwrap().keys().cloned().collect()
}

#[track_caller]
fn assert_refused(container: &mut ContainerBuilder, message: &str) {
    let e = process(container).unwrap_err();
    assert_eq!(e.class(), "InvalidArgumentException");
    assert!(e.message().contains(message), "{}", e.message());
}

#[test]
fn testTheIndexesAreKeyedByTheNameTheyCarry() {
    let (first, second) = ("email", "email-domain");
    let mut container = create_container();
    register(&mut container, "app.email_index", BlindIndex::CLASS, first);
    register(
        &mut container,
        "app.domain_index",
        BlindIndex::CLASS,
        second,
    );
    process(&mut container).unwrap();

    assert_eq!(
        index_names(&container),
        [Key::from(first), Key::from(second)]
    );
}

/// Two columns holding an address are what keying by projection made
/// impossible.
#[test]
fn testTwoIndexesMayDeriveThroughOneProjection() {
    let mut container = create_container();
    for (id, name) in [
        ("app.user_email_index", "user-email"),
        ("app.contact_email_index", "contact-email"),
    ] {
        register(&mut container, id, BlindIndex::CLASS, name);
    }
    process(&mut container).unwrap();

    assert_eq!(
        index_names(&container),
        [Key::from("user-email"), Key::from("contact-email")]
    );
}

#[test]
fn testTheNameIsResolvedFromTheParameterBag() {
    let mut container = create_container();
    container
        .set_parameter("app.index_name", Value::from("email"))
        .unwrap();
    register(
        &mut container,
        "app.email_index",
        BlindIndex::CLASS,
        "%app.index_name%",
    );
    process(&mut container).unwrap();

    assert_eq!(index_names(&container), [Key::from("email")]);
}

#[test]
fn testATagWithoutANameIsRefused() {
    let mut container = create_container();
    container
        .register("app.email_index", Some(BlindIndex::CLASS))
        .unwrap()
        .add_tag(TAG, php_array![]);

    assert_refused(
        &mut container,
        "The \"key_management.blind_index\" tag of service \"app.email_index\" must carry an \"index\"",
    );
}

/// This is the shape that `ResolveInstanceofConditionalsPass` leaves
/// behind: it adds the autoconfigured tag beside an explicit one.
#[test]
fn testTheBareTagOfAutoconfigurationSitsBesideAnExplicitOne() {
    let mut container = create_container();
    register(
        &mut container,
        "app.email_index",
        BlindIndex::CLASS,
        "email",
    )
    .add_tag(TAG, php_array![]);
    process(&mut container).unwrap();

    assert_eq!(index_names(&container), [Key::from("email")]);
}

#[test]
fn testAnIndexTaggedUnderTwoNamesIsRefused() {
    let mut container = create_container();
    register(
        &mut container,
        "app.email_index",
        BlindIndex::CLASS,
        "email",
    )
    .add_tag(TAG, index("email-domain"));

    assert_refused(
        &mut container,
        "Service \"app.email_index\" is tagged \"key_management.blind_index\" under the names \"email\", \"email-domain\", but",
    );
}

#[test]
fn testTwoIndexesUnderTheSameNameAreRefused() {
    let mut container = create_container();
    for id in ["app.first_index", "app.second_index"] {
        register(&mut container, id, BlindIndex::CLASS, "email");
    }

    assert_refused(
        &mut container,
        "Services \"app.first_index\" and \"app.second_index\" are both blind indexes named \"email\"",
    );
}

#[test]
fn testTheIndexDerivesItsTagsUnderTheNameOfItsTag() {
    let mut container = create_container();
    let definition = register(
        &mut container,
        "app.email_index",
        BlindIndex::CLASS,
        "email",
    );
    process(&mut container).unwrap();

    assert_eq!(definition.argument("$name").unwrap(), Value::from("email"));
}

/// `ResolveInstanceofConditionalsPass` wraps every autoconfigured service in
/// a child definition.
#[test]
fn testTheNameOfAnAutoconfiguredIndexIsBound() {
    let mut container = create_container();
    let definition = Definition::child("app.email_index_instanceof");
    definition.set_class(Some(BlindIndex::CLASS));
    let definition = container
        .set_definition("app.email_index", definition)
        .unwrap();
    definition.add_tag(TAG, index("email"));
    process(&mut container).unwrap();

    assert_eq!(definition.argument("$name").unwrap(), Value::from("email"));
}

#[test]
fn testAnAutowiredAndAutoconfiguredIndexCompiles() {
    let mut container = create_container();
    let constructor = MethodMetadata::public("__construct").with_parameters(vec![
        ParameterMetadata::new(
            "kms",
            Some("Symfony\\Component\\KeyManagement\\DataKeyGeneratorInterface"),
        ),
        ParameterMetadata::new("wrappedKey", Some(CIPHERTEXT)),
        ParameterMetadata::new("name", Some("string")),
        ParameterMetadata::new(
            "projection",
            Some("Symfony\\Component\\KeyManagement\\BlindIndex\\ProjectionInterface"),
        ),
        ParameterMetadata::new(
            "algorithm",
            Some("Symfony\\Component\\KeyManagement\\BlindIndex\\AlgorithmInterface"),
        )
        .with_default(Value::Null),
    ]);
    let mut registry = ClassRegistry::new();
    registry
        .add_class(ClassMetadata::interface(BLIND_INDEX_INTERFACE))
        .add_class(ClassMetadata::class(EMAIL))
        .add_class(ClassMetadata::class(CIPHERTEXT))
        .add_class(
            ClassMetadata::class(BlindIndex::CLASS)
                .with_interfaces(&[BLIND_INDEX_INTERFACE])
                .with_method(constructor),
        );
    container.set_class_registry(Arc::new(registry));
    container
        .register_for_autoconfiguration(BLIND_INDEX_INTERFACE)
        .add_tag(TAG, php_array![]);
    container
        .register("key_management.app", Some("stdClass"))
        .unwrap();
    let wrapped_key = Definition::new(Some(CIPHERTEXT), php_array!["wrapped", "app-key"]);
    container
        .register("app.index.user_email", Some(BlindIndex::CLASS))
        .unwrap()
        .set_autowired(true)
        .set_autoconfigured(true)
        .set_public(true)
        .set_arguments(php_array![
            "$kms" => Value::from(Reference::new("key_management.app")),
            "$wrappedKey" => Value::from(wrapped_key),
            "$projection" => Value::from(Definition::new(Some(EMAIL), php_array![])),
        ])
        .add_tag(TAG, index("user-email"));
    container
        .add_compiler_pass(
            Pass::new(RegisterBlindIndexesPass::default()),
            PassType::BeforeOptimization,
            0,
        )
        .unwrap();
    container.compile(false).unwrap();

    let definition = container.get_definition("app.index.user_email").unwrap();
    assert_eq!(definition.argument(2).unwrap(), Value::from("user-email"));
}

/// The arguments of a `StoredKeyBlindIndex`, by position or by name.
fn arguments(named: bool, name: &str) -> PhpArray {
    let store = Value::from(Reference::new("store"));
    let projection = Value::from(Reference::new("projection"));
    if named {
        return php_array![
            "$store" => store,
            "$reference" => "reference",
            "$name" => name,
            "$projection" => projection,
        ];
    }
    php_array![store, "reference", name, projection]
}

#[rstest]
#[case::positional(false, "email")]
#[case::named(true, "email")]
#[case::from_a_parameter(false, "%app.index_name%")]
#[case::from_an_env_var(false, "%env(INDEX_NAME)%")]
fn testANameStatedAgainInTheArgumentsIsAccepted(#[case] named: bool, #[case] name: &str) {
    let mut container = create_container();
    container
        .set_parameter("app.index_name", Value::from("email"))
        .unwrap();
    let definition = register(
        &mut container,
        "app.email_index",
        StoredKeyBlindIndex::CLASS,
        "email",
    );
    let arguments = arguments(named, name);
    definition.set_arguments(arguments.clone());
    process(&mut container).unwrap();

    assert_eq!(definition.arguments(), arguments);
}

/// Two indexes over one key tag a value alike when they derive under one
/// name, whatever their tags say.
#[rstest]
#[case::positional(false)]
#[case::named(true)]
fn testAnIndexDerivingUnderAnotherNameIsRefused(#[case] named: bool) {
    let mut container = create_container();
    register(
        &mut container,
        "app.contact_email_index",
        StoredKeyBlindIndex::CLASS,
        "contact-email",
    )
    .set_arguments(arguments(named, "user-email"));

    assert_refused(
        &mut container,
        "Service \"app.contact_email_index\" is tagged \"key_management.blind_index\" for the index \"contact-email\" but derives its tags under \"user-email\"",
    );
}

#[test]
fn testAnIndexOfItsOwnIsLeftAlone() {
    let mut container = create_container();
    let definition = register(&mut container, "app.email_index", "stdClass", "email");
    process(&mut container).unwrap();

    assert_eq!(definition.arguments(), php_array![]);
}

/// An index of the application, whatever it extends: this pass does not
/// read an argument that it has no reason to declare.
#[test]
fn testAnIndexExtendingTheAbstractOneIsLeftAlone() {
    const FIXED: &str = "FixedNameIndex";
    let mut registry = ClassRegistry::new();
    registry.add_class(
        ClassMetadata::class(FIXED)
            .with_parent("Symfony\\Component\\KeyManagement\\AbstractBlindIndex"),
    );
    let mut container = create_container();
    container.set_class_registry(Arc::new(registry));
    let definition = register(&mut container, "app.email_index", FIXED, "email");
    process(&mut container).unwrap();

    assert_eq!(definition.arguments(), php_array![]);
}

#[test]
fn testTheListenerIsRemovedWhenNoIndexIsRegistered() {
    let mut container = create_container();
    process(&mut container).unwrap();

    assert!(!container.has_definition(LISTENER));
}

#[test]
fn testNothingHappensWithoutTheListener() {
    let mut container = ContainerBuilder::new();
    register(
        &mut container,
        "app.email_index",
        BlindIndex::CLASS,
        "email",
    );
    process(&mut container).unwrap();

    let ids: Vec<&str> = container.get_definitions().keys().collect();
    assert_eq!(ids, ["service_container", "app.email_index"]);
}
