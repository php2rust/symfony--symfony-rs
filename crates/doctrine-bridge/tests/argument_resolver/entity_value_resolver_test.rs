//! Port of Symfony\Bridge\Doctrine\Tests\ArgumentResolver\EntityValueResolverTest.
//!
//! PHPUnit's mocks are the ones of [`crate::entity_resolver_mocks`]; the
//! mocked calls are recorded and checked with the result.
//!
//! Upstream: symfony/doctrine-bridge Tests/ArgumentResolver/EntityValueResolverTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::reflection::engine;
use php2rs_compatibility_tools::value::{Handle, Key, Object, PhpArray, Thrown, Value, php_array};
use php2rs_rustfony_doctrine_bridge::argument_resolver::entity_value_resolver::{
    EntityValueResolver, ExpressionEvaluator,
};
use php2rs_rustfony_doctrine_bridge::attribute::map_entity::{MapEntity, MapEntityExpr};
use php2rs_rustfony_doctrine_bridge::form::values::ObjectRepositoryObject;
use rstest::rstest;
use symfony_expression_language::syntax_error::Error as ExpressionError;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_object::RequestObject;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_kernel::argument_resolver::ValueResolverInterface;
use symfony_http_kernel::controller_metadata::ArgumentMetadata;
use symfony_http_kernel::exception::{Throwable, to_thrown};

use crate::entity_resolver_mocks::{
    MockManager, MockRepository, create_registry, language, map_entity, same, std_class,
};
use crate::mocks::driver_exception;

const NEAR_MISS: &str = "Symfony\\Component\\HttpKernel\\Exception\\NearMissValueResolverException";
const NOT_FOUND: &str = "Symfony\\Component\\HttpKernel\\Exception\\NotFoundHttpException";
const CANNOT_FIND_STD_CLASS: &str = "Cannot find mapping for \"stdClass\": declare one using either the #[MapEntity] attribute or mapped route parameters.";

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

/// `createArgument($class, $entity, $name, $isNullable)`.
fn create_argument(
    class: Option<&str>,
    entity: Option<MapEntity>,
    name: &str,
    is_nullable: bool,
) -> ArgumentMetadata {
    ArgumentMetadata::new(
        name,
        Some(class.unwrap_or("stdClass")),
        false,
        false,
        Value::Null,
        is_nullable,
        entity.into_iter().map(MapEntity::object).collect(),
        "n/a",
    )
}

/// `new Request()` with these attributes.
fn request(attributes: &[(&str, Value)]) -> RequestHandle {
    let request = Handle::new(Request::default());
    request.with_mut(|r| {
        for (name, value) in attributes {
            r.attributes_mut().set(name, value.clone());
        }
    });
    request
}

fn array(entries: &[(&str, Value)]) -> Value {
    let mut array = PhpArray::new();
    for (key, value) in entries {
        array.insert(*key, value.clone());
    }
    Value::Array(array)
}

/// The class and the message of what `resolve()` threw.
fn error(result: Result<Vec<Value>, Throwable>) -> (String, String) {
    let thrown = to_thrown(&*result.expect_err("an exception"));
    (thrown.class, thrown.message.to_string_lossy().into_owned())
}

#[rstest]
fn testResolveWithoutClass() {
    let resolver = resolver(Some(Arc::new(MockManager::default())));
    let argument = ArgumentMetadata::simple("arg", None, false, false, Value::Null);

    assert!(same(
        &[],
        &resolver.resolve(&request(&[]), &argument).unwrap()
    ));
}

#[rstest]
fn testResolveWithoutAttribute() {
    let resolver = EntityValueResolver::new(
        create_registry(Some(Arc::new(MockManager::default()))),
        None,
        map_entity(&[("disabled", Value::Bool(true))]),
        Vec::new(),
    );
    let argument = create_argument(None, None, "arg", false);

    assert!(same(
        &[],
        &resolver.resolve(&request(&[]), &argument).unwrap()
    ));
}

#[rstest]
fn testResolveWithoutManager() {
    let resolver = resolver(None);
    let argument = create_argument(None, None, "arg", false);

    assert!(same(
        &[],
        &resolver.resolve(&request(&[]), &argument).unwrap()
    ));
}

#[rstest]
fn testResolveWithNoIdAndDataOptional() {
    let resolver = resolver(Some(Arc::new(MockManager::default())));
    let argument = create_argument(None, Some(MapEntity::default()), "arg", true);

    assert_eq!(
        error(resolver.resolve(&request(&[]), &argument)),
        (NEAR_MISS.to_owned(), CANNOT_FIND_STD_CLASS.to_owned())
    );
}

#[rstest]
fn testResolveWithStripNulls() {
    let manager = Arc::new(MockManager::default());
    let resolver = resolver(Some(Arc::clone(&manager)));
    let request = request(&[("arg", Value::Null)]);
    let argument = create_argument(
        Some("stdClass"),
        Some(map_entity(&[
            (
                "mapping",
                Value::Array(PhpArray::list([Value::from("arg")])),
            ),
            ("stripNull", Value::Bool(true)),
        ])),
        "arg",
        true,
    );

    let result = error(resolver.resolve(&request, &argument));

    assert_eq!(
        (result, manager.get_repository_calls()),
        (
            (NEAR_MISS.to_owned(), CANNOT_FIND_STD_CLASS.to_owned()),
            Vec::new()
        )
    );
}

#[rstest]
#[case::int_1(Value::Int(1))]
#[case::int_0(Value::Int(0))]
#[case::foo(Value::from("foo"))]
fn testResolveWithId(#[case] id: Value) {
    let object = std_class();
    let found = Object::clone(&object);
    let (manager, repository) = MockManager::with_repository(MockRepository {
        find: Some(Box::new(move |_| Ok(Some(Object::clone(&found))))),
        ..MockRepository::default()
    });
    let resolver = resolver(Some(Arc::clone(&manager)));
    let request = request(&[("id", id.clone())]);
    let argument = create_argument(
        Some("stdClass"),
        Some(map_entity(&[("id", Value::from("id"))])),
        "arg",
        false,
    );

    let result = resolver.resolve(&request, &argument).unwrap();

    assert!(
        same(&[Value::Object(object)], &result)
            && same(&[id], &repository.find_calls())
            && manager.get_repository_calls() == ["stdClass"]
    );
}

#[rstest]
#[case::int_1(Value::Int(1))]
#[case::int_0(Value::Int(0))]
#[case::foo(Value::from("foo"))]
fn testResolveWithIdAndTypeAlias(#[case] id: Value) {
    let object = std_class();
    let found = Object::clone(&object);
    let (manager, repository) = MockManager::with_repository(MockRepository {
        find: Some(Box::new(move |_| Ok(Some(Object::clone(&found))))),
        ..MockRepository::default()
    });
    let resolver = EntityValueResolver::new(
        create_registry(Some(Arc::clone(&manager))),
        None,
        MapEntity::default(),
        // Using \Throwable because it is an interface
        vec![("Throwable".to_owned(), "stdClass".to_owned())],
    );
    let request = request(&[("id", id.clone())]);
    let map_entity = map_entity(&[("id", Value::from("id"))]).object();
    let argument = ArgumentMetadata::new(
        "arg",
        Some("Throwable"),
        false,
        false,
        Value::Null,
        false,
        vec![map_entity.clone()],
        "n/a",
    );

    let result = resolver.resolve(&request, &argument).unwrap();

    assert!(
        same(&[Value::Object(object)], &result)
            && same(&[id], &repository.find_calls())
            && manager.get_repository_calls() == ["stdClass"]
            // Ensure the original MapEntity object was not updated
            && MapEntity::of(&map_entity).unwrap().class.is_none()
    );
}

#[rstest]
fn testResolveWithNullId() {
    let resolver = resolver(Some(Arc::new(MockManager::default())));
    let request = request(&[("id", Value::Null)]);
    let argument = create_argument(
        None,
        Some(map_entity(&[("id", Value::from("id"))])),
        "arg",
        true,
    );

    assert!(same(
        &[Value::Null],
        &resolver.resolve(&request, &argument).unwrap()
    ));
}

#[rstest]
fn testResolveWithArrayIdNullValue() {
    let resolver = resolver(Some(Arc::new(MockManager::default())));
    let request = request(&[("nullValue", Value::Null)]);
    let argument = create_argument(
        None,
        Some(map_entity(&[(
            "id",
            Value::Array(PhpArray::list([Value::from("nullValue")])),
        )])),
        "arg",
        true,
    );

    assert!(same(
        &[Value::Null],
        &resolver.resolve(&request, &argument).unwrap()
    ));
}

#[rstest]
fn testResolveWithConversionFailedException() {
    let (manager, repository) = MockManager::with_repository(MockRepository {
        find: Some(Box::new(|_| {
            Err(Thrown::new(
                "Doctrine\\DBAL\\Types\\ConversionException",
                "",
                0,
            ))
        })),
        ..MockRepository::default()
    });
    let resolver = resolver(Some(Arc::clone(&manager)));
    let request = request(&[("id", Value::from("test"))]);
    let argument = create_argument(
        Some("stdClass"),
        Some(map_entity(&[
            ("id", Value::from("id")),
            ("message", Value::from("Test")),
        ])),
        "arg",
        false,
    );

    let result = error(resolver.resolve(&request, &argument));

    assert_eq!(
        (
            result,
            repository.find_calls(),
            manager.get_repository_calls()
        ),
        (
            (NOT_FOUND.to_owned(), "Test".to_owned()),
            vec![Value::from("test")],
            vec!["stdClass".to_owned()]
        )
    );
}

#[rstest]
#[case::numeric_value_out_of_range("22003")]
#[case::invalid_text_representation("22P02")]
fn testResolveWithIdRejectedByTheDatabase(#[case] sql_state: &str) {
    let exception = driver_exception(sql_state);
    let (manager, _) = MockManager::with_repository(MockRepository {
        find: Some(Box::new(move |_| Err(exception.clone()))),
        ..MockRepository::default()
    });
    let request = request(&[("id", Value::from("4397945181"))]);
    let argument = create_argument(Some("stdClass"), None, "arg", false);

    let (class, _) = error(resolver(Some(manager)).resolve(&request, &argument));

    assert_eq!(NOT_FOUND, class);
}

#[rstest]
#[case::numeric_value_out_of_range("22003")]
#[case::invalid_text_representation("22P02")]
fn testResolveWithCriteriaRejectedByTheDatabase(#[case] sql_state: &str) {
    let exception = driver_exception(sql_state);
    let (manager, _) = MockManager::with_repository(MockRepository {
        find_one_by: Some(Box::new(move |_| Err(exception.clone()))),
        ..MockRepository::default()
    });
    let request = request(&[("number", Value::from("4397945181"))]);
    let entity = map_entity(&[("mapping", Value::from(php_array!["number" => "number"]))]);
    let argument = create_argument(Some("stdClass"), Some(entity), "arg", false);

    let (class, _) = error(resolver(Some(manager)).resolve(&request, &argument));

    assert_eq!(NOT_FOUND, class);
}

#[rstest]
#[case::numeric_value_out_of_range("22003")]
#[case::invalid_text_representation("22P02")]
fn testResolveArrayWithCriteriaRejectedByTheDatabase(#[case] sql_state: &str) {
    let (manager, _) = MockManager::with_repository(MockRepository {
        find_by_error: Some(driver_exception(sql_state)),
        ..MockRepository::default()
    });
    let request = request(&[("number", Value::from("4397945181"))]);
    let argument = array_argument(
        "arg",
        &[("mapping", Value::from(php_array!["number" => "number"]))],
    );

    let result = resolver(Some(manager))
        .resolve(&request, &argument)
        .unwrap();

    assert!(same(&[Value::from(PhpArray::new())], &result));
}

#[rstest]
fn testResolveRethrowsOtherDriverExceptions() {
    let exception = driver_exception("42P01");
    let thrown = exception.clone();
    let (manager, _) = MockManager::with_repository(MockRepository {
        find: Some(Box::new(move |_| Err(thrown.clone()))),
        ..MockRepository::default()
    });
    let request = request(&[("id", Value::from("1"))]);
    let argument = create_argument(Some("stdClass"), None, "arg", false);

    let result = resolver(Some(manager)).resolve(&request, &argument);

    assert_eq!(exception, to_thrown(&*result.expect_err("an exception")));
}

#[rstest]
fn testUsedProperIdentifier() {
    let resolver = resolver(Some(Arc::new(MockManager::default())));
    let request = request(&[
        ("id", Value::Int(1)),
        ("entity_id", Value::Null),
        ("arg", Value::Null),
    ]);
    let argument = create_argument(
        Some("stdClass"),
        Some(map_entity(&[("id", Value::from("entity_id"))])),
        "arg",
        true,
    );

    assert!(same(
        &[Value::Null],
        &resolver.resolve(&request, &argument).unwrap()
    ));
}

#[rstest]
fn testResolveGuessOptional() {
    let manager = Arc::new(MockManager::default());
    let resolver = resolver(Some(Arc::clone(&manager)));
    let request = request(&[("guess", Value::Null)]);
    let argument = create_argument(Some("stdClass"), Some(MapEntity::default()), "arg", true);

    let result = error(resolver.resolve(&request, &argument));

    assert_eq!(
        (result, manager.get_repository_calls()),
        (
            (NEAR_MISS.to_owned(), CANNOT_FIND_STD_CLASS.to_owned()),
            Vec::new()
        )
    );
}

#[rstest]
fn testResolveWithMappingAndExclude() {
    let object = std_class();
    let found = Object::clone(&object);
    let (manager, repository) = MockManager::with_repository(MockRepository {
        find_one_by: Some(Box::new(move |_| Ok(Some(Object::clone(&found))))),
        ..MockRepository::default()
    });
    let resolver = resolver(Some(Arc::clone(&manager)));
    let request = request(&[("foo", Value::Int(1)), ("bar", Value::Int(2))]);
    let argument = create_argument(
        Some("stdClass"),
        Some(map_entity(&[
            ("mapping", array(&[("foo", Value::from("Foo"))])),
            (
                "exclude",
                Value::Array(PhpArray::list([Value::from("bar")])),
            ),
        ])),
        "arg",
        false,
    );

    let result = resolver.resolve(&request, &argument).unwrap();

    assert!(
        same(&[Value::Object(object)], &result)
            && repository.find_one_by_calls()
                == [match array(&[("Foo", Value::Int(1))]) {
                    Value::Array(criteria) => criteria,
                    _ => unreachable!(),
                }]
            && manager.get_repository_calls() == ["stdClass"]
    );
}

#[rstest]
fn testResolveWithExplicitMappingTakesPrecedenceOverRouteMapping() {
    let object = std_class();
    let found = Object::clone(&object);
    let (manager, repository) = MockManager::with_repository(MockRepository {
        find_one_by: Some(Box::new(move |_| Ok(Some(Object::clone(&found))))),
        ..MockRepository::default()
    });
    let resolver = resolver(Some(Arc::clone(&manager)));
    let request = request(&[
        ("post", Value::from("abc")),
        ("_route_mapping", array(&[("ref", Value::from("post"))])),
    ]);
    let argument = create_argument(
        Some("stdClass"),
        Some(map_entity(&[(
            "mapping",
            array(&[("post", Value::from("reference"))]),
        )])),
        "post",
        false,
    );

    let result = resolver.resolve(&request, &argument).unwrap();

    assert!(
        same(&[Value::Object(object)], &result)
            && repository.find_one_by_calls()
                == [match array(&[("reference", Value::from("abc"))]) {
                    Value::Array(criteria) => criteria,
                    _ => unreachable!(),
                }]
            && manager.get_repository_calls() == ["stdClass"]
    );
}

#[rstest]
fn testResolveWithRouteMapping() {
    let conference = std_class();
    let article = std_class();
    let (found_conference, found_article) = (Object::clone(&conference), Object::clone(&article));
    let (manager, _) = MockManager::with_repository(MockRepository {
        find_one_by: Some(Box::new(move |criteria| {
            let criteria = Value::Array(criteria.clone());
            if criteria == array(&[("slug", Value::from("vienna-2024"))]) {
                Ok(Some(Object::clone(&found_conference)))
            } else if criteria == array(&[("title", Value::from("foo"))]) {
                Ok(Some(Object::clone(&found_article)))
            } else {
                Err(Thrown::new("UnhandledMatchError", "", 0))
            }
        })),
        ..MockRepository::default()
    });
    let resolver = resolver(Some(manager));
    let request = request(&[
        ("conference", Value::from("vienna-2024")),
        ("article", array(&[("title", Value::from("foo"))])),
        (
            "_route_mapping",
            array(&[("slug", Value::from("conference"))]),
        ),
    ]);
    let argument1 = create_argument(
        Some("Conference"),
        Some(map_entity(&[("class", Value::from("Conference"))])),
        "conference",
        false,
    );
    let argument2 = create_argument(
        Some("Article"),
        Some(map_entity(&[("class", Value::from("Article"))])),
        "article",
        false,
    );

    let resolved1 = resolver.resolve(&request, &argument1).unwrap();
    let resolved2 = resolver.resolve(&request, &argument2).unwrap();

    assert!(
        same(&[Value::Object(conference)], &resolved1)
            && same(&[Value::Object(article)], &resolved2)
    );
}

#[rstest]
fn testExceptionWithExpressionIfNoLanguageAvailable() {
    let resolver = resolver(Some(Arc::new(MockManager::default())));
    let argument = create_argument(
        Some("stdClass"),
        Some(map_entity(&[("expr", Value::from("repository.find(id)"))])),
        "arg1",
        false,
    );

    assert_eq!(
        error(resolver.resolve(&request(&[]), &argument)).0,
        "LogicException"
    );
}

/// The variables `evaluate()` got are `['repository' => $repository,
/// 'request' => $request, 'id' => 5]`.
fn variables_are(
    variables: &PhpArray,
    repository: &Arc<MockRepository>,
    request: &RequestHandle,
) -> bool {
    let repository_ok = variables
        .get(&Key::from("repository"))
        .and_then(ObjectRepositoryObject::repository)
        .is_some_and(|got| std::ptr::addr_eq(Arc::as_ptr(&got), Arc::as_ptr(repository)));
    let request_ok = variables
        .get(&Key::from("request"))
        .and_then(RequestObject::handle)
        .is_some_and(|got| got.same(request));
    let id_ok = variables
        .get(&Key::from("id"))
        .is_some_and(|id| id.identical(&Value::Int(5)));
    repository_ok && request_ok && id_ok && variables.len() == 3
}

#[rstest]
fn testExpressionFailureReturns404() {
    let (manager, repository) = MockManager::with_repository(MockRepository::default());
    let (language, calls) = language(|| Ok(Value::Null));
    let resolver = resolver_with_language(Some(Arc::clone(&manager)), Some(language));
    let argument = create_argument(
        Some("stdClass"),
        Some(map_entity(&[(
            "expr",
            Value::from("repository.someMethod()"),
        )])),
        "arg1",
        false,
    );

    let result = error(resolver.resolve(&request(&[]), &argument));

    // find should not be attempted on this repository as a fallback
    assert_eq!(
        (
            result.0,
            repository.find_calls().len(),
            manager.get_repository_calls(),
            calls.lock().unwrap().len()
        ),
        (NOT_FOUND.to_owned(), 0, vec!["stdClass".to_owned()], 1)
    );
}

#[rstest]
fn testExpressionMapsToArgument() {
    let object = std_class();
    let found = Object::clone(&object);
    let (manager, repository) = MockManager::with_repository(MockRepository::default());
    let (language, calls) = language(move || Ok(Value::Object(Object::clone(&found))));
    let resolver = resolver_with_language(Some(Arc::clone(&manager)), Some(language));
    let request = request(&[("id", Value::Int(5))]);
    let argument = create_argument(
        Some("stdClass"),
        Some(map_entity(&[(
            "expr",
            Value::from("repository.findOneByCustomMethod(id)"),
        )])),
        "arg1",
        false,
    );

    let result = resolver.resolve(&request, &argument).unwrap();

    let calls = calls.lock().unwrap();
    // find should not be attempted on this repository as a fallback
    assert!(
        same(&[Value::Object(object)], &result)
            && repository.find_calls().is_empty()
            && manager.get_repository_calls() == ["stdClass"]
            && calls.len() == 1
            && calls[0].0 == "repository.findOneByCustomMethod(id)"
            && variables_are(&calls[0].1, &repository, &request)
    );
}

#[rstest]
fn testExpressionMapsToIterableArgument() {
    let objects = Value::Array(PhpArray::list([
        Value::Object(std_class()),
        Value::Object(std_class()),
    ]));
    let returned = objects.clone();
    let (manager, repository) = MockManager::with_repository(MockRepository::default());
    let (language, calls) = language(move || Ok(returned.clone()));
    let resolver = resolver_with_language(Some(Arc::clone(&manager)), Some(language));
    let request = request(&[("id", Value::Int(5))]);
    request.with_mut(|r| {
        r.query_mut().set("sort", Value::from("ASC")).unwrap();
        r.query_mut().set("limit", Value::Int(10)).unwrap();
    });
    let expr = r#"repository.findBy({"author": id}, {"createdAt": request.query.get("sort", "DESC")}, request.query.getInt("limit", 10))"#;
    let argument = create_argument(
        Some("iterable"),
        Some(map_entity(&[
            ("class", Value::from("stdClass")),
            ("expr", Value::from(expr)),
        ])),
        "arg1",
        false,
    );

    let result = resolver.resolve(&request, &argument).unwrap();

    let calls = calls.lock().unwrap();
    // find should not be attempted on this repository as a fallback
    assert!(
        same(&[objects], &result)
            && repository.find_calls().is_empty()
            && manager.get_repository_calls() == ["stdClass"]
            && calls.len() == 1
            && calls[0].0 == expr
            && variables_are(&calls[0].1, &repository, &request)
    );
}

#[rstest]
fn testExpressionSyntaxErrorThrowsException() {
    let (manager, repository) = MockManager::with_repository(MockRepository::default());
    let (language, calls) = language(|| {
        let error = ExpressionError::syntax("syntax error message", 10, b"");
        Err(Thrown::new(
            error.class().name(),
            error.message().clone(),
            0,
        ))
    });
    let resolver = resolver_with_language(Some(Arc::clone(&manager)), Some(language));
    let argument = create_argument(
        Some("stdClass"),
        Some(map_entity(&[(
            "expr",
            Value::from("repository.findOneByCustomMethod(id)"),
        )])),
        "arg1",
        false,
    );

    let (class, message) = error(resolver.resolve(&request(&[]), &argument));

    // find should not be attempted on this repository as a fallback;
    // SyntaxError extends \LogicException
    assert_eq!(
        (
            class,
            message.contains("syntax error message around position 10"),
            repository.find_calls().len(),
            manager.get_repository_calls(),
            calls.lock().unwrap().len()
        ),
        (
            "Symfony\\Component\\ExpressionLanguage\\SyntaxError".to_owned(),
            true,
            0,
            vec!["stdClass".to_owned()],
            1
        )
    );
}

#[rstest]
fn testAlreadyResolved() {
    let resolver = resolver(Some(Arc::new(MockManager::default())));
    let request = request(&[("arg", Value::Object(std_class()))]);
    let argument = create_argument(Some("stdClass"), None, "arg", false);

    assert!(same(&[], &resolver.resolve(&request, &argument).unwrap()));
}

#[rstest]
fn testResolveWithArrayIdArrayValue() {
    let manager = Arc::new(MockManager::default());
    let resolver = resolver(Some(Arc::clone(&manager)));
    let request = request(&[("id", Value::from(php_array!["id" => php_array![1, 2]]))]);
    let argument = create_argument(Some("stdClass"), None, "arg", true);

    let resolved = resolver.resolve(&request, &argument).unwrap();

    assert!(same(&[Value::Null], &resolved));
    assert_eq!(Vec::<String>::new(), manager.get_repository_calls());
}

#[rstest]
fn testResolveWithCompositeIdArrayValue() {
    let manager = Arc::new(MockManager::default());
    let resolver = resolver(Some(Arc::clone(&manager)));
    let request = request(&[
        ("foo", Value::Int(1)),
        ("bar", Value::from(php_array![1, 2])),
    ]);
    let entity = map_entity(&[("id", Value::from(php_array!["foo", "bar"]))]);
    let argument = create_argument(Some("stdClass"), Some(entity), "arg", false);

    let (class, _) = error(resolver.resolve(&request, &argument));

    assert_eq!(NOT_FOUND, class);
    assert_eq!(Vec::<String>::new(), manager.get_repository_calls());
}

/// `$repository->$method(...$arguments)` in a `#[MapEntity]` closure.
fn call(object: &Value, method: &str, arguments: &[Value]) -> Result<Value, Thrown> {
    engine::call(object.as_object().expect("an object"), method, arguments)
}

/// `['id' => $request->attributes->get('id')]`.
fn id_criteria(request: &Value) -> Value {
    let request = RequestObject::handle(request).expect("the request");
    let id = request.with(|r| r.attributes().get("id", Value::Null));
    Value::from(php_array!["id" => id])
}

/// `new MapEntity(expr: $closure)`.
fn map_closure(
    closure: impl Fn(&Value, &Value) -> Result<Value, Thrown> + Send + Sync + 'static,
) -> MapEntity {
    MapEntity {
        expr: Some(MapEntityExpr::closure(closure)),
        ..MapEntity::default()
    }
}

#[rstest]
fn testClosureMapsToArgument() {
    let object = std_class();
    let found = Object::clone(&object);
    let (manager, repository) = MockManager::with_repository(MockRepository {
        find_one_by: Some(Box::new(move |_| Ok(Some(Object::clone(&found))))),
        ..MockRepository::default()
    });
    let resolver = resolver(Some(Arc::clone(&manager)));
    let entity =
        map_closure(|request, repository| call(repository, "findOneBy", &[id_criteria(request)]));
    let argument = create_argument(Some("stdClass"), Some(entity), "arg1", false);

    let result = resolver
        .resolve(&request(&[("id", Value::Int(5))]), &argument)
        .unwrap();

    assert!(same(&[Value::Object(object)], &result));
    assert_eq!(
        (
            Vec::new(),
            vec![php_array!["id" => 5]],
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
fn testClosureReturnsNullThrows404() {
    let (manager, _) = MockManager::with_repository(MockRepository::default());
    let resolver = resolver(Some(Arc::clone(&manager)));
    let entity = map_closure(|_, _| Ok(Value::Null));
    let argument = create_argument(Some("stdClass"), Some(entity), "arg1", false);

    let (class, _) = error(resolver.resolve(&request(&[]), &argument));

    assert_eq!(
        (NOT_FOUND, vec!["stdClass".to_owned()]),
        (class.as_str(), manager.get_repository_calls())
    );
}

#[rstest]
fn testClosureFailureReturns404() {
    let (manager, repository) = MockManager::with_repository(MockRepository {
        find_one_by: Some(Box::new(|_| Ok(None))),
        ..MockRepository::default()
    });
    let resolver = resolver(Some(Arc::clone(&manager)));
    let entity = map_closure(|request, repository| {
        call(repository, "findOneBy", &[id_criteria(request)])?;
        Err(Thrown::new(
            "Doctrine\\DBAL\\Types\\ConversionException",
            "",
            0,
        ))
    });
    let argument = create_argument(Some("stdClass"), Some(entity), "arg1", false);

    let (class, _) = error(resolver.resolve(&request(&[]), &argument));

    assert_eq!(
        (
            NOT_FOUND,
            vec![php_array!["id" => Value::Null]],
            vec!["stdClass".to_owned()]
        ),
        (
            class.as_str(),
            repository.find_one_by_calls(),
            manager.get_repository_calls()
        )
    );
}

/// `new MapEntity(class: \stdClass::class, ...)` on an `array` argument.
fn array_argument(name: &str, arguments: &[(&str, Value)]) -> ArgumentMetadata {
    let mut named = vec![("class", Value::from("stdClass"))];
    named.extend_from_slice(arguments);
    create_argument(Some("array"), Some(map_entity(&named)), name, false)
}

/// `[[$object, ...]]`.
fn assert_list(expected: &[Object], actual: &[Value]) {
    let expected = PhpArray::list(expected.iter().cloned().map(Value::Object));
    assert!(same(&[Value::Array(expected)], actual), "{actual:?}");
}

#[rstest]
fn testResolveWithFindBy() {
    let objects = vec![std_class()];
    let (manager, repository) = MockManager::with_repository(MockRepository {
        find_by: Some(objects.clone()),
        ..MockRepository::default()
    });
    let resolver = resolver(Some(Arc::clone(&manager)));
    let argument = array_argument(
        "arg1",
        &[("mapping", Value::from(php_array!["arg1" => "arg1"]))],
    );

    let result = resolver
        .resolve(&request(&[("arg1", Value::Int(1))]), &argument)
        .unwrap();

    assert_list(&objects, &result);
    assert_eq!(
        (
            vec![(php_array!["arg1" => 1], None, None, None)],
            vec!["stdClass".to_owned()]
        ),
        (repository.find_by_calls(), manager.get_repository_calls())
    );
}

#[rstest]
fn testResolveArrayWithRouteMapping() {
    let objects = vec![std_class(), std_class()];
    let (manager, repository) = MockManager::with_repository(MockRepository {
        find_by: Some(objects.clone()),
        ..MockRepository::default()
    });
    let resolver = resolver(Some(Arc::clone(&manager)));
    let request = request(&[
        ("posts", Value::from("john")),
        ("_route_mapping", array(&[("author", Value::from("posts"))])),
    ]);

    let result = resolver
        .resolve(&request, &array_argument("posts", &[]))
        .unwrap();

    assert_list(&objects, &result);
    assert_eq!(
        (
            vec![(php_array!["author" => "john"], None, None, None)],
            vec!["stdClass".to_owned()]
        ),
        (repository.find_by_calls(), manager.get_repository_calls())
    );
}

#[rstest]
fn testArrayArgumentSkipsTheIdentifierLookup() {
    let (manager, repository) = MockManager::with_repository(MockRepository::default());
    let resolver = resolver(Some(manager));

    // without a mapping, a bare "id" route attribute wins the identifier lookup and
    // would resolve a single entity into the array-typed argument
    let request = request(&[("id", Value::Int(7))]);

    let (class, _) = error(resolver.resolve(&request, &array_argument("posts", &[])));

    assert_eq!(
        (NEAR_MISS, Vec::new()),
        (class.as_str(), repository.find_calls())
    );
}
