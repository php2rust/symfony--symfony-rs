//! The constraint and the validator of an application as PHP objects, and
//! the calls that the validator makes by name on its context, checked
//! against `tests/data/objects_by_name.json`, recorded by
//! `oracle/recorders/objects_by_name.php` (`scripts/record.sh
//! objects-by-name`). Each case here makes the same calls as the recorder's
//! case of the same name.
//!
//! Upstream: none

use std::sync::{Arc, LazyLock, Mutex, Once};

use php2rs_compatibility_tools::value::args::Parameter;
use php2rs_compatibility_tools::value::object::GenericObject;
use php2rs_compatibility_tools::value::reflection::{ClassInfo, PropertyInfo};
use php2rs_compatibility_tools::value::vectors::{Outcome, outcome};
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value, json, php_array};
use php2rs_rustfony_validator::constraints::all::All;
use php2rs_rustfony_validator::constraints::arguments::{Arguments, nested_one, new_constraint};
use php2rs_rustfony_validator::constraints::object_constraint_validator::ObjectConstraintValidator;
use php2rs_rustfony_validator::constraints::{self, Common, object_constraint};
use php2rs_rustfony_validator::container_constraint_validator_factory::ContainerConstraintValidatorFactory;
use php2rs_rustfony_validator::groups::Groups;
use php2rs_rustfony_validator::validator::{ConstraintObject, Constraints, ValidatorInterface};
use php2rs_rustfony_validator::{ConstraintRef, ConstraintViolationList, Error, ValidatorBuilder};
use rstest::rstest;
use symfony_dependency_injection::container::Container;
use symfony_type_info::class_table;

const EXCEPTIONS: &str = "Symfony\\Component\\Validator\\Exception\\";

static RECORDED: LazyLock<serde_json::Value> =
    LazyLock::new(|| serde_json::from_str(include_str!("data/objects_by_name.json")).unwrap());

fn recorded(name: &str) -> Outcome {
    let mut cases = RECORDED.as_array().unwrap().iter();
    let case = cases.find(|case| case["name"] == name).unwrap();
    outcome(&case["outcome"]).unwrap()
}

/// `class InStock extends Constraint`, with its properties.
#[derive(Debug)]
struct InStock(PhpArray);

impl PhpObject for InStock {
    fn class(&self) -> &'static str {
        "InStock"
    }

    fn properties(&self) -> PhpArray {
        self.0.clone()
    }

    fn instance_of(&self, class: &str) -> bool {
        class == "Symfony\\Component\\Validator\\Constraint"
    }

    fn call_method(&self, name: &str, _: &[Value]) -> Option<Result<Value, Thrown>> {
        Some(Ok(match name {
            "validatedBy" if self.0.get(&"mode".into()) == Some(&"not_a_service".into()) => {
                "InStockValidator".into()
            }
            "validatedBy" => "shop.in_stock".into(),
            "getTargets" => php_array!["class", "property"].into(),
            _ => return None,
        }))
    }
}

/// `new InStock(...$arguments)`, and its class for mapping files.
fn in_stock(arguments: Arguments) -> ConstraintRef {
    static DECLARED: Once = Once::new();
    DECLARED.call_once(|| {
        let parameters = [
            ("mode", "plain".into()),
            ("message", "{{ value }} is not in stock.".into()),
            ("groups", Value::Null),
            ("payload", Value::Null),
        ];
        let parameters = parameters.map(|(name, default)| Parameter::optional(name, default));
        object_constraint::register_class("InStock", parameters.to_vec(), |arguments| {
            let names = ["mode", "message", "groups", "payload"];
            let properties = names.into_iter().zip(arguments.iter().cloned());
            Ok(Value::new_object(InStock(properties.collect())))
        });
    });
    new_constraint("InStock", arguments).unwrap()
}

fn with_mode(mode: &str) -> ConstraintRef {
    in_stock(Arguments::positional([mode.into()]))
}

fn built_in(class: &str) -> Value {
    let class = format!("Symfony\\Component\\Validator\\Constraints\\{class}");
    ConstraintObject::value(new_constraint(&class, Arguments::new()).unwrap())
}

fn call(object: &Value, method: &str, arguments: &[Value]) -> Result<Value, Thrown> {
    let object = object.as_object().unwrap();
    object
        .call_method(method, arguments)
        .unwrap_or_else(|| panic!("{} has no method {method}", object.class()))
}

fn count(value: &Value) -> i64 {
    value.as_object().unwrap().php_count().unwrap().unwrap()
}

/// `class InStockValidator extends ConstraintValidator`.
#[derive(Debug, Default)]
struct InStockValidator {
    context: Mutex<Value>,
}

impl InStockValidator {
    fn validate(&self, value: &Value, constraint: &Value) -> Result<(), Thrown> {
        let context = self.context.lock().unwrap().clone();
        let property = |name: &str| constraint.as_object().unwrap().property(name.as_bytes());
        let message = property("message").unwrap();
        let add = |message: Value, parameters: PhpArray| {
            call(&context, "addViolation", &[message, parameters.into()]).map(drop)
        };
        match &*property("mode")
            .unwrap()
            .to_php_string()
            .unwrap()
            .to_string()
        {
            "plain" | "not_a_service" => add(message, php_array!["{{ value }}" => value.clone()]),
            "without_parameters" => add(message, PhpArray::new()),
            "built" => built(&context, message, value),
            "added_twice" => added_twice(&context, message),
            "in_context" => {
                let validator = call(&context, "getValidator", &[])?;
                let validator = call(&validator, "inContext", std::slice::from_ref(&context))?;
                let constraints = [
                    built_in("NotBlank"),
                    ConstraintObject::value(in_stock(Arguments::new())),
                ];
                let constraints = PhpArray::list(constraints).into();
                let nested = call(&validator, "atPath", &["nested".into()])?;
                call(
                    &nested,
                    "validate",
                    &["".into(), constraints, "Default".into()],
                )?;
                let other = call(&validator, "atPath", &["[other]".into()])?;
                call(&other, "validate", &[Value::Null, built_in("NotNull")])?;
                let violations = count(&call(&validator, "getViolations", &[])?);
                add(
                    "{{ count }} so far".into(),
                    php_array!["{{ count }}" => violations],
                )
            }
            "another_validation" => {
                let validator = call(&context, "getValidator", &[])?;
                let violations = call(&validator, "validate", &["".into(), built_in("NotBlank")])?;
                let first = call(&violations, "get", &[0.into()])?;
                let offset = violations.as_object().unwrap().offset_get(&0.into());
                let text = format!(
                    "{} {} {}",
                    count(&violations),
                    call(&first, "getMessage", &[])?.to_php_string().unwrap(),
                    call(&offset.unwrap()?, "getCode", &[])?
                        .to_php_string()
                        .unwrap()
                );
                add(text.as_str().into(), PhpArray::new())
            }
            "started_context" => started_context(&context),
            "describes" => add(describes(&context, &property)?, PhpArray::new()),
            "unexpected_value" => Err(unexpected("UnexpectedValueException")),
            "unexpected_type" => Err(unexpected("UnexpectedTypeException")),
            _ => Err(Thrown::new("DomainException", "The value is refused.", 7)),
        }
    }
}

fn unexpected(class: &str) -> Thrown {
    let message = "Expected argument of type \"integer\", \"string\" given";
    Thrown::new(format!("{EXCEPTIONS}{class}"), message, 0)
}

fn built(context: &Value, message: Value, value: &Value) -> Result<(), Thrown> {
    let parameters = php_array!["{{ value }}" => "x"];
    let mut builder = call(context, "buildViolation", &[message, parameters.into()])?;
    let calls: [(&str, &[Value]); 7] = [
        ("atPath", &["first".into()]),
        ("atPath", &["[second]".into()]),
        ("setParameter", &["{{ value }}".into(), value.clone()]),
        ("setInvalidValue", &["another".into()]),
        ("setPlural", &[2.into()]),
        ("setCode", &["a-code".into()]),
        ("setCause", &["a cause".into()]),
    ];
    for (method, arguments) in calls {
        builder = call(&builder, method, arguments)?;
    }
    call(&builder, "addViolation", &[]).map(drop)
}

fn added_twice(context: &Value, message: Value) -> Result<(), Thrown> {
    let builder = call(context, "buildViolation", &[message])?;
    let parameters = |value: i64| [php_array!["{{ value }}" => value].into()];
    let first = call(&builder, "setParameters", &parameters(1))?;
    call(
        &call(&first, "disableTranslation", &[])?,
        "addViolation",
        &[],
    )?;
    let second = call(&builder, "setParameters", &parameters(2))?;
    let second = call(&second, "setTranslationDomain", &["shop".into()])?;
    call(&second, "atPath", &["later".into()])?;
    call(&builder, "addViolation", &[]).map(drop)
}

fn started_context(context: &Value) -> Result<(), Thrown> {
    let validator = call(context, "getValidator", &[])?;
    let started = call(&validator, "startContext", &["a root".into()])?;
    let at = call(&started, "atPath", &["a".into()])?;
    let at = call(&at, "validate", &["".into(), built_in("NotBlank")])?;
    let at = call(&at, "atPath", &["b".into()])?;
    let arguments = Arguments::positional(["without_parameters".into(), "none".into()]);
    let constraint = ConstraintObject::value(in_stock(arguments));
    let at = call(&at, "validate", &[Value::Null, constraint])?;
    let violations = call(&at, "getViolations", &[])?;
    for (_, violation) in violations.as_object().unwrap().traverse().unwrap()? {
        let path = call(&violation, "getPropertyPath", &[])?;
        let message = call(&violation, "getMessage", &[])?;
        let text = format!(
            "{}: {}",
            path.to_php_string().unwrap(),
            message.to_php_string().unwrap()
        );
        call(context, "addViolation", &[text.as_str().into()])?;
    }
    Ok(())
}

fn describes(context: &Value, property: &dyn Fn(&str) -> Option<Value>) -> Result<Value, Thrown> {
    let told = php_array![
        call(context, "getRoot", &[])?,
        call(context, "getValue", &[])?,
        call(context, "getObject", &[])?.is_null(),
        call(context, "getGroup", &[])?,
        call(context, "getClassName", &[])?,
        call(context, "getPropertyName", &[])?,
        call(context, "getPropertyPath", &[])?,
        call(context, "getPropertyPath", &["sub".into()])?,
        count(&call(context, "getViolations", &[])?),
        property("groups").unwrap_or_default(),
        property("payload").unwrap_or_default()
    ];
    let encoded = json::encode(&told.into(), 0, 512).unwrap();
    Ok(encoded.json.unwrap().as_str().into())
}

impl PhpObject for InStockValidator {
    fn class(&self) -> &'static str {
        "InStockValidator"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class == "Symfony\\Component\\Validator\\ConstraintValidatorInterface"
    }

    fn methods(&self) -> Vec<String> {
        vec!["validateInContext".to_owned()]
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        assert_eq!(name, "validateInContext");
        let old = std::mem::replace(&mut *self.context.lock().unwrap(), arguments[2].clone());
        let result = self.validate(&arguments[0], &arguments[1]);
        *self.context.lock().unwrap() = old;
        Some(result.map(|()| Value::Null))
    }
}

fn validator(mapping: Option<&str>) -> Arc<dyn ValidatorInterface> {
    let object = Value::new_object(InStockValidator::default());
    let container = Container::new(None);
    container.set("shop.in_stock", Some(object)).unwrap();
    constraints::register_validator("InStockValidator", || {
        let object = Value::new_object(InStockValidator::default());
        Some(Arc::new(ObjectConstraintValidator::of(&object)?))
    });
    let factory = ContainerConstraintValidatorFactory::new(container);
    let mut builder = ValidatorBuilder::new();
    builder.set_constraint_validator_factory(Arc::new(factory));
    if let Some(mapping) = mapping {
        builder.add_yaml_mapping(mapping).unwrap();
    }
    builder.get_validator()
}

/// What a violation tells.
fn told(violations: &ConstraintViolationList) -> Value {
    let told = violations.iter().map(|violation| {
        let constraint = violation.get_constraint().unwrap();
        let class_or_value = |value: &Value| match value.as_object() {
            Some(object) => object.class().into(),
            None => value.clone(),
        };
        php_array![
            violation.get_message().to_value(),
            violation.get_message_template(),
            violation.get_parameters().clone(),
            violation.get_property_path(),
            class_or_value(violation.get_invalid_value()),
            violation.get_plural().map_or(Value::Null, Value::from),
            violation.get_code().map_or(Value::Null, Value::from),
            violation.get_cause().clone(),
            constraint.class(),
            PhpArray::list(constraint.groups().into_iter().map(Value::from)),
            class_or_value(violation.get_root())
        ]
        .into()
    });
    PhpArray::list(told).into()
}

fn check(name: &str, violations: Result<ConstraintViolationList, Error>) {
    let actual = match violations {
        Ok(violations) => Outcome::Value(told(&violations)),
        Err(error) => {
            let thrown = error.to_thrown();
            Outcome::Throws {
                class: thrown.class,
                message: thrown.message.to_string(),
            }
        }
    };
    assert_eq!(actual, recorded(name));
}

#[rstest]
fn a_validator_calls_its_context(
    #[values(
        "plain",
        "without_parameters",
        "built",
        "added_twice",
        "in_context",
        "another_validation",
        "started_context",
        "describes",
        "unexpected_value",
        "unexpected_type",
        "throws",
        "not_a_service"
    )]
    mode: &str,
) {
    let constraint = Some(Constraints::One(with_mode(mode)));
    check(
        mode,
        validator(None).validate(&"a ball".into(), constraint, None),
    );
}

#[test]
fn a_constraint_has_its_groups_and_payload() {
    let list = |names: &[&str]| PhpArray::list(names.iter().map(|&name| name.into())).into();
    let first = Arguments::positional(["describes".into()])
        .named("groups", list(&["a", "b"]))
        .named("payload", "p".into());
    let second = Arguments::new().named("groups", list(&["c"]));
    let constraints = Constraints::List(vec![in_stock(first), in_stock(second)]);
    let groups = Groups::from(["b", "a"]);
    check(
        "groups",
        validator(None).validate(&"a".into(), Some(constraints), Some(groups)),
    );
}

/// `new $class([new InStock(), new InStock('built')])`.
fn composite(class: &str, nested: Value) -> ConstraintRef {
    let class = format!("Symfony\\Component\\Validator\\Constraints\\{class}");
    new_constraint(&class, Arguments::positional([nested])).unwrap()
}

#[rstest]
#[case::in_all("in_all", "All", php_array!["x" => 1, "y" => 2])]
#[case::sequentially("sequentially", "Sequentially", 1)]
fn a_constraint_is_in_a_composite_one(
    #[case] name: &str,
    #[case] class: &str,
    #[case] value: impl Into<Value>,
) {
    let nested = [in_stock(Arguments::new()), with_mode("built")].map(ConstraintObject::value);
    let constraint = composite(class, PhpArray::list(nested).into());
    check(
        name,
        validator(None).validate(&value.into(), Some(constraint.into()), None),
    );
}

#[test]
fn a_constraint_is_in_a_collection() {
    let nested = php_array!["x" => ConstraintObject::value(with_mode("in_context"))];
    let constraint = composite("Collection", nested.into());
    let value = php_array!["x" => 1].into();
    check(
        "in_collection",
        validator(None).validate(&value, Some(constraint.into()), None),
    );
}

#[rstest]
#[case::options("mapped", "{ mode: built }", None)]
#[case::no_options("mapped_without_options", "~", None)]
#[case::groups(
    "mapped_with_groups",
    "{ mode: describes, groups: [checkout] }",
    Some("checkout")
)]
#[case::unknown_option("mapped_with_an_unknown_option", "{ unknown: 1 }", None)]
fn a_mapping_file_names_the_constraint(
    #[case] name: &str,
    #[case] options: &str,
    #[case] group: Option<&str>,
) {
    in_stock(Arguments::new());
    let mut class = ClassInfo::new("Stock");
    class.properties.push(PropertyInfo::new("quantity"));
    class_table::declare_class(class);
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("mapping.yaml");
    let mapping = format!(
        "Stock:\n  constraints:\n    - \\InStock: {{ mode: describes, payload: [1] }}\n  properties:\n    quantity:\n      - \\InStock: {options}\n"
    );
    std::fs::write(&file, mapping).unwrap();
    let stock = Value::new_object(GenericObject::new("Stock", php_array!["quantity" => 3]));
    check(
        name,
        validator(file.to_str()).validate(&stock, None, group.map(Groups::from)),
    );
}

#[test]
fn an_object_of_another_class_is_no_constraint() {
    let nested = nested_one(Value::new_object(GenericObject::new(
        "Stock",
        PhpArray::new(),
    )));
    let error = All::new(vec![nested], Common::default()).unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Validator\\Exception\\ConstraintDefinitionException"));
}
