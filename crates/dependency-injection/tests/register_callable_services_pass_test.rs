//! Tests/Compiler/RegisterCallableServicesPassTest.php at
//! symfony/dependency-injection v8.2.2. Names and assertions are
//! PHPUnit's; the data providers' rows run in a loop. The fixture
//! classes are class metadata with their `#[AsCallable]` attributes;
//! `Rules::$instantiations` is a counter of the test.
//!
//! Upstream: symfony/dependency-injection Tests/Compiler/RegisterCallableServicesPassTest.php
#![allow(non_snake_case, clippy::unwrap_used, clippy::too_many_lines)]

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::compare::loose_equals;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_dependency_injection::class_metadata::{
    AttributeMetadata, ClassMetadata, ClassRegistry, MethodMetadata, Visibility,
};
use php2rs_rustfony_dependency_injection::closure::Closure;
use php2rs_rustfony_dependency_injection::compiler::{
    CompilerPassInterface, Pass, PassType, RegisterAsCallableAttributesPass,
    RegisterCallableServicesPass, ResolveInstanceofConditionalsPass,
};
use php2rs_rustfony_dependency_injection::{
    ContainerBuilder, Definition, ErrorKind, InvalidBehavior, Reference, Result, ServiceObject,
};

use crate::support;

const NS: &str =
    "Symfony\\Component\\DependencyInjection\\Tests\\Fixtures\\RegisterCallableServicesPass\\";
const AS_CALLABLE: &str = "Symfony\\Component\\DependencyInjection\\Attribute\\AsCallable";

fn f(short: &str) -> String {
    format!("{NS}{short}")
}

fn as_callable(mut method: MethodMetadata, arguments: PhpArray) -> MethodMetadata {
    method.attributes.push(AttributeMetadata {
        class: AS_CALLABLE.to_string(),
        arguments,
    });
    method
}

/// A public method with `#[AsCallable(tags: $tags)]`.
fn tagged(name: &str, tags: PhpArray) -> MethodMetadata {
    as_callable(MethodMetadata::public(name), php_array!["tags" => tags])
}

fn abstract_method(mut method: MethodMetadata) -> MethodMetadata {
    method.is_abstract = true;
    method
}

fn static_method(name: &str, returns: Value) -> MethodMetadata {
    MethodMetadata::public(name)
        .with_static(true)
        .with_returns(returns)
}

fn evaluate() -> MethodMetadata {
    MethodMetadata::public("evaluate")
}

/// `static function (string $class): array { return ['key' => $class::getKey()]; }`.
#[expect(clippy::unnecessary_wraps, reason = "the signature of a closure")]
fn key_of_class(arguments: &[Value]) -> Result<Value> {
    let class = arguments[0].to_php_string().unwrap();
    let key = if class.to_string_lossy() == f("ClosureTagRule") {
        "closure"
    } else {
        "other closure"
    };
    Ok(Value::Array(php_array!["key" => key]))
}

/// `Rules`: its constructor counts the instances in `instantiations`.
fn rules(instantiations: &Arc<AtomicUsize>) -> ClassMetadata {
    let instantiations = Arc::clone(instantiations);
    ClassMetadata::class(&f("Rules"))
        .with_method(MethodMetadata::public("__construct"))
        .with_method(tagged("isAdult", php_array!["app.rule"]))
        .with_method(as_callable(
            MethodMetadata::public("isEven").with_static(true),
            php_array![
                "tags" => php_array![php_array!["app.rule" => php_array!["priority" => 10_i64]]],
                "id" => "app.rule.is_even",
            ],
        ))
        .with_method(tagged(
            "isMinor",
            php_array![php_array!["name" => "app.rule", "priority" => -5_i64]],
        ))
        .with_method(MethodMetadata::public("notExposed"))
        .with_constructor(move |_| {
            instantiations.fetch_add(1, Ordering::SeqCst);
            Ok(ServiceObject::new(f("Rules"))
                .method("isAdult", |_, arguments| {
                    Ok(Value::Bool(
                        matches!(arguments, [Value::Int(age)] if *age >= 18),
                    ))
                })
                .into_value())
        })
}

fn exporters() -> ClassMetadata {
    let exporter =
        |format: &str| php_array![php_array!["app.exporter" => php_array!["format" => format]]];
    ClassMetadata::class(&f("Exporters"))
        .with_method(as_callable(
            MethodMetadata::public("exportCsv"),
            php_array!["tags" => exporter("csv"), "lazy" => f("ExporterInterface"), "target" => "csv"],
        ))
        .with_method(as_callable(
            MethodMetadata::public("exportTsv").with_static(true),
            php_array!["tags" => exporter("tsv"), "lazy" => f("ExporterInterface")],
        ))
        .with_method(as_callable(
            MethodMetadata::public("exportHtml"),
            php_array!["target" => "html exporter"],
        ))
}

/// The fixture classes that expose methods.
fn add_rules(r: &mut ClassRegistry) {
    let computed = |class: &str, method: &str| {
        php_array![php_array!["app.rule" => php_array![f(class), method]]]
    };
    let implements = |class: &str, interface: &str| {
        ClassMetadata::class(&f(class)).with_interfaces(&[&f(interface)])
    };
    let key = |key: &str| Value::Array(php_array!["key" => key]);

    r.add_class(
        ClassMetadata::interface(&f("RuleInterface"))
            .with_method(abstract_method(tagged("evaluate", php_array!["app.rule"]))),
    );
    r.add_class(implements("FooRule", "RuleInterface").with_method(evaluate()));
    r.add_class(
        implements("BarRule", "RuleInterface")
            .with_method(tagged("evaluate", php_array!["app.other_rule"])),
    );
    r.add_class(
        ClassMetadata::interface(&f("SubRuleInterface"))
            .with_interfaces(&[&f("RuleInterface")])
            .with_method(abstract_method(tagged(
                "evaluate",
                php_array!["app.sub_rule"],
            ))),
    );
    r.add_class(implements("SubRule", "SubRuleInterface").with_method(evaluate()));

    r.add_class(
        ClassMetadata::class(&f("AbstractRule"))
            .with_abstract(true)
            .with_method(abstract_method(tagged(
                "evaluate",
                computed("AbstractRule", "tagAttributes"),
            )))
            .with_method(abstract_method(
                MethodMetadata::public("tagAttributes").with_static(true),
            )),
    );
    r.add_class(
        ClassMetadata::class(&f("ConcreteRule"))
            .with_parent(&f("AbstractRule"))
            .with_method(evaluate())
            .with_method(static_method("tagAttributes", key("concrete"))),
    );

    r.add_class(
        ClassMetadata::interface(&f("CallableRuleInterface"))
            .with_method(abstract_method(tagged(
                "evaluate",
                computed("CallableRuleInterface", "getTagAttributes"),
            )))
            .with_method(abstract_method(
                MethodMetadata::public("getTagAttributes").with_static(true),
            )),
    );
    for (class, value) in [
        ("CallableRule", "callable"),
        ("OtherCallableRule", "other callable"),
    ] {
        r.add_class(
            implements(class, "CallableRuleInterface")
                .with_method(static_method("getTagAttributes", key(value)))
                .with_method(evaluate()),
        );
    }

    r.add_class(
        ClassMetadata::interface(&f("ClosureTagInterface"))
            .with_method(abstract_method(tagged(
                "evaluate",
                php_array![php_array!["app.rule" => Closure::object(key_of_class)]],
            )))
            .with_method(abstract_method(
                MethodMetadata::public("getKey").with_static(true),
            )),
    );
    for (class, value) in [
        ("ClosureTagRule", "closure"),
        ("OtherClosureTagRule", "other closure"),
    ] {
        r.add_class(
            implements(class, "ClosureTagInterface")
                .with_method(static_method("getKey", Value::from(value)))
                .with_method(evaluate()),
        );
    }

    r.add_class(
        ClassMetadata::class(&f("InheritedMethod"))
            .with_method(tagged("evaluate", php_array!["app.rule"])),
    );
    r.add_class(ClassMetadata::class(&f("InheritsMethod")).with_parent(&f("InheritedMethod")));
    r.add_class(
        ClassMetadata::class(&f("OverridesMethod"))
            .with_parent(&f("InheritedMethod"))
            .with_method(evaluate()),
    );
}

/// The fixture classes with an attribute that is refused.
fn add_invalid(r: &mut ClassRegistry) {
    r.add_class(ClassMetadata::class(&f("KeyedTags")).with_method(tagged(
        "evaluate",
        php_array!["app.rule" => php_array!["priority" => 10_i64]],
    )));
    r.add_class(
        ClassMetadata::class(&f("BadAttributes"))
            .with_method(tagged(
                "evaluate",
                php_array![php_array!["app.rule" => php_array![f("BadAttributes"), "attributes"]]],
            ))
            .with_method(static_method(
                "attributes",
                Value::Array(
                    php_array!["handler" => php2rs_compatibility_tools::value::object::StdClass::object(PhpArray::new())],
                ),
            )),
    );
    r.add_class(ClassMetadata::class(&f("NonPublicMethod")).with_method(
        tagged("hidden", php_array!["app.rule"]).with_visibility(Visibility::Private),
    ));
    r.add_class(
        ClassMetadata::class(&f("FixedIdMethod")).with_method(as_callable(
            evaluate(),
            php_array!["id" => "app.fixed_rule"],
        )),
    );
    r.add_class(ClassMetadata::class(&f("FixedIdChild")).with_parent(&f("FixedIdMethod")));
    r.add_class(ClassMetadata::class("ArrayObject"));
    r.add_class(
        ClassMetadata::class(&f("NotAnInterfaceAdapter")).with_method(as_callable(
            MethodMetadata::public("count"),
            php_array!["lazy" => "ArrayObject"],
        )),
    );
    let mut iterator = ClassMetadata::interface("Iterator");
    for method in ["current", "next", "key", "valid", "rewind"] {
        iterator = iterator.with_method(abstract_method(MethodMetadata::public(method)));
    }
    r.add_class(iterator);
    r.add_class(
        ClassMetadata::class(&f("TooManyMethodsAdapter")).with_method(as_callable(
            MethodMetadata::public("current"),
            php_array!["lazy" => "Iterator"],
        )),
    );
    r.add_class(
        ClassMetadata::class(&f("DuplicateTarget")).with_method(as_callable(
            MethodMetadata::public("export"),
            php_array!["lazy" => f("ExporterInterface"), "target" => "csv"],
        )),
    );
    for (interface, arguments) in [
        ("IdOnInterface", php_array!["id" => "app.rule"]),
        ("TargetOnInterface", php_array!["target" => "rule"]),
    ] {
        r.add_class(
            ClassMetadata::interface(&f(interface))
                .with_method(abstract_method(as_callable(evaluate(), arguments))),
        );
    }
}

fn container_counting(instantiations: &Arc<AtomicUsize>) -> ContainerBuilder {
    let mut r = ClassRegistry::new();
    r.add_class(ClassMetadata::class("stdClass"));
    r.add_class(rules(instantiations));
    r.add_class(
        ClassMetadata::interface(&f("ExporterInterface"))
            .with_method(abstract_method(MethodMetadata::public("export"))),
    );
    r.add_class(exporters());
    add_rules(&mut r);
    add_invalid(&mut r);
    php2rs_rustfony_dependency_injection::closure::register_classes(&mut r);
    let mut container = ContainerBuilder::new();
    container.set_class_registry(Arc::new(r));
    container
}

fn container() -> ContainerBuilder {
    container_counting(&Arc::new(AtomicUsize::new(0)))
}

/// `$container->register($id, $class)->setAutoconfigured(true)`.
fn autoconfigured(container: &mut ContainerBuilder, id: &str, class: &str) -> Definition {
    let definition = container.register(id, Some(&f(class))).unwrap();
    definition.set_autoconfigured(true);
    definition
}

fn process(container: &mut ContainerBuilder) -> Result<()> {
    RegisterAsCallableAttributesPass.process(container)?;
    ResolveInstanceofConditionalsPass::new().process(container)?;
    RegisterCallableServicesPass.process(container)
}

/// Mirrors what `FileLoader::registerClasses()` registers for a discovered
/// interface.
fn register_interface(container: &mut ContainerBuilder, interface: &str) {
    autoconfigured(container, &f(interface), interface)
        .set_abstract(true)
        .add_tag(
            "container.excluded",
            php_array!["source" => "because the class is abstract"],
        );
}

/// `getArguments()` is `[[$target, $method]]`.
#[track_caller]
fn assert_calls(definition: &Definition, target: impl Into<Value>, method: &str) {
    let expected = Value::Array(php_array![php_array![target.into(), method]]);
    let actual = Value::Array(definition.arguments());
    assert!(loose_equals(&expected, &actual), "{actual:?}");
}

#[track_caller]
fn assert_tag(definition: &Definition, name: &str, expected: PhpArray) {
    let actual = Value::Array(definition.tag(name));
    assert!(Value::Array(expected).identical(&actual), "{actual:?}");
}

/// `[[]]`: the tag has no attributes.
fn bare() -> PhpArray {
    php_array![PhpArray::new()]
}

#[track_caller]
fn assert_refused(container: &mut ContainerBuilder, message: &str) {
    let e = process(container).unwrap_err();
    assert!(e.is(&ErrorKind::InvalidArgument), "{e:?}");
    assert!(e.message().contains(message), "{}", e.message());
}

#[test]
fn testRegistersAClosureServicePerAttributedMethod() {
    let mut container = container();
    autoconfigured(&mut container, "app.rules", "Rules");

    process(&mut container).unwrap();

    let definition = container.get_definition("app.rules::isAdult").unwrap();
    assert_eq!(Some("Closure".to_string()), definition.class());
    assert!(Value::Array(php_array!["Closure", "fromCallable"]).identical(&definition.factory()));
    assert_calls(&definition, Reference::new("app.rules"), "isAdult");
    assert!(definition.is_lazy());
    assert!(!definition.is_public());
    assert_tag(&definition, "app.rule", bare());
    assert!(!container.has("app.rules::notExposed"));
}

#[test]
fn testStaticMethodsDontReferenceTheDeclaringService() {
    let mut container = container();
    autoconfigured(&mut container, "app.rules", "Rules");

    process(&mut container).unwrap();

    let definition = container.get_definition("app.rule.is_even").unwrap();
    assert_calls(&definition, f("Rules"), "isEven");
    assert!(!definition.is_lazy());
    assert_tag(
        &definition,
        "app.rule",
        php_array![php_array!["priority" => 10_i64]],
    );
}

#[test]
fn testEachServiceOfTheSameClassGetsItsOwnClosureServices() {
    let mut container = container();
    register_interface(&mut container, "RuleInterface");
    let ids = ["app.foo_rule", "app.spare_rule"];
    for id in ids {
        autoconfigured(&mut container, id, "FooRule");
    }

    process(&mut container).unwrap();

    for id in ids {
        assert_calls(
            &container
                .get_definition(&format!("{id}::evaluate"))
                .unwrap(),
            Reference::new(id),
            "evaluate",
        );
    }
}

/// `$container->getDefinition('app.rules::isAdult')->setPublic(true)`.
#[derive(Debug, Clone, Copy)]
struct ExposeIsAdult;

impl CompilerPassInterface for ExposeIsAdult {
    fn class(&self) -> &'static str {
        "ExposeIsAdult"
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        container
            .get_definition("app.rules::isAdult")?
            .set_public(true);
        Ok(())
    }
}

#[test]
fn testTheDeclaringServiceIsInstantiatedOnTheFirstCall() {
    let instantiations = Arc::new(AtomicUsize::new(0));
    let mut container = container_counting(&instantiations);
    autoconfigured(&mut container, "app.rules", "Rules");
    container
        .add_compiler_pass(Pass::new(ExposeIsAdult), PassType::BeforeOptimization, 0)
        .unwrap();
    support::compile(&mut container, false).unwrap();
    let container = Arc::new(Mutex::new(container));
    container
        .lock()
        .unwrap()
        .set_shared(Arc::downgrade(&container));

    let is_adult = container
        .lock()
        .unwrap()
        .get("app.rules::isAdult", InvalidBehavior::Exception)
        .unwrap()
        .unwrap();
    let is_adult = Closure::from_value(&is_adult).unwrap();
    assert_eq!(0, instantiations.load(Ordering::SeqCst));

    for (age, expected) in [(20, true), (10, false)] {
        assert!(Value::Bool(expected).identical(&is_adult.invoke(&[Value::Int(age)]).unwrap()));
    }
    assert_eq!(1, instantiations.load(Ordering::SeqCst));
}

#[test]
fn testNothingIsRegisteredWithoutAutoconfiguration() {
    let mut container = container();
    container.register("app.rules", Some(&f("Rules"))).unwrap();

    process(&mut container).unwrap();

    assert!(!container.has("app.rules::isAdult"));
}

#[test]
fn testNothingIsRegisteredWhenAttributesAreIgnored() {
    let mut container = container();
    autoconfigured(&mut container, "app.rules", "Rules")
        .add_tag("container.ignore_attributes", PhpArray::new());

    process(&mut container).unwrap();

    assert!(!container.has("app.rules::isAdult"));
}

#[test]
fn testAbstractServicesGetNoClosureService() {
    let mut container = container();
    register_interface(&mut container, "RuleInterface");
    autoconfigured(&mut container, "app.abstract_rule", "FooRule").set_abstract(true);

    process(&mut container).unwrap();

    assert!(!container.has("app.abstract_rule::evaluate"));
}

#[test]
fn testAnInheritedMethodIsStillAttributed() {
    let mut container = container();
    autoconfigured(&mut container, "app.inherits", "InheritsMethod");

    process(&mut container).unwrap();

    let definition = container.get_definition("app.inherits::evaluate").unwrap();
    assert_calls(&definition, Reference::new("app.inherits"), "evaluate");
    assert_tag(&definition, "app.rule", bare());
}

#[test]
fn testOverridingTheMethodDropsTheAttribute() {
    let mut container = container();
    autoconfigured(&mut container, "app.overrides", "OverridesMethod");

    process(&mut container).unwrap();

    assert!(!container.has("app.overrides::evaluate"));
}

#[test]
fn testAttributeIsInheritedFromTheInterface() {
    let mut container = container();
    register_interface(&mut container, "RuleInterface");
    autoconfigured(&mut container, "app.foo_rule", "FooRule");

    process(&mut container).unwrap();

    let definition = container.get_definition("app.foo_rule::evaluate").unwrap();
    assert_calls(&definition, Reference::new("app.foo_rule"), "evaluate");
    assert_tag(&definition, "app.rule", bare());
}

#[test]
fn testTheInterfaceItselfGetsNoClosureService() {
    let mut container = container();
    register_interface(&mut container, "RuleInterface");

    process(&mut container).unwrap();

    assert!(!container.has(&format!("{}::evaluate", f("RuleInterface"))));
}

#[test]
fn testInterfacesWithoutADefinitionAreIgnored() {
    let mut container = container();
    autoconfigured(&mut container, "app.foo_rule", "FooRule");

    process(&mut container).unwrap();

    assert!(!container.has("app.foo_rule::evaluate"));
}

#[test]
fn testAttributeOnTheClassWinsOverTheInterface() {
    let mut container = container();
    register_interface(&mut container, "RuleInterface");
    autoconfigured(&mut container, "app.bar_rule", "BarRule");

    process(&mut container).unwrap();

    let definition = container.get_definition("app.bar_rule::evaluate").unwrap();
    assert_tag(&definition, "app.rule", PhpArray::new());
    assert_tag(&definition, "app.other_rule", bare());
}

#[test]
fn testTheSubInterfaceWinsOverTheOneItExtends() {
    for interfaces in [
        ["RuleInterface", "SubRuleInterface"],
        ["SubRuleInterface", "RuleInterface"],
    ] {
        let mut container = container();
        for interface in interfaces {
            register_interface(&mut container, interface);
        }
        autoconfigured(&mut container, "app.sub_rule", "SubRule");

        process(&mut container).unwrap();

        let definition = container.get_definition("app.sub_rule::evaluate").unwrap();
        assert_tag(&definition, "app.rule", PhpArray::new());
        assert_tag(&definition, "app.sub_rule", bare());
    }
}

#[test]
fn testAbstractMethodsReachTheClassesImplementingThem() {
    let mut container = container();
    register_interface(&mut container, "AbstractRule");
    autoconfigured(&mut container, "app.concrete_rule", "ConcreteRule");

    process(&mut container).unwrap();

    let definition = container
        .get_definition("app.concrete_rule::evaluate")
        .unwrap();
    assert_calls(&definition, Reference::new("app.concrete_rule"), "evaluate");
    assert_tag(
        &definition,
        "app.rule",
        php_array![php_array!["key" => "concrete"]],
    );
}

#[test]
fn testTagDeclaredWithANameKey() {
    let mut container = container();
    autoconfigured(&mut container, "app.rules", "Rules");

    process(&mut container).unwrap();

    assert_tag(
        &container.get_definition("app.rules::isMinor").unwrap(),
        "app.rule",
        php_array![php_array!["priority" => -5_i64]],
    );
}

/// The `key` attribute of the tag of each class that implements `interface`.
#[track_caller]
fn assert_computed_keys(interface: &str, classes: &[(&str, &str)]) {
    let mut container = container();
    register_interface(&mut container, interface);
    for (class, _) in classes {
        autoconfigured(&mut container, class, class);
    }

    process(&mut container).unwrap();

    for (class, key) in classes {
        assert_tag(
            &container
                .get_definition(&format!("{class}::evaluate"))
                .unwrap(),
            "app.rule",
            php_array![php_array!["key" => *key]],
        );
    }
}

#[test]
fn testTagAttributesComputedByACallable() {
    assert_computed_keys(
        "CallableRuleInterface",
        &[
            ("CallableRule", "callable"),
            ("OtherCallableRule", "other callable"),
        ],
    );
}

#[test]
fn testTagAttributesComputedByAClosure() {
    assert_computed_keys(
        "ClosureTagInterface",
        &[
            ("ClosureTagRule", "closure"),
            ("OtherClosureTagRule", "other closure"),
        ],
    );
}

#[test]
fn testTheRelayTagIsRemovedFromEveryService() {
    let mut container = container();
    register_interface(&mut container, "RuleInterface");
    autoconfigured(&mut container, "app.rules", "Rules");
    autoconfigured(&mut container, "app.foo_rule", "FooRule");

    process(&mut container).unwrap();

    for (id, definition) in container.get_definitions().iter() {
        if definition.has_tag("container.excluded") {
            continue;
        }
        assert!(
            !definition.has_tag(RegisterCallableServicesPass::TAG),
            "Service \"{id}\" still carries the relay tag."
        );
    }
}

#[test]
fn testAClosureServiceCanImplementAnInterface() {
    let mut container = container();
    autoconfigured(&mut container, "app.exporters", "Exporters");

    process(&mut container).unwrap();

    for (method, target) in [
        ("exportCsv", Value::from(Reference::new("app.exporters"))),
        ("exportTsv", Value::from(f("Exporters"))),
    ] {
        let definition = container
            .get_definition(&format!("app.exporters::{method}"))
            .unwrap();
        assert_eq!(Some(f("ExporterInterface")), definition.class());
        assert_calls(&definition, target, method);
        assert!(definition.is_lazy());
    }
}

#[test]
fn testTargetRegistersANamedAutowiringAlias() {
    let mut container = container();
    autoconfigured(&mut container, "app.exporters", "Exporters");

    process(&mut container).unwrap();

    for (alias, id) in [
        (
            format!("{} $csv", f("ExporterInterface")),
            "app.exporters::exportCsv",
        ),
        (
            "Closure $htmlExporter".to_string(),
            "app.exporters::exportHtml",
        ),
        (
            ".Closure $html exporter".to_string(),
            "app.exporters::exportHtml",
        ),
    ] {
        assert_eq!(id, container.get_alias(&alias).unwrap().id());
    }
}

#[test]
fn testTagsKeyedByNameAreRejected() {
    let mut container = container();
    autoconfigured(&mut container, "app.keyed", "KeyedTags");

    assert_refused(
        &mut container,
        "must be a list of tags, as everywhere else tags are declared, not a map keyed by tag name.",
    );
}

#[test]
fn testNonScalarTagAttributesAreRejected() {
    let mut container = container();
    autoconfigured(&mut container, "app.bad", "BadAttributes");

    assert_refused(
        &mut container,
        "The \"handler\" attribute of the \"app.rule\" tag declared by \"#[AsCallable]\" on \"Symfony\\Component\\DependencyInjection\\Tests\\Fixtures\\RegisterCallableServicesPass\\BadAttributes::evaluate()\" must be of a scalar type, \"stdClass\" given.",
    );
}

#[test]
fn testNonPublicMethodsAreRejected() {
    let mut container = container();
    autoconfigured(&mut container, "app.hidden", "NonPublicMethod");

    assert_refused(
        &mut container,
        "The \"#[AsCallable]\" attribute cannot be used on the non-public method \"Symfony\\Component\\DependencyInjection\\Tests\\Fixtures\\RegisterCallableServicesPass\\NonPublicMethod::hidden()\".",
    );
}

#[test]
fn testCollidingIdsAreRejected() {
    let mut container = container();
    autoconfigured(&mut container, "app.rules", "Rules");
    container
        .register("app.rule.is_even", Some("stdClass"))
        .unwrap();

    assert_refused(
        &mut container,
        "Cannot register the service \"app.rule.is_even\"",
    );
}

#[test]
fn testIdAndTargetAreRejectedOnInheritedMethods() {
    let mut container = container();
    autoconfigured(&mut container, "app.child", "FixedIdChild");

    assert_refused(
        &mut container,
        &format!(
            "The \"id\" and \"target\" options of \"#[AsCallable]\" cannot be used on the inherited method \"{}::evaluate()\": every service inheriting it would claim them.",
            f("FixedIdMethod")
        ),
    );
}

#[test]
fn testLazyMustBeASingleMethodInterface() {
    for (class, method, given) in [
        ("NotAnInterfaceAdapter", "count", "ArrayObject"),
        ("TooManyMethodsAdapter", "current", "Iterator"),
    ] {
        let mut container = container();
        autoconfigured(&mut container, "app.adapter", class);

        assert_refused(
            &mut container,
            &format!(
                "The \"lazy\" option of \"#[AsCallable]\" on \"{}::{method}()\" must be a boolean or an interface that has exactly one method, \"{given}\" given.",
                f(class)
            ),
        );
    }
}

#[test]
fn testDuplicateTargetsAreRejected() {
    let mut container = container();
    autoconfigured(&mut container, "app.exporters", "Exporters");
    autoconfigured(&mut container, "app.duplicate", "DuplicateTarget");

    assert_refused(
        &mut container,
        &format!(
            "Cannot bind the target \"csv\" declared by \"#[AsCallable]\" on \"{}::export()\" because the \"{} $csv\" alias already exists.",
            f("DuplicateTarget"),
            f("ExporterInterface")
        ),
    );
}

#[test]
fn testIdAndTargetAreRejectedOnInterfaceMethods() {
    for interface in ["IdOnInterface", "TargetOnInterface"] {
        let mut container = container();
        register_interface(&mut container, interface);

        assert_refused(
            &mut container,
            &format!(
                "The \"id\" and \"target\" options of \"#[AsCallable]\" cannot be used on the abstract method \"{}::evaluate()\": every service implementing it would claim them.",
                f(interface)
            ),
        );
    }
}
