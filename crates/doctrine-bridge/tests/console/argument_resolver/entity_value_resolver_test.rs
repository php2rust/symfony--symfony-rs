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

use php2rs_compatibility_tools::value::reflection::engine;
use php2rs_compatibility_tools::value::{Key, Object, PhpArray, Thrown, Value, php_array};
use php2rs_rustfony_doctrine_bridge::argument_resolver::console::entity_value_resolver::{
    EntityValueResolver, InputObject,
};
use php2rs_rustfony_doctrine_bridge::argument_resolver::entity_value_resolver::ExpressionEvaluator;
use php2rs_rustfony_doctrine_bridge::attribute::map_entity::{
    MAP_ENTITY, MapEntity, MapEntityExpr,
};
use php2rs_rustfony_doctrine_bridge::form::values::ObjectRepositoryObject;
use rstest::rstest;
use symfony_console::argument_resolver::value_resolver::value_resolver_interface::ValueResolverInterface;
use symfony_console::attribute::argument::Argument;
use symfony_console::attribute::option::Option as OptionAttribute;
use symfony_console::attribute::reflection::reflection_member::{
    FunctionSource, MemberAttribute, Parameter, ReflectionMember,
};
use symfony_console::exception::{ConsoleError, Result};
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_argument::{IS_ARRAY, InputArgument};
use symfony_console::input::input_definition::{InputDefinition, Item};
use symfony_console::input::input_option::{InputOption, VALUE_IS_ARRAY, VALUE_REQUIRED};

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

/// `resolve()` of a disabled parameter: nothing, and no manager is asked.
fn assert_disabled(entities: &EntityValueResolver, input: &Input, member: &Parameter) {
    let values = resolve(entities, "entity", input, member).unwrap();
    assert!(same(&[], &values));
}

#[rstest]
fn testResolveDisabledArgument() {
    let input = input(php_array!["entity" => 1], vec![argument("entity")]);
    let disabled = [("disabled", Value::Bool(true))];
    let member = create_member("entity", "stdClass", &disabled, Member::default());

    assert_disabled(&resolver(None), &input, &member);
}

#[rstest]
fn testResolveDisabledOption() {
    let input = input(php_array!["--entity" => 1], vec![option("entity")]);
    let disabled = [("disabled", Value::Bool(true))];
    let as_option = Member {
        as_option: true,
        ..Member::default()
    };
    let member = create_member("entity", "stdClass", &disabled, as_option);

    assert_disabled(&resolver(None), &input, &member);
}

#[rstest]
fn testResolveDisabledByDefault() {
    let resolver = EntityValueResolver::new(
        create_registry(None),
        None,
        map_entity(&[("disabled", Value::Bool(true))]),
        Vec::new(),
    );
    let input = input(php_array!["entity" => 1], vec![argument("entity")]);
    // createMember() without a #[MapEntity]
    let member = Parameter::new("entity")
        .typed("stdClass")
        .with(Argument::default());

    assert_disabled(&resolver, &input, &member);
}

/// `#[MapEntity(...$arguments)]`.
fn map_entity_attribute(arguments: &[(&str, Value)]) -> MemberAttribute {
    MemberAttribute::Other {
        class: MAP_ENTITY.to_owned(),
        object: map_entity(arguments).object(),
    }
}

/// `?\stdClass $$name = null`.
fn optional_entity(name: &str) -> Parameter {
    Parameter::new(name)
        .typed("?stdClass")
        .optional(Value::Null)
}

/// Resolves the parameter `post` to the object that `find()` gives for 7.
fn assert_finds_seven(input: &Input, post: &Parameter) {
    let object = std_class();
    let (manager, repository) = MockManager::with_repository(finding(Some(Object::clone(&object))));
    let resolver = resolver(Some(Arc::clone(&manager)));

    let values = resolve(&resolver, "post", input, post).unwrap();

    assert!(same(&[Value::Object(object)], &values));
    assert_eq!(vec![Value::Int(7)], repository.find_calls());
    assert_eq!(vec!["stdClass"], manager.get_repository_calls());
}

#[rstest]
fn testResolveByIdFromArgumentWithCustomInputName() {
    let input = input(
        php_array!["id" => 1, "post-id" => 7],
        vec![argument("id"), argument("post-id")],
    );
    let post = Parameter::new("post")
        .typed("stdClass")
        .with(Argument::named("post-id"));

    assert_finds_seven(&input, &post);
}

#[rstest]
fn testResolveByIdFromOptionWithCustomInputName() {
    let input = input(php_array!["--post-id" => 7], vec![option("post-id")]);
    let named = OptionAttribute::new("", "post-id", &[], SuggestedValues::None);

    assert_finds_seven(&input, &optional_entity("post").with(named));
}

#[rstest]
fn testResolveArgumentByIdFromOption() {
    let input = input(
        php_array!["--post-id" => 7],
        vec![option("post-id"), argument("post")],
    );
    let post = optional_entity("post")
        .with(Argument::default())
        .with(map_entity_attribute(&[("id", Value::from("postId"))]));

    assert_finds_seven(&input, &post);
}

/// Resolves the parameter `post` to the object that `findOneBy()` gives
/// for `criteria`.
fn assert_finds_by(criteria: PhpArray, input: &Input, post: &Parameter) {
    let object = std_class();
    let (manager, repository) =
        MockManager::with_repository(finding_one_by(Object::clone(&object)));
    let resolver = resolver(Some(Arc::clone(&manager)));

    let values = resolve(&resolver, "post", input, post).unwrap();

    assert!(same(&[Value::Object(object)], &values));
    assert_eq!(vec![criteria], repository.find_one_by_calls());
    assert_eq!(vec!["stdClass"], manager.get_repository_calls());
}

#[rstest]
fn testResolveArgumentByMappingFromArgumentAndOption() {
    let input = input(
        php_array!["post" => "foo", "--id" => 8],
        vec![option("id"), argument("post")],
    );
    let mapping = Value::from(php_array!["post" => "name", "id" => "id"]);
    let post = optional_entity("post")
        .with(Argument::default())
        .with(map_entity_attribute(&[("mapping", mapping)]));

    assert_finds_by(php_array!["name" => "foo", "id" => 8], &input, &post);
}

#[rstest]
fn testResolveOptionByMappingFromArgument() {
    let input = input(
        php_array!["name" => "foo"],
        vec![argument("name"), option("post")],
    );
    let mapping = Value::from(php_array!["name"]);
    let post = optional_entity("post")
        .with(OptionAttribute::default())
        .with(map_entity_attribute(&[("mapping", mapping)]));

    assert_finds_by(php_array!["name" => "foo"], &input, &post);
}

#[rstest]
fn testResolveByMappingPrefersInputsOfTheSameKind() {
    let input = input(
        php_array!["name" => "argument", "--name" => "option"],
        vec![
            argument("name"),
            argument("from-argument"),
            option("name"),
            option("from-option"),
        ],
    );
    let by_name = map_entity_attribute(&[("mapping", Value::from(php_array!["name"]))]);
    let from_argument = Parameter::new("fromArgument")
        .typed("stdClass")
        .with(Argument::default())
        .with(by_name.clone());
    let from_option = optional_entity("fromOption")
        .with(OptionAttribute::default())
        .with(by_name);

    for (parameter, expected) in [(from_argument, "argument"), (from_option, "option")] {
        let (manager, repository) = MockManager::with_repository(finding_one_by(std_class()));
        let resolver = resolver(Some(manager));

        resolve(&resolver, &parameter.info.name, &input, &parameter).unwrap();

        assert_eq!(
            vec![php_array!["name" => expected]],
            repository.find_one_by_calls()
        );
    }
}

#[rstest]
#[case(php_array![12])]
#[case(php_array!["foo"])]
#[case(php_array![1, 2, 3, 4])]
#[case(php_array!["foo", "bar", "baz"])]
fn testResolveWithFindBy(#[case] command_arg: PhpArray) {
    let command_arg = Value::Array(command_arg);
    let count = command_arg.as_array().unwrap().len();
    let expected = vec![std_class(); count];
    let (manager, repository) = MockManager::with_repository(MockRepository {
        find_by: Some(expected.clone()),
        ..MockRepository::default()
    });
    let resolver = resolver(Some(Arc::clone(&manager)));
    let input = input(
        php_array!["entity" => command_arg.clone()],
        vec![argument("entity")],
    );
    let member = create_member(
        "entity",
        "array",
        &[
            ("class", Value::from("stdClass")),
            ("mapping", Value::from(php_array!["entity"])),
        ],
        Member::default(),
    );

    let values = resolve(&resolver, "entity", &input, &member).unwrap();

    let expected = PhpArray::list(expected.into_iter().map(Value::Object));
    assert!(same(&[Value::Array(expected)], &values));
    assert_eq!(
        (
            vec![(php_array!["entity" => command_arg], None, None, None)],
            vec!["stdClass".to_owned()]
        ),
        (repository.find_by_calls(), manager.get_repository_calls())
    );
}

#[rstest]
#[case(false)]
#[case(true)]
fn testArrayArgumentSkipsTheIdentifierLookup(#[case] as_option: bool) {
    let manager = Arc::new(MockManager::default());
    let resolver = resolver(Some(Arc::clone(&manager)));
    let input = if as_option {
        let posts = InputOption::simple("posts", None, Some(VALUE_REQUIRED | VALUE_IS_ARRAY), "");
        input(
            php_array!["--id" => 7],
            vec![option("id"), posts.unwrap().into()],
        )
    } else {
        let posts = InputArgument::simple("posts", Some(IS_ARRAY), "");
        input(
            php_array!["id" => 7],
            vec![argument("id"), posts.unwrap().into()],
        )
    };
    let member = create_member(
        "posts",
        "array",
        &[
            ("class", Value::from("stdClass")),
            ("id", Value::from("id")),
        ],
        Member {
            as_option,
            ..Member::default()
        },
    );

    let error = resolve(&resolver, "posts", &input, &member).unwrap_err();

    assert_eq!(
        (NEAR_MISS, Vec::new()),
        (error.class(), manager.get_repository_calls())
    );
}

/// `$repository->findOneBy(['id' => $input->getArgument('entity')])`.
fn find_one_by_entity(input: &Value, repository: &Value) -> std::result::Result<Value, Thrown> {
    let input = input.as_object().expect("the input");
    let id = engine::call(input, "getArgument", &[Value::from("entity")])?;
    engine::call(
        repository.as_object().expect("the repository"),
        "findOneBy",
        &[Value::from(php_array!["id" => id])],
    )
}

/// `new EntityValueResolver($registry, null, new MapEntity(expr: $closure))`.
fn resolver_with_closure(
    manager: Arc<MockManager>,
    closure: impl Fn(&Value, &Value) -> std::result::Result<Value, Thrown> + Send + Sync + 'static,
) -> EntityValueResolver {
    EntityValueResolver::new(
        create_registry(Some(manager)),
        None,
        MapEntity {
            expr: Some(MapEntityExpr::closure(closure)),
            ..MapEntity::default()
        },
        Vec::new(),
    )
}

/// `createMember('entity', \stdClass::class)`.
fn entity_member() -> Parameter {
    Parameter::new("entity")
        .typed("stdClass")
        .with(Argument::default())
}

#[rstest]
fn testResolveWithClosure() {
    let object = std_class();
    let (manager, repository) =
        MockManager::with_repository(finding_one_by(Object::clone(&object)));
    let resolver = resolver_with_closure(Arc::clone(&manager), find_one_by_entity);
    let input = input(php_array!["entity" => 1], vec![argument("entity")]);

    let values = resolve(&resolver, "entity", &input, &entity_member()).unwrap();

    assert!(same(&[Value::Object(object)], &values));
    assert_eq!(
        (
            Vec::new(),
            vec![php_array!["id" => 1]],
            vec!["stdClass".to_owned()]
        ),
        (
            repository.find_calls(),
            repository.find_one_by_calls(),
            manager.get_repository_calls()
        )
    );
}

#[rstest]
fn testResolveWithClosureFailureThrowsException() {
    let (manager, repository) = MockManager::with_repository(MockRepository {
        find_one_by: Some(Box::new(|_| Ok(None))),
        ..MockRepository::default()
    });
    let resolver = resolver_with_closure(Arc::clone(&manager), |input, repository| {
        find_one_by_entity(input, repository)?;
        Err(Thrown::new(
            "Doctrine\\DBAL\\Types\\ConversionException",
            "",
            0,
        ))
    });
    let input = input(php_array!["entity" => 1], vec![argument("entity")]);

    let error = resolve(&resolver, "entity", &input, &entity_member()).unwrap_err();

    assert_eq!(
        (
            RUNTIME_EXCEPTION,
            vec![php_array!["id" => 1]],
            vec!["stdClass".to_owned()]
        ),
        (
            error.class(),
            repository.find_one_by_calls(),
            manager.get_repository_calls()
        )
    );
}
