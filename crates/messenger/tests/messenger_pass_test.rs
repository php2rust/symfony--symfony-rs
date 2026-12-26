//! Upstream: symfony/messenger Tests/DependencyInjection/MessengerPassTest.php
//!
//! The fixture classes are class metadata in the container's registry.
//! `AmqpReceiver` and `DoctrineReceiver` are declared there as a
//! `ReceiverInterface` too: upstream runs this test inside the monorepo,
//! where the bridges are loaded.

mod ordering;
mod routing;

use std::sync::Arc;

use php_value::array::Key;
use php_value::vectors::phpunit_equals;
use php_value::{PhpArray, Value};
use rstest::rstest;
use symfony_dependency_injection::argument::IteratorArgument;
use symfony_dependency_injection::class_metadata::{
    AttributeMetadata, ClassMetadata, ClassRegistry, MethodMetadata, ParameterMetadata, Reflector,
};
use symfony_dependency_injection::compiler::{
    AttributeAutoconfigurationPass, CompilerPassInterface, ResolveChildDefinitionsPass,
    ResolveClassPass, ResolveInstanceofConditionalsPass,
};
use symfony_dependency_injection::container_builder::{
    AttributeConfigurator, AttributeConfiguratorReflector,
};
use symfony_dependency_injection::exception::Error;
use symfony_dependency_injection::{ContainerBuilder, Definition, Reference, Result};
use symfony_messenger::attribute::AsMessageHandler;
use symfony_messenger::dependency_injection::MessengerPass;

const FIXTURES: &str = "Symfony\\Component\\Messenger\\Tests\\Fixtures\\";
const HERE: &str = "Symfony\\Component\\Messenger\\Tests\\DependencyInjection\\";
const MESSAGE_BUS_INTERFACE: &str = "Symfony\\Component\\Messenger\\MessageBusInterface";
const SERVICE_LOCATOR: &str = "Symfony\\Component\\DependencyInjection\\ServiceLocator";
const RECEIVER_INTERFACE: &str =
    "Symfony\\Component\\Messenger\\Transport\\Receiver\\ReceiverInterface";
const MIDDLEWARE_INTERFACE: &str = "Symfony\\Component\\Messenger\\Middleware\\MiddlewareInterface";
const BATCH_HANDLER_INTERFACE: &str =
    "Symfony\\Component\\Messenger\\Handler\\BatchHandlerInterface";
const ACKNOWLEDGER: &str = "Symfony\\Component\\Messenger\\Handler\\Acknowledger";
const HANDLERS_LOCATOR: &str = "Symfony\\Component\\Messenger\\Handler\\HandlersLocator";
const HANDLE_MESSAGE_MIDDLEWARE: &str =
    "Symfony\\Component\\Messenger\\Middleware\\HandleMessageMiddleware";
const AMQP_RECEIVER: &str = "Symfony\\Component\\Messenger\\Bridge\\Amqp\\Transport\\AmqpReceiver";
const DI_RUNTIME_EXCEPTION: &str =
    "Symfony\\Component\\DependencyInjection\\Exception\\RuntimeException";
const DOCTRINE_RECEIVER: &str =
    "Symfony\\Component\\Messenger\\Bridge\\Doctrine\\Transport\\DoctrineReceiver";
const SIGNING_SERIALIZER: &str =
    "Symfony\\Component\\Messenger\\Transport\\Serialization\\SigningSerializer";
const SERIALIZER: &str = "Symfony\\Component\\Messenger\\Transport\\Serialization\\Serializer";

fn fixture(name: &str) -> String {
    format!("{FIXTURES}{name}")
}

fn here(name: &str) -> String {
    format!("{HERE}{name}")
}

pub(crate) fn s(value: &str) -> Value {
    Value::from(value)
}

pub(crate) fn map(entries: &[(&str, Value)]) -> PhpArray {
    let mut array = PhpArray::new();
    for (k, v) in entries {
        array.insert(Key::from(*k), v.clone());
    }
    array
}

fn list(values: &[&str]) -> Value {
    Value::Array(PhpArray::list(values.iter().map(|v| s(v))))
}

fn reference(id: &str) -> Value {
    Value::from(Reference::new(id))
}

/// `#[AsMessageHandler(...)]` with named arguments.
pub(crate) fn as_message_handler(arguments: &[(&str, Value)]) -> AttributeMetadata {
    AttributeMetadata {
        class: AsMessageHandler::CLASS.to_owned(),
        arguments: map(arguments),
    }
}

/// A public method whose first parameter `$name` has the type `type_`.
fn method(name: &str, parameter: &str, type_: Option<&str>) -> MethodMetadata {
    MethodMetadata::public(name).with_parameters(vec![ParameterMetadata::new(parameter, type_)])
}

pub(crate) fn handler(class: &str, message: &str) -> ClassMetadata {
    ClassMetadata::class(class).with_method(method("__invoke", "message", Some(message)))
}

fn with_attributes(class: ClassMetadata, attributes: Vec<AttributeMetadata>) -> ClassMetadata {
    ClassMetadata {
        attributes,
        ..class
    }
}

fn method_with_attributes(
    method: MethodMetadata,
    attributes: Vec<AttributeMetadata>,
) -> MethodMetadata {
    MethodMetadata {
        attributes,
        ..method
    }
}

/// The fixture classes.
#[expect(clippy::too_many_lines, reason = "a list of the classes")]
fn registry() -> Arc<ClassRegistry> {
    let dummy_message = fixture("DummyMessage");
    let second_message = fixture("SecondMessage");
    let mut r = ClassRegistry::new();
    for interface in [
        MESSAGE_BUS_INTERFACE,
        RECEIVER_INTERFACE,
        MIDDLEWARE_INTERFACE,
        BATCH_HANDLER_INTERFACE,
    ] {
        r.add_class(ClassMetadata::interface(interface));
    }
    for interface in [
        "DummyMessageInterface",
        "DummyMessageInterfaceWithAttribute1",
        "DummyMessageInterfaceWithAttribute2",
    ] {
        r.add_class(ClassMetadata::interface(&fixture(interface)));
    }
    for class in [
        SERVICE_LOCATOR,
        ACKNOWLEDGER,
        HANDLERS_LOCATOR,
        HANDLE_MESSAGE_MIDDLEWARE,
        SERIALIZER,
        AsMessageHandler::CLASS,
    ] {
        r.add_class(ClassMetadata::class(class));
    }
    r.add_class(
        ClassMetadata::class(&dummy_message).with_interfaces(&[&fixture("DummyMessageInterface")]),
    );
    for message in [
        "SecondMessage",
        "ThirdMessage",
        "DummyCommand",
        "DummyQuery",
        "MultipleBusesMessage",
        "UnionTypeOneMessage",
        "UnionTypeTwoMessage",
    ] {
        r.add_class(ClassMetadata::class(&fixture(message)));
    }
    r.add_class(ClassMetadata::class(&fixture("ChildDummyMessage")).with_parent(&dummy_message));
    r.add_class(with_attributes(
        ClassMetadata::class(&fixture("DummyMessageWithAttribute"))
            .with_interfaces(&[&fixture("DummyMessageInterface")]),
        vec![AttributeMetadata {
            class: "Symfony\\Component\\Messenger\\Attribute\\AsMessage".to_owned(),
            arguments: map(&[("transport", list(&["first_sender", "second_sender"]))]),
        }],
    ));

    r.add_class(handler(
        &fixture("DummyCommandHandler"),
        &fixture("DummyCommand"),
    ));
    r.add_class(ClassMetadata::class(&fixture("AnEnvelopeStamp")));
    r.add_class(with_attributes(
        ClassMetadata::class(&fixture("DummyHandlerWithStampArgument")).with_method(
            MethodMetadata::public("__invoke").with_parameters(vec![
                ParameterMetadata::new("message", Some(&dummy_message)),
                ParameterMetadata::new("stamp", Some(&fixture("AnEnvelopeStamp"))),
            ]),
        ),
        vec![as_message_handler(&[])],
    ));
    r.add_class(handler(
        &fixture("DummyQueryHandler"),
        &fixture("DummyQuery"),
    ));
    r.add_class(handler(
        &fixture("MultipleBusesMessageHandler"),
        &fixture("MultipleBusesMessage"),
    ));
    r.add_class(
        ClassMetadata::class(&fixture("DummyHandlerWithCustomMethods"))
            .with_method(method(
                "handleDummyMessage",
                "message",
                Some(&dummy_message),
            ))
            .with_method(method(
                "handleSecondMessage",
                "message",
                Some(&second_message),
            )),
    );
    r.add_class(handler(
        &fixture("UnionBuiltinTypeArgumentHandler"),
        "string|int",
    ));
    r.add_class(handler(
        &fixture("UnionTypeArgumentHandler"),
        &format!("{}|{dummy_message}", fixture("ChildDummyMessage")),
    ));
    let intersection = format!("{}&Countable", fixture("DummyMessageInterface"));
    r.add_class(handler(
        &fixture("IntersectionTypeArgumentHandler"),
        &intersection,
    ));
    r.add_class(handler(
        &fixture("DnfTypeArgumentHandler"),
        &format!("({intersection})|{}", fixture("ChildDummyMessage")),
    ));
    tagged_fixture_classes(&mut r);
    test_file_classes(&mut r);
    attribute_classes(&mut r);
    Arc::new(r)
}

/// `TaggedDummyHandler` and `TaggedDummyHandlerWithUnionTypes`.
fn tagged_fixture_classes(r: &mut ClassRegistry) {
    let dummy_message = fixture("DummyMessage");
    let second_message = fixture("SecondMessage");
    r.add_class(with_attributes(
        ClassMetadata::class(&fixture("TaggedDummyHandler"))
            .with_method(method("__invoke", "message", Some(&dummy_message)))
            .with_method(method_with_attributes(
                method("handleSecondMessage", "message", Some(&second_message)),
                vec![as_message_handler(&[])],
            ))
            .with_method(method_with_attributes(
                method(
                    "handleThirdMessage",
                    "message",
                    Some(&fixture("ThirdMessage")),
                ),
                vec![
                    as_message_handler(&[("fromTransport", s("a"))]),
                    as_message_handler(&[("fromTransport", s("b"))]),
                ],
            )),
        vec![as_message_handler(&[])],
    ));
    r.add_class(with_attributes(
        ClassMetadata::class(&fixture("TaggedDummyHandlerWithUnionTypes"))
            .with_method(method(
                "__invoke",
                "message",
                Some(&format!("{dummy_message}|{second_message}")),
            ))
            .with_method(method_with_attributes(
                method(
                    "handleUnionTypeMessage",
                    "message",
                    Some(&format!(
                        "{}|{}",
                        fixture("UnionTypeOneMessage"),
                        fixture("UnionTypeTwoMessage")
                    )),
                ),
                vec![as_message_handler(&[])],
            )),
        vec![as_message_handler(&[])],
    ));
}

/// The handlers, the receivers and the middleware of the test file.
fn test_file_classes(r: &mut ClassRegistry) {
    let dummy_message = fixture("DummyMessage");
    r.add_class(handler(&here("DummyHandler"), &dummy_message));
    r.add_class(
        ClassMetadata::class(&here("DummyHandlerWithTwoMethods"))
            .with_method(method("early", "message", Some(&dummy_message)))
            .with_method(method("late", "message", Some(&dummy_message))),
    );
    r.add_class(with_attributes(
        handler(&here("OrderedDummyHandler"), &dummy_message),
        vec![as_message_handler(&[("before", s("a"))])],
    ));
    r.add_class(with_attributes(
        ClassMetadata::class(&here("TaggedDummyBatchHandler"))
            .with_interfaces(&[BATCH_HANDLER_INTERFACE])
            .with_method(MethodMetadata::public("__invoke").with_parameters(vec![
                    ParameterMetadata::new("message", Some(&dummy_message)),
                    ParameterMetadata::new("ack", Some(&format!("?{ACKNOWLEDGER}")))
                        .with_default(Value::Null),
                ])),
        vec![as_message_handler(&[("fromTransport", s("async"))])],
    ));
    for receiver in [
        here("DummyReceiver"),
        AMQP_RECEIVER.to_owned(),
        DOCTRINE_RECEIVER.to_owned(),
    ] {
        r.add_class(
            ClassMetadata::class(&receiver)
                .with_interfaces(&[RECEIVER_INTERFACE])
                .with_method(MethodMetadata::public("get"))
                .with_method(MethodMetadata::public("ack"))
                .with_method(MethodMetadata::public("reject")),
        );
    }
    r.add_class(handler(
        &here("UndefinedMessageHandler"),
        &here("UndefinedMessage"),
    ));
    r.add_class(with_attributes(
        handler(
            &here("UndefinedMessageHandlerViaAttribute"),
            &here("UndefinedMessage"),
        ),
        vec![as_message_handler(&[])],
    ));
    r.add_class(ClassMetadata::class(&here("NotInvokableHandler")));
    r.add_class(
        ClassMetadata::class(&here("MissingArgumentHandler"))
            .with_method(MethodMetadata::public("__invoke")),
    );
    r.add_class(
        ClassMetadata::class(&here("MissingArgumentTypeHandler"))
            .with_method(method("__invoke", "message", None)),
    );
    r.add_class(handler(&here("BuiltinArgumentTypeHandler"), "string"));
    r.add_class(
        ClassMetadata::class(&here("UnionBuiltinTypeArgumentMethodHandler")).with_method(method(
            "handle",
            "message",
            Some("string|int"),
        )),
    );
}

/// The handlers of the test file configured by `#[AsMessageHandler]`.
fn attribute_classes(r: &mut ClassRegistry) {
    let dummy_message = fixture("DummyMessage");
    let second_message = fixture("SecondMessage");
    r.add_class(with_attributes(
        ClassMetadata::class(&here("HandlerWithMultipleMessages"))
            .with_method(method("__invoke", "message", None)),
        vec![
            as_message_handler(&[("handles", s(&dummy_message))]),
            as_message_handler(&[("handles", s(&second_message))]),
        ],
    ));
    r.add_class(with_attributes(
        handler(&here("PrioritizedHandler"), &second_message),
        vec![as_message_handler(&[
            ("handles", s(&second_message)),
            ("priority", Value::Int(10)),
        ])],
    ));
    r.add_class(with_attributes(
        ClassMetadata::class(&here("HandlerMappingMethods"))
            .with_method(method("dummyMethod", "message", Some(&dummy_message)))
            .with_method(method("secondMessage", "message", Some(&second_message))),
        vec![
            as_message_handler(&[("handles", s(&dummy_message)), ("method", s("dummyMethod"))]),
            as_message_handler(&[
                ("handles", s(&second_message)),
                ("method", s("secondMessage")),
                ("priority", Value::Int(20)),
            ]),
        ],
    ));
    r.add_class(with_attributes(
        ClassMetadata::class(&here("HandlerMappingWithNonExistentMethod")),
        vec![as_message_handler(&[
            ("handles", s(&dummy_message)),
            ("method", s("dummyMethod")),
        ])],
    ));
    r.add_class(with_attributes(
        ClassMetadata::class(&here("HandleNoMessageHandler"))
            .with_method(MethodMetadata::public("__invoke")),
        vec![as_message_handler(&[])],
    ));
    r.add_class(with_attributes(
        ClassMetadata::class(&here("HandlerOnSpecificBuses"))
            .with_method(method(
                "dummyMethodForEvents",
                "message",
                Some(&dummy_message),
            ))
            .with_method(method(
                "dummyMethodForCommands",
                "message",
                Some(&dummy_message),
            )),
        vec![
            as_message_handler(&[
                ("handles", s(&dummy_message)),
                ("method", s("dummyMethodForEvents")),
                ("bus", s("event_bus")),
            ]),
            as_message_handler(&[
                ("handles", s(&dummy_message)),
                ("method", s("dummyMethodForCommands")),
                ("bus", s("command_bus")),
            ]),
        ],
    ));
    r.add_class(with_attributes(
        ClassMetadata::class(&here("HandlerOnUndefinedBus")).with_method(method(
            "dummyMethodForSomeBus",
            "message",
            Some(&dummy_message),
        )),
        vec![as_message_handler(&[
            ("handles", s(&dummy_message)),
            ("bus", s("some_undefined_bus")),
            ("method", s("dummyMethodForSomeBus")),
        ])],
    ));
    r.add_class(
        ClassMetadata::class(&here("UselessMiddleware"))
            .with_interfaces(&[MIDDLEWARE_INTERFACE])
            .with_method(MethodMetadata::public("handle")),
    );
}

/// The `#[AsMessageHandler]` configurator of `getContainerBuilder()`;
/// `strict` refuses a method attribute that names a method.
fn configurator(strict: bool) -> AttributeConfigurator {
    Arc::new(
        move |definition: &Definition, attribute: &AttributeMetadata, reflector: &Reflector| {
            let mut tag = AsMessageHandler::from_metadata(attribute).object_vars();
            let from_transport = tag
                .remove(&Key::from("fromTransport"))
                .unwrap_or(Value::Null);
            tag.insert(Key::from("from_transport"), from_transport);
            if let Reflector::Method { class, method } = reflector {
                if strict && tag.get(&Key::from("method")).is_some_and(|m| !m.is_null()) {
                    return Err(Error::logic(format!(
                        "AsMessageHandler attribute cannot declare a method on \"{}::{}()\".",
                        class.name, method.name
                    )));
                }
                tag.insert(Key::from("method"), s(&method.name));
            }
            definition.add_tag("messenger.message_handler", tag);
            Ok(())
        },
    )
}

/// A container with the fixture classes and no configurator.
fn bare_container() -> ContainerBuilder {
    let mut container = ContainerBuilder::new();
    container.set_class_registry(registry());
    container
}

/// `getContainerBuilder($busId)`.
fn container_builder(bus_id: &str) -> ContainerBuilder {
    let mut container = bare_container();
    container.set_parameter("kernel.debug", true).unwrap();

    container
        .register(bus_id, Some(MESSAGE_BUS_INTERFACE))
        .unwrap()
        .add_tag("messenger.bus", PhpArray::new())
        .set_argument(0, Value::Array(PhpArray::new()));
    if bus_id != "message_bus" {
        container.set_alias("message_bus", bus_id).unwrap();
    }

    container
        .register("messenger.receiver_locator", Some(SERVICE_LOCATOR))
        .unwrap()
        .add_argument(reference("service_container"));

    register_configurator(&mut container);

    container
}

/// `$container->registerAttributeForAutoconfiguration(AsMessageHandler::class,
/// ...)`.
pub(crate) fn register_configurator(container: &mut ContainerBuilder) {
    container.register_attribute_for_autoconfiguration_with_reflector(
        AsMessageHandler::CLASS,
        configurator(true),
        AttributeConfiguratorReflector::Typed(vec![
            "ReflectionClass".to_owned(),
            "ReflectionMethod".to_owned(),
        ]),
    );
}

fn bus(container: &mut ContainerBuilder, id: &str) {
    container
        .register(id, Some(MESSAGE_BUS_INTERFACE))
        .unwrap()
        .set_argument(0, Value::Array(PhpArray::new()))
        .add_tag("messenger.bus", PhpArray::new());
}

fn tag(entries: &[(&str, Value)]) -> PhpArray {
    map(entries)
}

fn handler_tag(
    container: &mut ContainerBuilder,
    id: &str,
    class: Option<&str>,
    entries: &[(&str, Value)],
) {
    container
        .register(id, class)
        .unwrap()
        .add_tag("messenger.message_handler", tag(entries));
}

fn autoconfigured(container: &mut ContainerBuilder, class: &str) {
    container
        .register(class, Some(class))
        .unwrap()
        .set_autoconfigured(true);
}

fn messenger_pass(container: &mut ContainerBuilder) -> Result<()> {
    MessengerPass::new().process(container)
}

fn attribute_passes(container: &mut ContainerBuilder) {
    AttributeAutoconfigurationPass::new()
        .process(container)
        .unwrap();
    ResolveInstanceofConditionalsPass::new()
        .process(container)
        .unwrap();
}

fn resolve_class(container: &mut ContainerBuilder) {
    ResolveClassPass::new().process(container).unwrap();
}

fn argument(container: &ContainerBuilder, id: &str, index: i64) -> Value {
    container
        .get_definition(id)
        .unwrap()
        .argument(index)
        .unwrap()
}

/// `$container->getDefinition($busId.'.messenger.handlers_locator')->getArgument(0)`.
fn handlers_mapping(container: &ContainerBuilder, bus_id: &str) -> PhpArray {
    let locator = container
        .get_definition(&format!("{bus_id}.messenger.handlers_locator"))
        .unwrap();
    assert_eq!(Some(HANDLERS_LOCATOR.to_owned()), locator.class());
    locator.argument(0).unwrap().as_array().cloned().unwrap()
}

/// The descriptor references of `$mapping[$message]->getValues()`.
fn descriptors(mapping: &PhpArray, message: &str) -> Vec<String> {
    let argument = mapping
        .get(&Key::from(message))
        .unwrap_or_else(|| panic!("{message} is not in {mapping:?}"));
    IteratorArgument::from_value(argument)
        .unwrap()
        .values()
        .values()
        .map(|v| Reference::from_value(v).unwrap().to_string())
        .collect()
}

/// A handler class of `assertHandlerDescriptor()`: a service, or
/// `[service, method]`.
enum H<'a> {
    Service(&'a str),
    Method(&'a str, &'a str),
}

/// `assertHandlerDescriptor($container, $mapping, $message,
/// $handlerClasses, $options)`.
fn assert_handler_descriptor(
    container: &ContainerBuilder,
    mapping: &PhpArray,
    message: &str,
    handler_classes: &[H<'_>],
    options: &[PhpArray],
) {
    let references = descriptors(mapping, message);
    assert_eq!(handler_classes.len(), references.len(), "{references:?}");

    for (index, class) in handler_classes.iter().enumerate() {
        let arguments = container
            .get_definition(&references[index])
            .unwrap()
            .arguments();
        let first = arguments.get(&Key::Int(0)).cloned().unwrap();
        let mut expected_options = options.get(index).cloned().unwrap_or_default();
        match class {
            H::Method(service, method) => {
                let mut merged = map(&[("method", s(method))]);
                for (k, v) in expected_options.iter() {
                    merged.insert(k.clone(), v.clone());
                }
                expected_options = merged;
                let wrapper = container
                    .get_definition(&Reference::from_value(&first).unwrap().to_string())
                    .unwrap();
                assert!(
                    phpunit_equals(&list(&["Closure", "fromCallable"]), &wrapper.factory()),
                    "{:?}",
                    wrapper.factory()
                );
                let expected = PhpArray::list([Value::Array(PhpArray::list([
                    reference(service),
                    s(method),
                ]))]);
                assert!(
                    phpunit_equals(&Value::Array(expected), &Value::Array(wrapper.arguments())),
                    "{:?}",
                    wrapper.arguments()
                );
            }
            H::Service(service) => {
                assert!(phpunit_equals(&reference(service), &first), "{first:?}");
            }
        }
        let actual = arguments.get(&Key::Int(1)).cloned().unwrap();
        assert!(
            phpunit_equals(&Value::Array(expected_options.clone()), &actual),
            "{expected_options:?} != {actual:?}"
        );
    }
}

fn expect_runtime(result: Result<()>, message: &str) {
    let error = result.expect_err("a RuntimeException");
    assert_eq!(DI_RUNTIME_EXCEPTION, error.class(), "{error}");
    assert_eq!(message, error.message());
}

#[test]
fn testProcess() {
    let mut container = container_builder("message_bus");
    let dummy_handler = here("DummyHandler");
    let missing = here("MissingArgumentTypeHandler");
    handler_tag(&mut container, &dummy_handler, Some(&dummy_handler), &[]);
    handler_tag(
        &mut container,
        &missing,
        Some(&missing),
        &[("handles", s(&fixture("SecondMessage")))],
    );
    container
        .register(&here("DummyReceiver"), Some(&here("DummyReceiver")))
        .unwrap()
        .add_tag("messenger.receiver", PhpArray::new());

    messenger_pass(&mut container).unwrap();

    assert!(!container.has_definition("messenger.middleware.debug.logging"));
    let mapping = handlers_mapping(&container, "message_bus");
    assert_eq!(2, mapping.len());

    assert_handler_descriptor(
        &container,
        &mapping,
        &fixture("DummyMessage"),
        &[H::Service(&dummy_handler)],
        &[],
    );
    assert_handler_descriptor(
        &container,
        &mapping,
        &fixture("SecondMessage"),
        &[H::Service(&missing)],
        &[],
    );

    let mut receivers = PhpArray::new();
    receivers.insert(
        Key::from(here("DummyReceiver").as_str()),
        reference(&here("DummyReceiver")),
    );
    assert!(phpunit_equals(
        &Value::Array(receivers),
        &argument(&container, "messenger.receiver_locator", 0)
    ));
}

#[test]
fn testFromTransportViaTagAttribute() {
    let mut container = container_builder("message_bus");
    let dummy_handler = here("DummyHandler");
    handler_tag(
        &mut container,
        &dummy_handler,
        Some(&dummy_handler),
        &[("from_transport", s("async")), ("method", s("__invoke"))],
    );

    messenger_pass(&mut container).unwrap();

    let mapping = handlers_mapping(&container, "message_bus");
    assert_eq!(1, mapping.len());
    assert_handler_descriptor(
        &container,
        &mapping,
        &fixture("DummyMessage"),
        &[H::Method(&dummy_handler, "__invoke")],
        &[map(&[("from_transport", s("async"))])],
    );
}

#[test]
fn testHandledMessageTypeResolvedWithMethodAndNoHandlesViaTagAttributes() {
    let mut container = container_builder("message_bus");
    let class = fixture("DummyHandlerWithCustomMethods");
    container
        .register(&class, Some(&class))
        .unwrap()
        .add_tag(
            "messenger.message_handler",
            map(&[("method", s("handleDummyMessage"))]),
        )
        .add_tag(
            "messenger.message_handler",
            map(&[("method", s("handleSecondMessage"))]),
        );

    messenger_pass(&mut container).unwrap();

    let mapping = handlers_mapping(&container, "message_bus");
    assert_handler_descriptor(
        &container,
        &mapping,
        &fixture("DummyMessage"),
        &[H::Method(&class, "handleDummyMessage")],
        &[],
    );
    assert_handler_descriptor(
        &container,
        &mapping,
        &fixture("SecondMessage"),
        &[H::Method(&class, "handleSecondMessage")],
        &[],
    );
}

#[test]
fn testTaggedMessageHandler() {
    let mut container = container_builder("message_bus");
    let class = fixture("TaggedDummyHandler");
    autoconfigured(&mut container, &class);

    attribute_passes(&mut container);
    messenger_pass(&mut container).unwrap();

    let mapping = handlers_mapping(&container, "message_bus");
    assert_eq!(3, mapping.len());
    assert_handler_descriptor(
        &container,
        &mapping,
        &fixture("DummyMessage"),
        &[H::Service(&class)],
        &[PhpArray::new()],
    );
    assert_handler_descriptor(
        &container,
        &mapping,
        &fixture("SecondMessage"),
        &[H::Method(&class, "handleSecondMessage")],
        &[],
    );
    assert_handler_descriptor(
        &container,
        &mapping,
        &fixture("ThirdMessage"),
        &[
            H::Method(&class, "handleThirdMessage"),
            H::Method(&class, "handleThirdMessage"),
        ],
        &[
            map(&[("from_transport", s("a"))]),
            map(&[("from_transport", s("b"))]),
        ],
    );
}

#[test]
fn testTaggedMessageHandlerWithUnionTypes() {
    let mut container = container_builder("message_bus");
    let class = fixture("TaggedDummyHandlerWithUnionTypes");
    autoconfigured(&mut container, &class);

    attribute_passes(&mut container);
    messenger_pass(&mut container).unwrap();

    let mapping = handlers_mapping(&container, "message_bus");
    assert_eq!(4, mapping.len());
    assert_handler_descriptor(
        &container,
        &mapping,
        &fixture("DummyMessage"),
        &[H::Service(&class)],
        &[PhpArray::new()],
    );
    assert_handler_descriptor(
        &container,
        &mapping,
        &fixture("SecondMessage"),
        &[H::Service(&class)],
        &[PhpArray::new()],
    );
    assert_handler_descriptor(
        &container,
        &mapping,
        &fixture("UnionTypeOneMessage"),
        &[H::Method(&class, "handleUnionTypeMessage")],
        &[],
    );
    assert_handler_descriptor(
        &container,
        &mapping,
        &fixture("UnionTypeTwoMessage"),
        &[H::Method(&class, "handleUnionTypeMessage")],
        &[],
    );
}

#[test]
fn testTaggedMessageHandlerWithStampArgument() {
    let mut container = container_builder("message_bus");
    let class = fixture("DummyHandlerWithStampArgument");
    autoconfigured(&mut container, &class);

    attribute_passes(&mut container);
    messenger_pass(&mut container).unwrap();

    let mapping = handlers_mapping(&container, "message_bus");
    assert_eq!(1, mapping.len());
    assert_handler_descriptor(
        &container,
        &mapping,
        &fixture("DummyMessage"),
        &[H::Service(&class)],
        &[PhpArray::new()],
    );
}

#[test]
fn testTaggedBatchMessageHandlerIsRegisteredOnce() {
    let mut container = container_builder("message_bus");
    container
        .register_for_autoconfiguration(BATCH_HANDLER_INTERFACE)
        .add_tag("messenger.message_handler", PhpArray::new());
    container.register_attribute_for_autoconfiguration_with_reflector(
        AsMessageHandler::CLASS,
        configurator(false),
        AttributeConfiguratorReflector::Typed(vec![
            "ReflectionClass".to_owned(),
            "ReflectionMethod".to_owned(),
        ]),
    );
    let class = here("TaggedDummyBatchHandler");
    autoconfigured(&mut container, &class);

    attribute_passes(&mut container);
    messenger_pass(&mut container).unwrap();

    let mapping = handlers_mapping(&container, "message_bus");
    assert_eq!(1, mapping.len());
    let references = descriptors(&mapping, &fixture("DummyMessage"));
    assert_eq!(1, references.len());

    let descriptor = container.get_definition(&references[0]).unwrap();
    assert_eq!(
        Value::Array(map(&[("from_transport", s("async"))])),
        descriptor.argument(1).unwrap()
    );
    let wrapper = Reference::from_value(&descriptor.argument(0).unwrap())
        .unwrap()
        .to_string();
    assert!(phpunit_equals(
        &Value::Array(PhpArray::list([reference(&class), s("__invoke")])),
        &argument(&container, &wrapper, 0)
    ));
}

#[test]
fn testHandlersOfTheSameClassAreAliasedByServiceId() {
    let mut container = container_builder("message_bus");
    let class = here("DummyHandler");
    handler_tag(&mut container, "handler_a", Some(&class), &[]);
    handler_tag(&mut container, "handler_b", Some(&class), &[]);

    messenger_pass(&mut container).unwrap();

    let mapping = handlers_mapping(&container, "message_bus");
    assert_handler_descriptor(
        &container,
        &mapping,
        &fixture("DummyMessage"),
        &[H::Service("handler_a"), H::Service("handler_b")],
        &[
            map(&[("alias", s("handler_a"))]),
            map(&[("alias", s("handler_b"))]),
        ],
    );
}

/// Two services of the class `DummyHandler` that handle `message_a` and
/// `message_b` are named after their ids.
#[rstest]
#[case::testHandlersOfTheSameClassHandlingDifferentMessagesAreAliased(
    "DummyMessage",
    "DummyMessageInterface"
)]
#[case::testHandlersOfTheSameClassHandlingAParentAndAChildClassAreAliased(
    "DummyMessage",
    "ChildDummyMessage"
)]
#[case::testHandlersOfTheSameClassHandlingUnrelatedInterfacesAreAliased(
    "DummyMessageInterfaceWithAttribute1",
    "DummyMessageInterfaceWithAttribute2"
)]
fn handlers_of_the_same_class_are_aliased(#[case] message_a: &str, #[case] message_b: &str) {
    let mut container = container_builder("message_bus");
    let class = here("DummyHandler");
    let handlers = [
        ("handler_a", fixture(message_a)),
        ("handler_b", fixture(message_b)),
    ];
    for (id, message) in &handlers {
        handler_tag(&mut container, id, Some(&class), &[("handles", s(message))]);
    }

    messenger_pass(&mut container).unwrap();

    let mapping = handlers_mapping(&container, "message_bus");
    for (id, message) in &handlers {
        assert_handler_descriptor(
            &container,
            &mapping,
            message,
            &[H::Service(id)],
            &[map(&[("alias", s(id))])],
        );
    }
}

/// `handler_a` handles `DummyMessage` and `DummyMessageInterface`.
fn handler_of_two_messages() -> ContainerBuilder {
    let mut container = container_builder("message_bus");
    let handles = |message: &str| tag(&[("handles", s(&fixture(message)))]);
    container
        .register("handler_a", Some(&here("DummyHandler")))
        .unwrap()
        .add_tag("messenger.message_handler", handles("DummyMessage"))
        .add_tag(
            "messenger.message_handler",
            handles("DummyMessageInterface"),
        );
    container
}

#[test]
fn testHandlerOfASharedClassIsAliasedOnEveryMessage() {
    let mut container = handler_of_two_messages();
    handler_tag(
        &mut container,
        "handler_b",
        Some(&here("DummyHandler")),
        &[("handles", s(&fixture("DummyMessage")))],
    );

    messenger_pass(&mut container).unwrap();

    let mapping = handlers_mapping(&container, "message_bus");
    let alias = |id: &str| map(&[("alias", s(id))]);
    assert_handler_descriptor(
        &container,
        &mapping,
        &fixture("DummyMessage"),
        &[H::Service("handler_a"), H::Service("handler_b")],
        &[alias("handler_a"), alias("handler_b")],
    );
    assert_handler_descriptor(
        &container,
        &mapping,
        &fixture("DummyMessageInterface"),
        &[H::Service("handler_a")],
        &[alias("handler_a")],
    );
}

#[test]
fn testHandlerOfAnUnsharedClassIsNotAliased() {
    let mut container = handler_of_two_messages();

    messenger_pass(&mut container).unwrap();

    let mapping = handlers_mapping(&container, "message_bus");
    for message in ["DummyMessage", "DummyMessageInterface"] {
        assert_handler_descriptor(
            &container,
            &mapping,
            &fixture(message),
            &[H::Service("handler_a")],
            &[],
        );
    }
}

#[test]
fn testHandlersOfTheSameClassHandlingUnrelatedClassesAreNotAliased() {
    let mut container = container_builder("message_bus");
    let class = here("DummyHandler");
    handler_tag(
        &mut container,
        "handler_a",
        Some(&class),
        &[("handles", s(&fixture("DummyMessage")))],
    );
    handler_tag(
        &mut container,
        "handler_b",
        Some(&class),
        &[("handles", s(&fixture("SecondMessage")))],
    );

    messenger_pass(&mut container).unwrap();

    let mapping = handlers_mapping(&container, "message_bus");
    assert_handler_descriptor(
        &container,
        &mapping,
        &fixture("DummyMessage"),
        &[H::Service("handler_a")],
        &[],
    );
    assert_handler_descriptor(
        &container,
        &mapping,
        &fixture("SecondMessage"),
        &[H::Service("handler_b")],
        &[],
    );
}

#[test]
fn testHandlersOfTheSameClassOnDifferentBusesAreNotAliased() {
    let mut container = container_builder("command_bus");
    bus(&mut container, "query_bus");
    let class = here("DummyHandler");
    handler_tag(
        &mut container,
        "handler_a",
        Some(&class),
        &[("bus", s("command_bus"))],
    );
    handler_tag(
        &mut container,
        "handler_b",
        Some(&class),
        &[("bus", s("query_bus"))],
    );

    messenger_pass(&mut container).unwrap();

    assert_handler_descriptor(
        &container,
        &handlers_mapping(&container, "command_bus"),
        &fixture("DummyMessage"),
        &[H::Service("handler_a")],
        &[map(&[("bus", s("command_bus"))])],
    );
    assert_handler_descriptor(
        &container,
        &handlers_mapping(&container, "query_bus"),
        &fixture("DummyMessage"),
        &[H::Service("handler_b")],
        &[map(&[("bus", s("query_bus"))])],
    );
}

#[test]
fn testUserDefinedHandlerAliasIsKept() {
    let mut container = container_builder("message_bus");
    let class = here("DummyHandler");
    handler_tag(
        &mut container,
        "handler_a",
        Some(&class),
        &[("alias", s("first"))],
    );
    handler_tag(&mut container, "handler_b", Some(&class), &[]);

    messenger_pass(&mut container).unwrap();

    let mapping = handlers_mapping(&container, "message_bus");
    assert_handler_descriptor(
        &container,
        &mapping,
        &fixture("DummyMessage"),
        &[H::Service("handler_a"), H::Service("handler_b")],
        &[
            map(&[("alias", s("first"))]),
            map(&[("alias", s("handler_b"))]),
        ],
    );
}

/// The command and query buses with the handle-message middleware and
/// their handlers, as `testProcessHandlersByBus()` and
/// `testItRegistersTheDebugCommand()` build them.
fn command_and_query_buses() -> ContainerBuilder {
    let mut container = container_builder("command_bus");
    bus(&mut container, "query_bus");
    container
        .register(
            "messenger.middleware.handle_message",
            Some(HANDLE_MESSAGE_MIDDLEWARE),
        )
        .unwrap()
        .add_argument(Value::Null)
        .set_abstract(true);
    let middleware = Value::Array(PhpArray::list([Value::Array(map(&[(
        "id",
        s("handle_message"),
    )]))]));
    container
        .set_parameter("command_bus.middleware", middleware.clone())
        .unwrap();
    container
        .set_parameter("query_bus.middleware", middleware)
        .unwrap();

    handler_tag(
        &mut container,
        &fixture("DummyCommandHandler"),
        None,
        &[("bus", s("command_bus"))],
    );
    handler_tag(
        &mut container,
        &fixture("DummyQueryHandler"),
        None,
        &[("bus", s("query_bus"))],
    );
    container
        .register(&fixture("MultipleBusesMessageHandler"), None)
        .unwrap()
        .add_tag(
            "messenger.message_handler",
            map(&[("bus", s("command_bus"))]),
        )
        .add_tag("messenger.message_handler", map(&[("bus", s("query_bus"))]));
    container
}

#[test]
fn testProcessHandlersByBus() {
    let mut container = command_and_query_buses();

    resolve_class(&mut container);
    messenger_pass(&mut container).unwrap();

    let command = handlers_mapping(&container, "command_bus");
    assert_handler_descriptor(
        &container,
        &command,
        &fixture("MultipleBusesMessage"),
        &[H::Service(&fixture("MultipleBusesMessageHandler"))],
        &[map(&[("bus", s("command_bus"))])],
    );
    assert_handler_descriptor(
        &container,
        &command,
        &fixture("DummyCommand"),
        &[H::Service(&fixture("DummyCommandHandler"))],
        &[map(&[("bus", s("command_bus"))])],
    );

    let query = handlers_mapping(&container, "query_bus");
    assert_handler_descriptor(
        &container,
        &query,
        &fixture("DummyQuery"),
        &[H::Service(&fixture("DummyQueryHandler"))],
        &[map(&[("bus", s("query_bus"))])],
    );
    assert_handler_descriptor(
        &container,
        &query,
        &fixture("MultipleBusesMessage"),
        &[H::Service(&fixture("MultipleBusesMessageHandler"))],
        &[map(&[("bus", s("query_bus"))])],
    );
}

#[test]
fn testProcessTagWithUnknownBus() {
    let mut container = container_builder("command_bus");
    handler_tag(
        &mut container,
        &fixture("DummyCommandHandler"),
        None,
        &[("bus", s("unknown_bus"))],
    );

    resolve_class(&mut container);
    expect_runtime(
        messenger_pass(&mut container),
        "Invalid handler service \"Symfony\\Component\\Messenger\\Tests\\Fixtures\\DummyCommandHandler\": bus \"unknown_bus\" specified on the tag \"messenger.message_handler\" does not exist (known ones are: \"command_bus\").",
    );
}

#[test]
fn testGetClassesFromTheAttribute() {
    let mut container = container_builder("message_bus");
    let multiple = here("HandlerWithMultipleMessages");
    let prioritized = here("PrioritizedHandler");
    autoconfigured(&mut container, &multiple);
    autoconfigured(&mut container, &prioritized);

    attribute_passes(&mut container);
    messenger_pass(&mut container).unwrap();

    let mapping = handlers_mapping(&container, "message_bus");
    assert_handler_descriptor(
        &container,
        &mapping,
        &fixture("DummyMessage"),
        &[H::Service(&multiple)],
        &[],
    );
    assert_handler_descriptor(
        &container,
        &mapping,
        &fixture("SecondMessage"),
        &[H::Service(&prioritized), H::Service(&multiple)],
        &[map(&[("priority", Value::Int(10))])],
    );
}

#[test]
fn testGetClassesAndMethodsAndPrioritiesFromTheAttribute() {
    let mut container = container_builder("message_bus");
    let methods = here("HandlerMappingMethods");
    let prioritized = here("PrioritizedHandler");
    autoconfigured(&mut container, &methods);
    autoconfigured(&mut container, &prioritized);

    attribute_passes(&mut container);
    messenger_pass(&mut container).unwrap();

    let mapping = handlers_mapping(&container, "message_bus");
    assert!(mapping.contains_key(&Key::from(fixture("DummyMessage").as_str())));
    assert!(mapping.contains_key(&Key::from(fixture("SecondMessage").as_str())));

    let dummy = descriptors(&mapping, &fixture("DummyMessage"));
    let dummy_handler = Reference::from_value(&argument(&container, &dummy[0], 0))
        .unwrap()
        .to_string();
    let definition = container.get_definition(&dummy_handler).unwrap();
    assert_eq!(Some("Closure".to_owned()), definition.class());
    assert!(phpunit_equals(
        &Value::Array(PhpArray::list([reference(&methods), s("dummyMethod")])),
        &definition.argument(0).unwrap()
    ));
    assert_eq!(list(&["Closure", "fromCallable"]), definition.factory());

    let second = descriptors(&mapping, &fixture("SecondMessage"));
    let second_handler = Reference::from_value(&argument(&container, &second[1], 0))
        .unwrap()
        .to_string();
    assert_eq!(
        Some(prioritized),
        container.get_definition(&second_handler).unwrap().class()
    );
}

#[test]
fn testRegisterAbstractHandler() {
    let mut container = container_builder("message_bus");
    container
        .register("message_bus", Some(MESSAGE_BUS_INTERFACE))
        .unwrap()
        .add_tag("messenger.bus", PhpArray::new())
        .set_argument(0, Value::Array(PhpArray::new()));
    let class = here("DummyHandler");
    container
        .register(&class, Some(&class))
        .unwrap()
        .set_abstract(true);
    container
        .set_definition("direct_child", Definition::child(&class))
        .unwrap()
        .set_abstract(true);
    container
        .set_definition("child", Definition::child("direct_child"))
        .unwrap()
        .add_tag("messenger.message_handler", PhpArray::new());

    messenger_pass(&mut container).unwrap();

    let mapping = handlers_mapping(&container, "message_bus");
    assert_handler_descriptor(
        &container,
        &mapping,
        &fixture("DummyMessage"),
        &[H::Service("child")],
        &[],
    );
}

#[test]
fn testThrowsExceptionIfTheHandlerClassDoesNotExist() {
    let mut container = container_builder("message_bus");
    container
        .register("message_bus", Some(MESSAGE_BUS_INTERFACE))
        .unwrap()
        .add_tag("messenger.bus", PhpArray::new());
    handler_tag(
        &mut container,
        "NonExistentHandlerClass",
        Some("NonExistentHandlerClass"),
        &[],
    );

    expect_runtime(
        messenger_pass(&mut container),
        "Invalid service \"NonExistentHandlerClass\": class \"NonExistentHandlerClass\" does not exist.",
    );
}

#[test]
fn testThrowsExceptionIfTheHandlerMethodDoesNotExist() {
    let mut container = container_builder("message_bus");
    container
        .register("message_bus", Some(MESSAGE_BUS_INTERFACE))
        .unwrap()
        .add_tag("messenger.bus", PhpArray::new());
    autoconfigured(&mut container, &here("HandlerMappingWithNonExistentMethod"));

    attribute_passes(&mut container);
    expect_runtime(
        messenger_pass(&mut container),
        "Invalid handler service \"Symfony\\Component\\Messenger\\Tests\\DependencyInjection\\HandlerMappingWithNonExistentMethod\": method \"Symfony\\Component\\Messenger\\Tests\\DependencyInjection\\HandlerMappingWithNonExistentMethod::dummyMethod()\" does not exist.",
    );
}

fn receiver(container: &mut ContainerBuilder, id: &str, class: &str, tag: PhpArray) {
    container
        .register(id, Some(class))
        .unwrap()
        .add_tag("messenger.receiver", tag);
}

#[test]
fn testItRegistersReceivers() {
    let mut container = container_builder("message_bus");
    container
        .register("message_bus", Some(MESSAGE_BUS_INTERFACE))
        .unwrap()
        .add_tag("messenger.bus", PhpArray::new());
    receiver(
        &mut container,
        AMQP_RECEIVER,
        AMQP_RECEIVER,
        map(&[("alias", s("amqp"))]),
    );

    messenger_pass(&mut container).unwrap();

    let mut expected = PhpArray::new();
    expected.insert(Key::from("amqp"), reference(AMQP_RECEIVER));
    expected.insert(Key::from(AMQP_RECEIVER), reference(AMQP_RECEIVER));
    assert!(phpunit_equals(
        &Value::Array(expected),
        &argument(&container, "messenger.receiver_locator", 0)
    ));
}

#[test]
fn testItRegistersReceiversWithoutTagName() {
    let mut container = container_builder("message_bus");
    container
        .register("message_bus", Some(MESSAGE_BUS_INTERFACE))
        .unwrap()
        .add_tag("messenger.bus", PhpArray::new());
    receiver(
        &mut container,
        AMQP_RECEIVER,
        AMQP_RECEIVER,
        PhpArray::new(),
    );

    messenger_pass(&mut container).unwrap();

    let mut expected = PhpArray::new();
    expected.insert(Key::from(AMQP_RECEIVER), reference(AMQP_RECEIVER));
    assert!(phpunit_equals(
        &Value::Array(expected),
        &argument(&container, "messenger.receiver_locator", 0)
    ));
}

fn consume_command(container: &mut ContainerBuilder, receiver_locator: Value) {
    container
        .register(
            "console.command.messenger_consume_messages",
            Some("Symfony\\Component\\Messenger\\Command\\ConsumeMessagesCommand"),
        )
        .unwrap()
        .set_arguments(PhpArray::list([
            Value::Null,
            receiver_locator,
            Value::Null,
            Value::Null,
            Value::Null,
            Value::Null,
            Value::Array(PhpArray::new()),
        ]));
}

#[test]
fn testItRegistersMultipleReceiversAndSetsTheReceiverNamesOnTheCommand() {
    let mut container = container_builder("message_bus");
    consume_command(&mut container, reference("messenger.receiver_locator"));
    receiver(
        &mut container,
        AMQP_RECEIVER,
        AMQP_RECEIVER,
        map(&[("alias", s("amqp"))]),
    );
    receiver(
        &mut container,
        DOCTRINE_RECEIVER,
        DOCTRINE_RECEIVER,
        map(&[("alias", s("doctrine")), ("priority", Value::Int(1))]),
    );
    receiver(
        &mut container,
        &here("DummyReceiver"),
        &here("DummyReceiver"),
        map(&[("alias", s("dummy"))]),
    );

    messenger_pass(&mut container).unwrap();

    assert_eq!(
        list(&["doctrine", "amqp", "dummy"]),
        argument(&container, "console.command.messenger_consume_messages", 4)
    );
}

#[test]
fn testItSetsTheReceiverNamesOnTheSetupTransportsCommand() {
    let mut container = container_builder("message_bus");
    container
        .register(
            "console.command.messenger_setup_transports",
            Some("Symfony\\Component\\Messenger\\Command\\SetupTransportsCommand"),
        )
        .unwrap()
        .set_arguments(PhpArray::list([
            reference("messenger.receiver_locator"),
            Value::Null,
        ]));
    receiver(
        &mut container,
        AMQP_RECEIVER,
        AMQP_RECEIVER,
        map(&[("alias", s("amqp"))]),
    );
    receiver(
        &mut container,
        DOCTRINE_RECEIVER,
        DOCTRINE_RECEIVER,
        map(&[("alias", s("doctrine")), ("priority", Value::Int(1))]),
    );
    receiver(
        &mut container,
        &here("DummyReceiver"),
        &here("DummyReceiver"),
        map(&[("alias", s("dummy"))]),
    );

    messenger_pass(&mut container).unwrap();

    assert_eq!(
        list(&["doctrine", "amqp", "dummy"]),
        argument(&container, "console.command.messenger_setup_transports", 1)
    );
}

#[test]
fn testOnlyConsumableTransportsAreAddedToConsumeCommand() {
    let mut container = bare_container();
    receiver(
        &mut container,
        "messenger.transport.async",
        &here("DummyReceiver"),
        map(&[("alias", s("async"))]),
    );
    receiver(
        &mut container,
        "messenger.transport.sync",
        &here("DummyReceiver"),
        map(&[("alias", s("sync")), ("is_consumable", Value::Bool(false))]),
    );
    container
        .register("messenger.receiver_locator", Some(SERVICE_LOCATOR))
        .unwrap()
        .set_arguments(PhpArray::list([Value::Array(PhpArray::new())]));
    consume_command(&mut container, Value::Null);

    messenger_pass(&mut container).unwrap();

    assert_eq!(
        list(&["async"]),
        argument(&container, "console.command.messenger_consume_messages", 4)
    );
}

#[test]
fn testItRegistersHandlersOnDifferentBuses() {
    let mut container = container_builder("event_bus");
    bus(&mut container, "command_bus");
    let class = here("HandlerOnSpecificBuses");
    autoconfigured(&mut container, &class);

    attribute_passes(&mut container);
    messenger_pass(&mut container).unwrap();

    assert_handler_descriptor(
        &container,
        &handlers_mapping(&container, "event_bus"),
        &fixture("DummyMessage"),
        &[H::Method(&class, "dummyMethodForEvents")],
        &[map(&[("bus", s("event_bus"))])],
    );
    assert_handler_descriptor(
        &container,
        &handlers_mapping(&container, "command_bus"),
        &fixture("DummyMessage"),
        &[H::Method(&class, "dummyMethodForCommands")],
        &[map(&[("bus", s("command_bus"))])],
    );
}

#[test]
fn testItThrowsAnExceptionOnUnknownBus() {
    let mut container = container_builder("message_bus");
    autoconfigured(&mut container, &here("HandlerOnUndefinedBus"));

    attribute_passes(&mut container);
    expect_runtime(
        messenger_pass(&mut container),
        "Invalid handler service \"Symfony\\Component\\Messenger\\Tests\\DependencyInjection\\HandlerOnUndefinedBus\": bus \"some_undefined_bus\" specified on the tag \"messenger.message_handler\" does not exist (known ones are: \"message_bus\").",
    );
}

#[test]
fn testUndefinedMessageClassForHandler() {
    let mut container = container_builder("message_bus");
    let class = here("UndefinedMessageHandler");
    handler_tag(&mut container, &class, Some(&class), &[]);

    expect_runtime(
        messenger_pass(&mut container),
        "Invalid handler service \"Symfony\\Component\\Messenger\\Tests\\DependencyInjection\\UndefinedMessageHandler\": class or interface \"Symfony\\Component\\Messenger\\Tests\\DependencyInjection\\UndefinedMessage\" used as argument type in method \"Symfony\\Component\\Messenger\\Tests\\DependencyInjection\\UndefinedMessageHandler::__invoke()\" not found.",
    );
}

#[test]
fn testUndefinedMessageClassForHandlerViaAttribute() {
    let mut container = container_builder("message_bus");
    autoconfigured(&mut container, &here("UndefinedMessageHandlerViaAttribute"));

    attribute_passes(&mut container);
    expect_runtime(
        messenger_pass(&mut container),
        "Invalid handler service \"Symfony\\Component\\Messenger\\Tests\\DependencyInjection\\UndefinedMessageHandlerViaAttribute\": class or interface \"Symfony\\Component\\Messenger\\Tests\\DependencyInjection\\UndefinedMessage\" used as argument type in method \"Symfony\\Component\\Messenger\\Tests\\DependencyInjection\\UndefinedMessageHandlerViaAttribute::__invoke()\" not found.",
    );
}

/// A container with the handler `name` tagged without options; the
/// pass's error.
fn tagged_handler_error(name: &str) -> Result<()> {
    let mut container = container_builder("message_bus");
    let class = here(name);
    handler_tag(&mut container, &class, Some(&class), &[]);
    messenger_pass(&mut container)
}

#[test]
fn testNotInvokableHandler() {
    expect_runtime(
        tagged_handler_error("NotInvokableHandler"),
        "Invalid handler service \"Symfony\\Component\\Messenger\\Tests\\DependencyInjection\\NotInvokableHandler\": class \"Symfony\\Component\\Messenger\\Tests\\DependencyInjection\\NotInvokableHandler\" must have an \"__invoke()\" method.",
    );
}

#[test]
fn testMissingArgumentHandler() {
    expect_runtime(
        tagged_handler_error("MissingArgumentHandler"),
        "Invalid handler service \"Symfony\\Component\\Messenger\\Tests\\DependencyInjection\\MissingArgumentHandler\": method \"Symfony\\Component\\Messenger\\Tests\\DependencyInjection\\MissingArgumentHandler::__invoke()\" requires at least one argument, first one being the message it handles.",
    );
}

#[test]
fn testMissingArgumentTypeHandler() {
    expect_runtime(
        tagged_handler_error("MissingArgumentTypeHandler"),
        "Invalid handler service \"Symfony\\Component\\Messenger\\Tests\\DependencyInjection\\MissingArgumentTypeHandler\": argument \"$message\" of method \"Symfony\\Component\\Messenger\\Tests\\DependencyInjection\\MissingArgumentTypeHandler::__invoke()\" must have a type-hint corresponding to the message class it handles.",
    );
}

#[test]
fn testBuiltinArgumentTypeHandler() {
    expect_runtime(
        tagged_handler_error("BuiltinArgumentTypeHandler"),
        "Invalid handler service \"Symfony\\Component\\Messenger\\Tests\\DependencyInjection\\BuiltinArgumentTypeHandler\": type-hint of argument \"$message\" in method \"Symfony\\Component\\Messenger\\Tests\\DependencyInjection\\BuiltinArgumentTypeHandler::__invoke()\" must be a class , \"string\" given.",
    );
}

#[test]
fn testUnionTypeArgumentsTypeHandler() {
    let mut container = container_builder("message_bus");
    let class = fixture("UnionTypeArgumentHandler");
    handler_tag(&mut container, &class, Some(&class), &[]);

    messenger_pass(&mut container).unwrap();

    let mapping = handlers_mapping(&container, "message_bus");
    assert_handler_descriptor(
        &container,
        &mapping,
        &fixture("ChildDummyMessage"),
        &[H::Service(&class)],
        &[],
    );
    assert_handler_descriptor(
        &container,
        &mapping,
        &fixture("DummyMessage"),
        &[H::Service(&class)],
        &[],
    );
}

#[test]
fn testUnionBuiltinArgumentTypeHandler() {
    let mut container = container_builder("message_bus");
    let class = fixture("UnionBuiltinTypeArgumentHandler");
    handler_tag(&mut container, &class, Some(&class), &[]);

    expect_runtime(
        messenger_pass(&mut container),
        &format!(
            "Invalid handler service \"{class}\": type-hint of argument \"$message\" in method \"{class}::__invoke()\" must be a class , \"string|int\" given."
        ),
    );
}

#[test]
fn testUnionBuiltinArgumentTypeHandlerWithCustomMethod() {
    let mut container = container_builder("message_bus");
    let class = here("UnionBuiltinTypeArgumentMethodHandler");
    handler_tag(
        &mut container,
        &class,
        Some(&class),
        &[("method", s("handle"))],
    );

    expect_runtime(
        messenger_pass(&mut container),
        &format!(
            "Invalid handler service \"{class}\": type-hint of argument \"$message\" in method \"{class}::handle()\" must be a class , \"string|int\" given."
        ),
    );
}

fn expect_no_intersection_type(class: &str, type_: &str) {
    let mut container = container_builder("message_bus");
    handler_tag(&mut container, class, Some(class), &[]);

    expect_runtime(
        messenger_pass(&mut container),
        &format!(
            "Invalid handler service \"{class}\": type-hint of argument \"$message\" in method \"{class}::__invoke()\" cannot be or contain an intersection type, \"{type_}\" given. Use the \"handles\" tag attribute to define the handled message class instead."
        ),
    );
}

#[test]
fn testIntersectionTypeArgumentHandler() {
    expect_no_intersection_type(
        &fixture("IntersectionTypeArgumentHandler"),
        &format!("{}&Countable", fixture("DummyMessageInterface")),
    );
}

#[test]
fn testDnfTypeArgumentHandler() {
    expect_no_intersection_type(
        &fixture("DnfTypeArgumentHandler"),
        &format!(
            "({}&Countable)|{}",
            fixture("DummyMessageInterface"),
            fixture("ChildDummyMessage")
        ),
    );
}

#[test]
fn testNeedsToHandleAtLeastOneMessage() {
    let mut container = container_builder("message_bus");
    autoconfigured(&mut container, &here("HandleNoMessageHandler"));

    attribute_passes(&mut container);

    expect_runtime(
        messenger_pass(&mut container),
        "Invalid handler service \"Symfony\\Component\\Messenger\\Tests\\DependencyInjection\\HandleNoMessageHandler\": method \"Symfony\\Component\\Messenger\\Tests\\DependencyInjection\\HandleNoMessageHandler::__invoke()\" requires at least one argument, first one being the message it handles.",
    );
}

#[test]
fn testRegistersTraceableBusesToCollector() {
    let mut container = container_builder("messenger.bus.foo");
    container
        .register(
            "data_collector.messenger",
            Some("Symfony\\Component\\Messenger\\DataCollector\\MessengerDataCollector"),
        )
        .unwrap();
    container.set_parameter("kernel.debug", true).unwrap();

    messenger_pass(&mut container).unwrap();

    assert!(container.has_definition("debug.traced.messenger.bus.foo"));
    let decorated = container
        .get_definition("debug.traced.messenger.bus.foo")
        .unwrap()
        .decorated_service()
        .unwrap()
        .to_array();
    assert_eq!(
        PhpArray::list([s("messenger.bus.foo"), Value::Null, Value::Int(0)]),
        decorated
    );
    let calls = container
        .get_definition("data_collector.messenger")
        .unwrap()
        .method_calls();
    let expected = PhpArray::list([Value::Array(PhpArray::list([
        s("registerBus"),
        Value::Array(PhpArray::list([
            s("messenger.bus.foo"),
            reference("debug.traced.messenger.bus.foo"),
        ])),
    ]))]);
    assert!(phpunit_equals(
        &Value::Array(expected),
        &Value::Array(calls)
    ));
}

#[test]
fn testRegistersMiddlewareFromServices() {
    let mut container = container_builder("messenger.bus.foo");
    let useless = here("UselessMiddleware");
    for id in [
        "middleware_with_factory",
        "middleware_with_factory_using_default",
    ] {
        container
            .register(id, Some(&useless))
            .unwrap()
            .add_argument(s("some_default"))
            .set_abstract(true);
    }
    container.register(&useless, Some(&useless)).unwrap();

    let arguments_2 = map(&[("index_0", s("baz"))]);
    let mut arguments_1 = map(&[("index_0", s("foo"))]);
    let _ = arguments_1.push(s("bar"));
    container
        .set_parameter(
            "messenger.bus.foo.middleware",
            Value::Array(PhpArray::list([
                Value::Array(map(&[("id", s(&useless))])),
                Value::Array(map(&[
                    ("id", s("middleware_with_factory")),
                    ("arguments", Value::Array(arguments_1)),
                ])),
                Value::Array(map(&[
                    ("id", s("middleware_with_factory")),
                    ("arguments", Value::Array(arguments_2.clone())),
                ])),
                Value::Array(map(&[("id", s("middleware_with_factory_using_default"))])),
            ])),
        )
        .unwrap();

    messenger_pass(&mut container).unwrap();
    ResolveChildDefinitionsPass::new()
        .process(&mut container)
        .unwrap();

    let first = "messenger.bus.foo.middleware.middleware_with_factory";
    assert!(container.has_definition(first));
    assert!(phpunit_equals(
        &list(&["foo", "bar"]),
        &Value::Array(container.get_definition(first).unwrap().arguments())
    ));

    let second = format!(
        "messenger.bus.foo.middleware.middleware_with_factory.{}",
        ContainerBuilder::hash(&Value::Array(arguments_2))
    );
    assert!(container.has_definition(&second));
    assert!(phpunit_equals(
        &list(&["baz"]),
        &Value::Array(container.get_definition(&second).unwrap().arguments())
    ));

    let default = "messenger.bus.foo.middleware.middleware_with_factory_using_default";
    assert!(container.has_definition(default));
    assert!(phpunit_equals(
        &list(&["some_default"]),
        &Value::Array(container.get_definition(default).unwrap().arguments())
    ));

    let middleware = IteratorArgument::from_value(&argument(&container, "messenger.bus.foo", 0))
        .unwrap()
        .values();
    let expected = PhpArray::list([
        reference(&useless),
        reference(first),
        reference(&second),
        reference(default),
    ]);
    assert!(phpunit_equals(
        &Value::Array(expected),
        &Value::Array(middleware)
    ));
    assert!(!container.has_parameter("messenger.bus.foo.middleware"));
}

#[test]
fn testCannotRegistersAnUndefinedMiddleware() {
    let mut container = container_builder("messenger.bus.foo");
    container
        .set_parameter(
            "messenger.bus.foo.middleware",
            Value::Array(PhpArray::list([Value::Array(map(&[
                ("id", s("not_defined_middleware")),
                ("arguments", Value::Array(PhpArray::new())),
            ]))])),
        )
        .unwrap();

    expect_runtime(
        messenger_pass(&mut container),
        "Invalid middleware: service \"not_defined_middleware\" not found.",
    );
}

#[test]
fn testMiddlewareFactoryDefinitionMustBeAbstract() {
    let mut container = container_builder("messenger.bus.foo");
    container
        .register(
            "not_an_abstract_definition",
            Some(&here("UselessMiddleware")),
        )
        .unwrap();
    container
        .set_parameter(
            "messenger.bus.foo.middleware",
            Value::Array(PhpArray::list([Value::Array(map(&[
                ("id", s("not_an_abstract_definition")),
                ("arguments", list(&["foo"])),
            ]))])),
        )
        .unwrap();

    expect_runtime(
        messenger_pass(&mut container),
        "Invalid middleware factory \"not_an_abstract_definition\": a middleware factory must be an abstract definition.",
    );
}

/// `[[$handler, $options]]`.
fn debug_handlers(handler: &str, bus: &str) -> Value {
    Value::Array(PhpArray::list([Value::Array(PhpArray::list([
        s(handler),
        Value::Array(map(&[("bus", s(bus))])),
    ]))]))
}

#[test]
fn testItRegistersTheDebugCommand() {
    let mut container = command_and_query_buses();
    bus(&mut container, "empty_bus");
    container
        .register(
            "console.command.messenger_debug",
            Some("Symfony\\Component\\Messenger\\Command\\DebugCommand"),
        )
        .unwrap()
        .add_argument(Value::Array(PhpArray::new()));

    resolve_class(&mut container);
    messenger_pass(&mut container).unwrap();

    let expected = map(&[
        (
            "command_bus",
            Value::Array(map(&[
                (
                    &fixture("DummyCommand"),
                    debug_handlers(&fixture("DummyCommandHandler"), "command_bus"),
                ),
                (
                    &fixture("MultipleBusesMessage"),
                    debug_handlers(&fixture("MultipleBusesMessageHandler"), "command_bus"),
                ),
            ])),
        ),
        (
            "query_bus",
            Value::Array(map(&[
                (
                    &fixture("DummyQuery"),
                    debug_handlers(&fixture("DummyQueryHandler"), "query_bus"),
                ),
                (
                    &fixture("MultipleBusesMessage"),
                    debug_handlers(&fixture("MultipleBusesMessageHandler"), "query_bus"),
                ),
            ])),
        ),
        ("empty_bus", Value::Array(PhpArray::new())),
    ]);
    let actual = argument(&container, "console.command.messenger_debug", 0);
    assert!(
        phpunit_equals(&Value::Array(expected), &actual),
        "{actual:?}"
    );
}

/// `messenger.signing_serializer` with this mapping as its third
/// argument: the configuration of Symfony 8.1.
fn signing_serializer(container: &mut ContainerBuilder, mapping: &[(&str, &[&str])]) {
    let mut array = PhpArray::new();
    for (message, serializers) in mapping {
        array.insert(Key::from(*message), list(serializers));
    }
    container
        .register("messenger.signing_serializer", None)
        .unwrap()
        .set_arguments(PhpArray::list([
            Value::Null,
            Value::Null,
            Value::Array(array),
        ]));
}

fn assert_signing_child(container: &ContainerBuilder, serializer: &str) {
    let child = container
        .get_definition(&format!(".signing.{serializer}"))
        .unwrap();
    assert!(child.is_child());
    assert_eq!(
        PhpArray::list([s(serializer), Value::Null, Value::Int(0)]),
        child.decorated_service().unwrap().to_array()
    );
}

#[test]
fn configured_mapping_creates_signing_serializer_children() {
    let mut container = container_builder("message_bus");
    container
        .register(
            "messenger.middleware.handle_message",
            Some(HANDLE_MESSAGE_MIDDLEWARE),
        )
        .unwrap()
        .set_abstract(true);
    handler_tag(
        &mut container,
        &here("DummyHandler"),
        None,
        &[("sign", Value::Bool(true))],
    );
    let dummy_message = fixture("DummyMessage");
    signing_serializer(
        &mut container,
        &[(&dummy_message, &["messenger.default_serializer"])],
    );

    resolve_class(&mut container);
    messenger_pass(&mut container).unwrap();

    assert_eq!(
        list(&[&dummy_message]),
        argument(&container, "messenger.signing_serializer", 2)
    );
    assert_signing_child(&container, "messenger.default_serializer");
}

#[test]
fn all_signed_messages_are_in_the_configured_signing_serializer() {
    let mut container = container_builder("message_bus");
    handler_tag(
        &mut container,
        &here("DummyHandler"),
        None,
        &[("sign", Value::Bool(true))],
    );
    handler_tag(
        &mut container,
        &fixture("DummyCommandHandler"),
        None,
        &[("sign", Value::Bool(true))],
    );
    let dummy_message = fixture("DummyMessage");
    signing_serializer(
        &mut container,
        &[(&dummy_message, &["messenger.default_serializer"])],
    );

    resolve_class(&mut container);
    messenger_pass(&mut container).unwrap();

    assert_eq!(
        list(&[&dummy_message, &fixture("DummyCommand")]),
        argument(&container, "messenger.signing_serializer", 2)
    );
}

#[test]
fn configured_mapping_decorates_all_serializers() {
    let mut container = container_builder("message_bus");
    handler_tag(
        &mut container,
        &here("DummyHandler"),
        None,
        &[("sign", Value::Bool(true))],
    );
    // SecondMessage is not signed on purpose; it is only in the mapping.
    let dummy_message = fixture("DummyMessage");
    signing_serializer(
        &mut container,
        &[
            (
                &dummy_message,
                &["messenger.serializer.one", "messenger.serializer.two"],
            ),
            (&fixture("SecondMessage"), &["messenger.serializer.three"]),
        ],
    );

    resolve_class(&mut container);
    messenger_pass(&mut container).unwrap();

    assert_eq!(
        list(&[&dummy_message]),
        argument(&container, "messenger.signing_serializer", 2)
    );
    for serializer in [
        "messenger.serializer.one",
        "messenger.serializer.two",
        "messenger.serializer.three",
    ] {
        assert_signing_child(&container, serializer);
    }
}

#[test]
fn testFailedCommandsRegisteredWithServiceLocatorArgumentReplaced() {
    let global = "global_failure_transport";
    let mut container = container_builder("message_bus");
    container
        .register(
            "console.command.messenger_failed_messages_retry",
            Some("Symfony\\Component\\Messenger\\Command\\FailedMessagesRetryCommand"),
        )
        .unwrap()
        .set_argument(0, s(global))
        .set_argument(1, Value::Null)
        .set_argument(2, reference("message_bus"));
    for (id, class) in [
        (
            "console.command.messenger_failed_messages_show",
            "FailedMessagesShowCommand",
        ),
        (
            "console.command.messenger_failed_messages_remove",
            "FailedMessagesRetryCommand",
        ),
    ] {
        container
            .register(
                id,
                Some(&format!("Symfony\\Component\\Messenger\\Command\\{class}")),
            )
            .unwrap()
            .set_argument(0, s(global))
            .set_argument(1, Value::Null);
    }

    messenger_pass(&mut container).unwrap();

    for id in [
        "console.command.messenger_failed_messages_retry",
        "console.command.messenger_failed_messages_show",
        "console.command.messenger_failed_messages_remove",
    ] {
        assert!(!argument(&container, id, 1).is_null(), "{id}");
    }
}

#[test]
fn configured_signing_serializer_is_removed_without_signed_handlers() {
    let mut container = container_builder("message_bus");
    handler_tag(&mut container, &here("DummyHandler"), None, &[]);
    signing_serializer(
        &mut container,
        &[(&fixture("DummyMessage"), &["messenger.default_serializer"])],
    );

    resolve_class(&mut container);
    messenger_pass(&mut container).unwrap();

    assert!(!container.has_definition("messenger.signing_serializer"));
}

/// `registerSigningSerializers($container)`.
fn register_signing_serializers(container: &mut ContainerBuilder) {
    container
        .register("messenger.signing_serializer", Some(SIGNING_SERIALIZER))
        .unwrap()
        .set_abstract(true)
        .set_arguments(PhpArray::list([
            Value::Null,
            s("signing-key"),
            s("sha256"),
            Value::Bool(false),
        ]));
    container
        .register(SIGNED_MESSAGE_TYPES, Some(SIGNING_SERIALIZER))
        .unwrap()
        .set_abstract(true)
        .set_factory(list(&[SIGNING_SERIALIZER, "forMessageTypes"]))
        .set_arguments(PhpArray::list([
            Value::Null,
            s("signing-key"),
            Value::Array(PhpArray::new()),
            s("sha256"),
        ]));
    for (id, parent) in [
        (ASYNC_SIGNING_SERIALIZER, SIGNED_MESSAGE_TYPES),
        (SIGNED_SIGNING_SERIALIZER, "messenger.signing_serializer"),
    ] {
        let child = Definition::child(parent);
        child
            .replace_argument(0, reference("messenger.default_serializer"))
            .unwrap();
        container.set_definition(id, child).unwrap();
    }
}

const SIGNED_MESSAGE_TYPES: &str = ".messenger.signing_serializer.message_types";
const ASYNC_SIGNING_SERIALIZER: &str = ".messenger.transport.async.signing_serializer";
const SIGNED_SIGNING_SERIALIZER: &str = ".messenger.transport.signed.signing_serializer";

fn parent_of(container: &ContainerBuilder, id: &str) -> Option<String> {
    container.get_definition(id).unwrap().parent()
}

fn assert_signs_nothing(container: &ContainerBuilder) {
    assert!(!container.has_definition(ASYNC_SIGNING_SERIALIZER));
    assert_eq!(
        "messenger.default_serializer",
        container
            .get_alias(ASYNC_SIGNING_SERIALIZER)
            .unwrap()
            .to_string()
    );
    assert_eq!(
        Some("messenger.signing_serializer".to_owned()),
        parent_of(container, SIGNED_SIGNING_SERIALIZER)
    );
    assert_eq!(
        Value::Array(PhpArray::new()),
        argument(container, SIGNED_MESSAGE_TYPES, 2)
    );
}

#[test]
fn testKeepsTheSigningSerializersOfTransportsWhenAMessageTypeRequiresASignature() {
    let mut container = container_builder("message_bus");
    container
        .register(
            "messenger.middleware.handle_message",
            Some(HANDLE_MESSAGE_MIDDLEWARE),
        )
        .unwrap()
        .set_abstract(true);
    handler_tag(
        &mut container,
        &here("DummyHandler"),
        None,
        &[("sign", Value::Bool(true))],
    );
    register_signing_serializers(&mut container);

    resolve_class(&mut container);
    messenger_pass(&mut container).unwrap();

    assert_eq!(
        list(&[&fixture("DummyMessage")]),
        argument(&container, SIGNED_MESSAGE_TYPES, 2)
    );
    assert!(parent_of(&container, ASYNC_SIGNING_SERIALIZER).is_some());
    assert_eq!(
        Some("messenger.signing_serializer".to_owned()),
        parent_of(&container, SIGNED_SIGNING_SERIALIZER)
    );
    assert_eq!(
        PhpArray::list([
            Value::Null,
            s("signing-key"),
            s("sha256"),
            Value::Bool(false)
        ]),
        PhpArray::list(
            container
                .get_definition("messenger.signing_serializer")
                .unwrap()
                .arguments()
                .values()
                .cloned()
        )
    );
}

#[test]
fn testAllSignedMessagesAreMapped() {
    let mut container = container_builder("message_bus");
    for handler in [here("DummyHandler"), fixture("DummyCommandHandler")] {
        handler_tag(
            &mut container,
            &handler,
            None,
            &[("sign", Value::Bool(true))],
        );
    }
    register_signing_serializers(&mut container);

    resolve_class(&mut container);
    messenger_pass(&mut container).unwrap();

    assert_eq!(
        list(&[&fixture("DummyMessage"), &fixture("DummyCommand")]),
        argument(&container, SIGNED_MESSAGE_TYPES, 2)
    );
}

#[test]
fn testReplacesTheSigningSerializersThatHaveNothingToSignWithTheirInnerSerializer() {
    let mut container = container_builder("message_bus");
    handler_tag(&mut container, &here("DummyHandler"), None, &[]);
    register_signing_serializers(&mut container);

    resolve_class(&mut container);
    messenger_pass(&mut container).unwrap();

    assert_signs_nothing(&container);
}

#[test]
fn testAHandlerOfEveryMessageThatAsksForASignatureDoesNotMakeTransportsSignEveryMessage() {
    let mut container = container_builder("message_bus");
    let handler = here("MissingArgumentTypeHandler");
    handler_tag(
        &mut container,
        &handler,
        Some(&handler),
        &[("handles", s("*")), ("sign", Value::Bool(true))],
    );
    register_signing_serializers(&mut container);

    messenger_pass(&mut container).unwrap();

    assert_signs_nothing(&container);
}

/// `messenger.transport.symfony_serializer` and the message resources.
fn type_mapping_container(messages: &[(&str, PhpArray, bool)]) -> ContainerBuilder {
    let mut container = container_builder("message_bus");
    container
        .register("messenger.transport.symfony_serializer", Some(SERIALIZER))
        .unwrap()
        .set_arguments(PhpArray::list([
            Value::Null,
            s("json"),
            Value::Array(PhpArray::new()),
            Value::Array(PhpArray::new()),
        ]));
    for (class, tag, is_abstract) in messages {
        container
            .register(class, Some(class))
            .unwrap()
            .set_abstract(*is_abstract)
            .add_tag("container.excluded", PhpArray::new())
            .add_tag("messenger.message", tag.clone());
    }
    container
}

fn type_map(container: &ContainerBuilder) -> Value {
    argument(container, "messenger.transport.symfony_serializer", 3)
}

#[test]
fn testItRegistersTypeMappingFromMessageTag() {
    let mut container = type_mapping_container(&[(
        "App\\Message\\MyMessage",
        map(&[("serializedTypeName", s("my.custom.type"))]),
        false,
    )]);

    messenger_pass(&mut container).unwrap();

    assert_eq!(
        Value::Array(map(&[("my.custom.type", s("App\\Message\\MyMessage"))])),
        type_map(&container)
    );
}

#[test]
fn testItRegistersMultipleTypeMappingsFromMessageTags() {
    let mut container = type_mapping_container(&[
        ("App\\Message\\AbstractMessage", PhpArray::new(), true),
        (
            "App\\Message\\MessageA",
            map(&[("serializedTypeName", s("type.a"))]),
            false,
        ),
        (
            "App\\Message\\MessageB",
            map(&[("serializedTypeName", s("type.b"))]),
            false,
        ),
    ]);

    messenger_pass(&mut container).unwrap();

    assert_eq!(
        Value::Array(map(&[
            ("type.a", s("App\\Message\\MessageA")),
            ("type.b", s("App\\Message\\MessageB")),
        ])),
        type_map(&container)
    );
}

/// The type mapping of `App\Message\MyMessage`, tagged with these aliases.
fn aliased_message(name: Option<&str>, aliases: Value) -> ContainerBuilder {
    let mut tag = PhpArray::new();
    if let Some(name) = name {
        tag.insert("serializedTypeName", s(name));
    }
    tag.insert("serializedTypeNameAliases", aliases);
    type_mapping_container(&[("App\\Message\\MyMessage", tag, false)])
}

fn assert_type_map(mut container: ContainerBuilder, names: &[&str]) {
    messenger_pass(&mut container).unwrap();

    let entries: Vec<_> = names
        .iter()
        .map(|name| (*name, s("App\\Message\\MyMessage")))
        .collect();
    assert_eq!(Value::Array(map(&entries)), type_map(&container));
}

#[test]
fn testItRegistersTypeMappingWithSerializedTypeNameAliases() {
    assert_type_map(
        aliased_message(
            Some("my.custom.type"),
            list(&["my.legacy.type", "MyMessage"]),
        ),
        &["my.legacy.type", "MyMessage", "my.custom.type"],
    );
}

#[test]
fn testItThrowsExceptionOnDuplicateSerializedTypeNameAlias() {
    let mut container = type_mapping_container(&[
        (
            "App\\Message\\MessageA",
            map(&[("serializedTypeName", s("my.duplicate.type"))]),
            false,
        ),
        (
            "App\\Message\\MessageB",
            map(&[
                ("serializedTypeName", s("type.b")),
                ("serializedTypeNameAliases", list(&["my.duplicate.type"])),
            ]),
            false,
        ),
    ]);

    expect_runtime(
        messenger_pass(&mut container),
        "The serialized type name \"my.duplicate.type\" is already mapped to class \"App\\Message\\MessageA\", cannot map it to \"App\\Message\\MessageB\" as well. Each serialized type must be unique.",
    );
}

#[test]
fn testItThrowsExceptionOnAliasShadowingAnotherMessageClass() {
    let mut container = type_mapping_container(&[
        ("App\\Message\\MessageA", PhpArray::new(), false),
        (
            "App\\Message\\MessageB",
            map(&[
                ("serializedTypeName", s("type.b")),
                (
                    "serializedTypeNameAliases",
                    list(&["App\\Message\\MessageA"]),
                ),
            ]),
            false,
        ),
    ]);

    expect_runtime(
        messenger_pass(&mut container),
        "The serialized type name \"App\\Message\\MessageA\" set on class \"App\\Message\\MessageB\" is the name of another message class, which uses it as its own serialized type.",
    );
}

#[test]
fn testItAllowsAMessageToAliasItsOwnClassName() {
    assert_type_map(
        aliased_message(Some("my.custom.type"), list(&["App\\Message\\MyMessage"])),
        &["App\\Message\\MyMessage", "my.custom.type"],
    );
}

#[test]
fn testItThrowsExceptionOnNonArraySerializedTypeNameAliases() {
    expect_runtime(
        messenger_pass(&mut aliased_message(
            Some("my.custom.type"),
            s("my.legacy.type"),
        )),
        "The \"serializedTypeNameAliases\" attribute of the \"messenger.message\" tag of class \"App\\Message\\MyMessage\" must be an array of strings, \"string\" given.",
    );
}

#[test]
fn testItThrowsExceptionOnSerializedTypeNameAliasesWithoutSerializedTypeName() {
    expect_runtime(
        messenger_pass(&mut aliased_message(None, list(&["my.legacy.type"]))),
        "A serialized type name must be set on class \"App\\Message\\MyMessage\" to use serialized type name aliases.",
    );
}

#[test]
fn testItIgnoresMessageTagWithoutSerializedTypeName() {
    let mut container =
        type_mapping_container(&[("App\\Message\\MyMessage", PhpArray::new(), false)]);

    messenger_pass(&mut container).unwrap();

    assert_eq!(Value::Array(PhpArray::new()), type_map(&container));
}

#[test]
fn testItThrowsExceptionOnDuplicateSerializedTypeName() {
    let mut container = type_mapping_container(&[
        (
            "App\\Message\\MessageA",
            map(&[("serializedTypeName", s("my.duplicate.type"))]),
            false,
        ),
        (
            "App\\Message\\MessageB",
            map(&[("serializedTypeName", s("my.duplicate.type"))]),
            false,
        ),
    ]);

    let error = messenger_pass(&mut container).expect_err("a RuntimeException");
    assert_eq!(DI_RUNTIME_EXCEPTION, error.class());
    assert!(error.message().contains(
        "The serialized type name \"my.duplicate.type\" is already mapped to class \"App\\Message\\MessageA\", cannot map it to \"App\\Message\\MessageB\" as well. Each serialized type must be unique."
    ));
}

#[test]
fn testItThrowsExceptionOnSerializedTypeNameShadowingAnotherMessageClass() {
    let mut container = type_mapping_container(&[
        ("App\\Message\\MessageA", PhpArray::new(), false),
        (
            "App\\Message\\MessageB",
            map(&[("serializedTypeName", s("App\\Message\\MessageA"))]),
            false,
        ),
    ]);

    expect_runtime(
        messenger_pass(&mut container),
        "The serialized type name \"App\\Message\\MessageA\" set on class \"App\\Message\\MessageB\" is the name of another message class, which uses it as its own serialized type.",
    );
}

#[test]
fn testItAllowsAMessageToUseItsOwnClassNameAsSerializedTypeName() {
    let mut container = type_mapping_container(&[(
        "App\\Message\\MyMessage",
        map(&[("serializedTypeName", s("App\\Message\\MyMessage"))]),
        false,
    )]);

    messenger_pass(&mut container).unwrap();

    assert_eq!(
        Value::Array(map(&[(
            "App\\Message\\MyMessage",
            s("App\\Message\\MyMessage")
        )])),
        type_map(&container)
    );
}

#[test]
fn testItDoesNotFailWhenSerializerServiceIsNotRegistered() {
    let mut container = container_builder("message_bus");
    container
        .register("App\\Message\\MyMessage", Some("App\\Message\\MyMessage"))
        .unwrap()
        .add_tag("container.excluded", PhpArray::new())
        .add_tag(
            "messenger.message",
            map(&[("serializedTypeName", s("my.custom.type"))]),
        );

    messenger_pass(&mut container).unwrap();

    assert!(!container.has_definition("messenger.transport.symfony_serializer"));
}
