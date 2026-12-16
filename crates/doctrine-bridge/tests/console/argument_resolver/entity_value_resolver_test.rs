//! Port of Symfony\Bridge\Doctrine\Tests\Console\ArgumentResolver\EntityValueResolverTest.
//!
//! `createMember()` evaluates an anonymous command whose `__invoke()` has
//! the parameter: here the parameter is declared ([`Parameter`]), with
//! the attributes the evaluated code has. `mapEntityToString()` always
//! writes `stripNull: true` (`false !== null`), so the declared
//! `#[MapEntity]` has it too. PHPUnit's mocks are the ones of
//! [`crate::entity_resolver_mocks`].
//!
//! Upstream: symfony/doctrine-bridge Tests/Console/ArgumentResolver/EntityValueResolverTest.php

use std::sync::Arc;

use php_value::{Key, Object, PhpArray, Value, php_array};
use rstest::rstest;
use symfony_console::argument_resolver::value_resolver::value_resolver_interface::ValueResolverInterface;
use symfony_console::attribute::argument::Argument;
use symfony_console::attribute::option::Option as OptionAttribute;
use symfony_console::attribute::reflection::reflection_member::{
    FunctionSource, MemberAttribute, Parameter, ReflectionMember,
};
use symfony_console::exception::{ConsoleError, Result};
use symfony_console::input::input::Input;
use symfony_console::input::input_argument::InputArgument;
use symfony_console::input::input_definition::{InputDefinition, Item};
use symfony_console::input::input_option::{InputOption, VALUE_REQUIRED};
use symfony_doctrine_bridge::argument_resolver::console::entity_value_resolver::{
    EntityValueResolver, InputObject,
};
use symfony_doctrine_bridge::argument_resolver::entity_value_resolver::ExpressionEvaluator;
use symfony_doctrine_bridge::attribute::map_entity::{MAP_ENTITY, MapEntity};
use symfony_doctrine_bridge::form::values::ObjectRepositoryObject;

use crate::entity_resolver_mocks::{
    MockManager, MockRepository, create_registry, language, map_entity, same, std_class,
};

const NEAR_MISS: &str =
    "Symfony\\Component\\Console\\ArgumentResolver\\Exception\\NearMissValueResolverException";
const RUNTIME_EXCEPTION: &str = "Symfony\\Component\\Console\\Exception\\RuntimeException";

fn resolver(manager: Option<Arc<MockManager>>) -> EntityValueResolver {
    resolver_with_language(manager, None)
}

fn resolver_with_language(
    manager: Option<Arc<MockManager>>,
    language: Option<ExpressionEvaluator>,
) -> EntityValueResolver {
    EntityValueResolver::new(
        create_registry(manager),
        language,
        MapEntity::default(),
        Vec::new(),
    )
}

/// `new ArrayInput($parameters, new InputDefinition($items))`.
fn input(parameters: PhpArray, items: Vec<Item>) -> Input {
    Input::array(parameters, Some(InputDefinition::new(items).unwrap())).unwrap()
}

/// `new InputArgument($name)`.
fn argument(name: &str) -> Item {
    InputArgument::simple(name, None, "").unwrap().into()
}

/// `new InputOption($name, null, InputOption::VALUE_REQUIRED)`.
fn option(name: &str) -> Item {
    InputOption::simple(name, None, Some(VALUE_REQUIRED), "")
        .unwrap()
        .into()
}

/// How `createMember()` declares the parameter.
#[derive(Clone, Copy, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "createMember()'s bool parameters"
)]
struct Member {
    nullable: bool,
    without_argument: bool,
    as_option: bool,
}

/// `createMember($name, $type, $entity, ...)`: the parameter of the
/// anonymous command's `__invoke()`. `entity` are the arguments of
/// `new MapEntity()`; `stripNull: true` is added as
/// `mapEntityToString()` does.
fn create_member(name: &str, class: &str, entity: &[(&str, Value)], member: Member) -> Parameter {
    let nullable = if member.nullable || member.as_option {
        "?"
    } else {
        ""
    };
    let mut parameter = Parameter::new(name).typed(&format!("{nullable}{class}"));
    if member.as_option {
        parameter = parameter
            .optional(Value::Null)
            .with(OptionAttribute::default());
    } else if !member.without_argument {
        parameter = parameter.with(Argument::default());
    }
    let mut arguments = entity.to_vec();
    arguments.push(("stripNull", Value::Bool(true)));
    parameter.with(MemberAttribute::Other {
        class: MAP_ENTITY.to_owned(),
        object: map_entity(&arguments).object(),
    })
}

/// The `__invoke()` of an anonymous class.
fn invoke() -> FunctionSource {
    FunctionSource {
        name: "__invoke".to_owned(),
        class: Some("class@anonymous".to_owned()),
        ..FunctionSource::default()
    }
}

/// `iterator_to_array($resolver->resolve($name, $input, $member))`.
fn resolve(
    resolver: &EntityValueResolver,
    name: &str,
    input: &Input,
    parameter: &Parameter,
) -> Result<Vec<Value>> {
    resolver.resolve(name, input, &ReflectionMember::new(parameter, &invoke()))
}

/// The class and the message of what `resolve()` threw.
fn error(result: Result<Vec<Value>>) -> (String, String) {
    let error: ConsoleError = result.expect_err("an exception");
    (error.class().to_owned(), error.message().to_owned())
}

/// A repository whose `find()` gives `found`.
fn finding(found: Option<Object>) -> MockRepository {
    MockRepository {
        find: Some(Box::new(move |_| Ok(found.clone()))),
        ..MockRepository::default()
    }
}

/// A repository whose `findOneBy()` gives `found`.
fn finding_one_by(found: Object) -> MockRepository {
    MockRepository {
        find_one_by: Some(Box::new(move |_| Ok(Some(Object::clone(&found))))),
        ..MockRepository::default()
    }
}

#[rstest]
fn testResolveWithoutArgumentAttribute() {
    let resolver = resolver(Some(Arc::new(MockManager::default())));
    let input = input(php_array!["entity" => 1], vec![argument("entity")]);
    // Without #[Argument] attribute, resolver should return []
    let member = create_member(
        "entity",
        "stdClass",
        &[],
        Member {
            without_argument: true,
            ..Member::default()
        },
    );

    assert!(same(
        &[],
        &resolve(&resolver, "entity", &input, &member).unwrap()
    ));
}

#[rstest]
fn testResolveWithoutManager() {
    let resolver = resolver(None);
    let input = input(php_array!["entity" => 1], vec![argument("entity")]);
    let member = create_member("entity", "stdClass", &[], Member::default());

    assert!(same(
        &[],
        &resolve(&resolver, "entity", &input, &member).unwrap()
    ));
}

#[rstest]
fn testResolveWithNoIdAndDataOptional() {
    let resolver = resolver(Some(Arc::new(MockManager::default())));
    let input = input(PhpArray::new(), vec![argument("entity")]);
    let member = create_member(
        "entity",
        "stdClass",
        &[],
        Member {
            nullable: true,
            ..Member::default()
        },
    );

    let (class, message) = error(resolve(&resolver, "entity", &input, &member));

    assert_eq!(
        (
            class.as_str(),
            message.contains("Cannot find mapping for \"stdClass\"")
        ),
        (NEAR_MISS, true)
    );
}

#[rstest]
fn testResolveById() {
    let object = std_class();
    let (manager, repository) = MockManager::with_repository(finding(Some(Object::clone(&object))));
    let resolver = resolver(Some(Arc::clone(&manager)));
    let input = input(php_array!["entity" => 1], vec![argument("entity")]);
    let member = create_member("entity", "stdClass", &[], Member::default());

    let result = resolve(&resolver, "entity", &input, &member).unwrap();

    assert!(
        same(&[Value::Object(object)], &result)
            && same(&[Value::Int(1)], &repository.find_calls())
            && manager.get_repository_calls() == ["stdClass"]
    );
}

#[rstest]
fn testResolveByIdWithCustomName() {
    let object = std_class();
    let (manager, repository) = MockManager::with_repository(finding(Some(Object::clone(&object))));
    let resolver = resolver(Some(Arc::clone(&manager)));
    let input = input(php_array!["user-id" => 5], vec![argument("user-id")]);
    let member = create_member(
        "entity",
        "stdClass",
        &[("id", Value::from("userId"))],
        Member::default(),
    );

    let result = resolve(&resolver, "entity", &input, &member).unwrap();

    assert!(
        same(&[Value::Object(object)], &result)
            && same(&[Value::Int(5)], &repository.find_calls())
            && manager.get_repository_calls() == ["stdClass"]
    );
}

#[rstest]
fn testResolveByMapping() {
    let object = std_class();
    let (manager, repository) =
        MockManager::with_repository(finding_one_by(Object::clone(&object)));
    let resolver = resolver(Some(Arc::clone(&manager)));
    let input = input(php_array!["name" => "foo"], vec![argument("name")]);
    let member = create_member(
        "entity",
        "stdClass",
        &[("mapping", Value::Array(php_array!["name"]))],
        Member::default(),
    );

    let result = resolve(&resolver, "entity", &input, &member).unwrap();

    assert!(
        same(&[Value::Object(object)], &result)
            && repository.find_one_by_calls() == [php_array!["name" => "foo"]]
            && manager.get_repository_calls() == ["stdClass"]
    );
}

#[rstest]
fn testResolveNotFoundThrowsException() {
    let (manager, repository) = MockManager::with_repository(finding(None));
    let resolver = resolver(Some(Arc::clone(&manager)));
    let input = input(php_array!["entity" => 1], vec![argument("entity")]);
    let member = create_member("entity", "stdClass", &[], Member::default());

    let (class, message) = error(resolve(&resolver, "entity", &input, &member));

    assert_eq!(
        (
            class.as_str(),
            message.contains("\"stdClass\" object not found"),
            repository.find_calls(),
            manager.get_repository_calls()
        ),
        (
            RUNTIME_EXCEPTION,
            true,
            vec![Value::Int(1)],
            vec!["stdClass".to_owned()]
        )
    );
}

#[rstest]
fn testResolveNotFoundReturnsNullWhenNullable() {
    let (manager, repository) = MockManager::with_repository(finding(None));
    let resolver = resolver(Some(Arc::clone(&manager)));
    let input = input(php_array!["entity" => 1], vec![argument("entity")]);
    let member = create_member(
        "entity",
        "stdClass",
        &[],
        Member {
            nullable: true,
            ..Member::default()
        },
    );

    let result = resolve(&resolver, "entity", &input, &member).unwrap();

    assert!(
        same(&[Value::Null], &result)
            && same(&[Value::Int(1)], &repository.find_calls())
            && manager.get_repository_calls() == ["stdClass"]
    );
}

#[rstest]
fn testResolveWithExpression() {
    let object = std_class();
    let found = Object::clone(&object);
    let (manager, repository) = MockManager::with_repository(MockRepository::default());
    let (language, calls) = language(move || Ok(Value::Object(Object::clone(&found))));
    let resolver = resolver_with_language(Some(Arc::clone(&manager)), Some(language));
    let input = input(php_array!["entity" => 1], vec![argument("entity")]);
    let member = create_member(
        "entity",
        "stdClass",
        &[(
            "expr",
            Value::from("repository.findOneByCustomMethod(entity)"),
        )],
        Member::default(),
    );

    let result = resolve(&resolver, "entity", &input, &member).unwrap();

    let calls = calls.lock().unwrap();
    let variables = &calls[0].1;
    let repository_ok = variables
        .get(&Key::from("repository"))
        .and_then(ObjectRepositoryObject::repository)
        .is_some_and(|got| std::ptr::addr_eq(Arc::as_ptr(&got), Arc::as_ptr(&repository)));
    // `with()` compares with `==`: the input is an equal object.
    let input_ok = variables
        .get(&Key::from("input"))
        .and_then(InputObject::input)
        .is_some_and(|got| *got == input);
    let entity_ok = variables
        .get(&Key::from("entity"))
        .is_some_and(|entity| entity.identical(&Value::Int(1)));
    assert!(
        same(&[Value::Object(object)], &result)
            && repository.find_calls().is_empty()
            && manager.get_repository_calls() == ["stdClass"]
            && calls.len() == 1
            && calls[0].0 == "repository.findOneByCustomMethod(entity)"
            && repository_ok
            && input_ok
            && entity_ok
            && variables.len() == 3
    );
}

#[rstest]
fn testResolveWithStripNull() {
    let manager = Arc::new(MockManager::default());
    let resolver = resolver(Some(Arc::clone(&manager)));
    let input = input(
        php_array!["entity" => Value::Null],
        vec![argument("entity")],
    );
    let member = create_member(
        "entity",
        "stdClass",
        &[("mapping", Value::Array(php_array!["entity"]))],
        Member {
            nullable: true,
            ..Member::default()
        },
    );

    let (class, _) = error(resolve(&resolver, "entity", &input, &member));

    assert_eq!(
        (class.as_str(), manager.get_repository_calls()),
        (NEAR_MISS, Vec::<String>::new())
    );
}

#[rstest]
fn testAlreadyResolved() {
    let resolver = resolver(Some(Arc::new(MockManager::default())));
    let input = input(
        php_array!["entity" => Value::Object(std_class())],
        vec![argument("entity")],
    );
    let member = create_member("entity", "stdClass", &[], Member::default());

    assert!(same(
        &[],
        &resolve(&resolver, "entity", &input, &member).unwrap()
    ));
}

#[rstest]
fn testResolveByIdFromOption() {
    let object = std_class();
    let (manager, repository) = MockManager::with_repository(finding(Some(Object::clone(&object))));
    let resolver = resolver(Some(Arc::clone(&manager)));
    let input = input(php_array!["--entity" => 1], vec![option("entity")]);
    let member = create_member(
        "entity",
        "stdClass",
        &[],
        Member {
            as_option: true,
            ..Member::default()
        },
    );

    let result = resolve(&resolver, "entity", &input, &member).unwrap();

    assert!(
        same(&[Value::Object(object)], &result)
            && same(&[Value::Int(1)], &repository.find_calls())
            && manager.get_repository_calls() == ["stdClass"]
    );
}

#[rstest]
fn testResolveByIdFromOptionWithCustomName() {
    let object = std_class();
    let (manager, repository) = MockManager::with_repository(finding(Some(Object::clone(&object))));
    let resolver = resolver(Some(Arc::clone(&manager)));
    let input = input(php_array!["--user-id" => 5], vec![option("user-id")]);
    let member = create_member(
        "entity",
        "stdClass",
        &[("id", Value::from("userId"))],
        Member {
            as_option: true,
            ..Member::default()
        },
    );

    let result = resolve(&resolver, "entity", &input, &member).unwrap();

    assert!(
        same(&[Value::Object(object)], &result)
            && same(&[Value::Int(5)], &repository.find_calls())
            && manager.get_repository_calls() == ["stdClass"]
    );
}

#[rstest]
fn testResolveByMappingFromOption() {
    let object = std_class();
    let (manager, repository) =
        MockManager::with_repository(finding_one_by(Object::clone(&object)));
    let resolver = resolver(Some(Arc::clone(&manager)));
    let input = input(php_array!["--name" => "foo"], vec![option("name")]);
    let member = create_member(
        "entity",
        "stdClass",
        &[("mapping", Value::Array(php_array!["name"]))],
        Member {
            as_option: true,
            ..Member::default()
        },
    );

    let result = resolve(&resolver, "entity", &input, &member).unwrap();

    assert!(
        same(&[Value::Object(object)], &result)
            && repository.find_one_by_calls() == [php_array!["name" => "foo"]]
            && manager.get_repository_calls() == ["stdClass"]
    );
}

#[rstest]
fn testResolveOptionAlreadyResolved() {
    let resolver = resolver(Some(Arc::new(MockManager::default())));
    let input = input(
        php_array!["--entity" => Value::Object(std_class())],
        vec![option("entity")],
    );
    let member = create_member(
        "entity",
        "stdClass",
        &[],
        Member {
            as_option: true,
            ..Member::default()
        },
    );

    assert!(same(
        &[],
        &resolve(&resolver, "entity", &input, &member).unwrap()
    ));
}
