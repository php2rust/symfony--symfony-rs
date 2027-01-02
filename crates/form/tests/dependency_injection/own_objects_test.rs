//! Form types, a type extension, transformers, a data mapper, listeners and
//! a subscriber of an application's own classes, as
//! `oracle/recorders/form_objects.php` recorded them.
//!
//! Upstream: none

#![expect(
    clippy::unwrap_used,
    reason = "test helpers; a panic is a test failure"
)]

use std::sync::Arc;

use php2rs_compatibility_tools::value::object::Closure;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, Thrown, Value, ops, php_array};
use php2rs_rustfony_form::dependency_injection::services::register_classes;
use php2rs_rustfony_form::form_factory_interface::FormFactoryRef;
use php2rs_rustfony_form::form_type_extension_interface::FormTypeExtensionRef;
use php2rs_rustfony_form::forms;
use php2rs_rustfony_form::objects::factory::factory_value;
use php2rs_rustfony_form::objects::types::{OwnFormType, OwnTypeExtension};
use rstest::{fixture, rstest};
use serde_json::{Map, Value as Json, json};
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::exception::to_thrown;

const FORM: &str = "Symfony\\Component\\Form";
const TEXT_TYPE: &str = "Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType";
const FORM_TYPE: &str = "Symfony\\Component\\Form\\Extension\\Core\\Type\\FormType";
const FAILED: &str = "Symfony\\Component\\Form\\Exception\\TransformationFailedException";
const SUBSCRIBER: &str = "Symfony\\Component\\EventDispatcher\\EventSubscriberInterface";

type Given = Result<Value, Thrown>;
type Method = fn(&Value, &str, &[Value]) -> Option<Given>;

/// An object of one of the recorder's classes, whose methods are `method`.
#[derive(Debug)]
struct Own {
    class: &'static str,
    interfaces: &'static [&'static str],
    method: Method,
}

impl Own {
    fn value(&self) -> Value {
        Value::new_object(Self { ..*self })
    }
}

impl PhpObject for Own {
    fn class(&self) -> &str {
        self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let interface = |name: &&str| class == format!("{FORM}\\{name}");
        class == self.class
            || self.interfaces.contains(&class)
            || self.interfaces.iter().any(interface)
    }

    fn methods(&self) -> Vec<String> {
        ["preSubmit", "first", "second", "postSubmit"]
            .map(str::to_owned)
            .to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Given> {
        (self.method)(&self.value(), name, arguments)
    }
}

static CENTS: Own = Own {
    class: "CentsTransformer",
    interfaces: &["DataTransformerInterface"],
    method: cents,
};
static AMOUNT: Own = Own {
    class: "AmountType",
    interfaces: &["FormTypeInterface"],
    method: amount_type,
};
static ORDER: Own = Own {
    class: "OrderType",
    interfaces: &["FormTypeInterface", "DataMapperInterface"],
    method: order_type,
};
static HINT: Own = Own {
    class: "HintExtension",
    interfaces: &["FormTypeExtensionInterface"],
    method: hint_extension,
};
static EVENTS: Own = Own {
    class: "OrderSubscriber",
    interfaces: &[SUBSCRIBER],
    method: subscriber,
};

/// `$object->$method(...$arguments)`.
fn call(object: &Value, method: &str, arguments: &[Value]) -> Given {
    let object = object.as_object().unwrap();
    let missing = || panic!("{}::{method}()", object.class());
    object
        .call_method(method, arguments)
        .unwrap_or_else(missing)
}

fn string(value: &Value) -> String {
    let text = value.to_php_string().unwrap_or_default();
    text.to_string_lossy().into_owned()
}

/// `$array[$key] ?? null`.
fn item(array: &Value, key: &str) -> Value {
    let found = array.as_array().and_then(|array| array.get(&key.into()));
    found.cloned().unwrap_or_default()
}

/// `$array + [$key => $value]`.
fn with(array: &Value, key: &str, value: impl Into<Value>) -> Value {
    let mut array = array.as_array().cloned().unwrap_or_default();
    if array.get(&key.into()).is_none() {
        array.insert(key, value.into());
    }
    array.into()
}

/// `[$key => $value] + $array` in the order of `$array`.
fn set(array: &Value, key: &str, value: impl Into<Value>) -> Value {
    let mut array = array.as_array().cloned().unwrap_or_default();
    array.insert(key, value.into());
    array.into()
}

/// `$object->$property`.
fn property(object: &Value, name: &str) -> Value {
    object
        .as_object()
        .unwrap()
        .property(name.as_bytes())
        .unwrap_or_default()
}

/// `$view->vars[$key] = $value`.
fn set_var(view: &Value, key: &str, value: impl Into<Value>) {
    let vars = set(&property(view, "vars"), key, value);
    view.as_object()
        .unwrap()
        .set_property(b"vars", vars)
        .unwrap()
        .unwrap();
}

/// `new $class(...$arguments)`.
fn construct(class: &str, arguments: &PhpArray) -> Given {
    let mut registry = ClassRegistry::new();
    register_classes(&mut registry);
    let class = registry.class(&format!("{FORM}\\{class}")).unwrap();
    let constructor = class.constructor.clone().unwrap();
    constructor.call(arguments).map_err(to_thrown)
}

fn closure(call: impl Fn(&Value) -> Given + Send + Sync + 'static) -> Value {
    Closure::throwing_object(move |arguments| call(&arguments[0]))
}

fn cents(_: &Value, name: &str, arguments: &[Value]) -> Option<Given> {
    let text = string(&arguments[0]);
    Some(match (name, text.as_str()) {
        ("transform", _) if arguments[0].is_null() => Ok("".into()),
        ("transform", _) => Ok(format!("{text} cents").into()),
        ("reverseTransform", "free") => construct(
            "Exception\\TransformationFailedException",
            &php_array![
                "Not a price.",
                3,
                Value::Null,
                "The price {{ p }} is wrong.",
                php_array!["{{ p }}" => "free"],
            ],
        )
        .and_then(|exception| Err(Thrown::from_object(exception.as_object().unwrap().clone()))),
        ("reverseTransform", "broken") => {
            Err(Thrown::new("DomainException", "No prices today.", 5))
        }
        ("reverseTransform", _) if arguments[0].is_null() => Ok(Value::Null),
        ("reverseTransform", _) => Ok(text.replace(" cents", "").into()),
        _ => return None,
    })
}

fn amount_type(_: &Value, name: &str, arguments: &[Value]) -> Option<Given> {
    Some(match name {
        "buildForm" => call(&arguments[0], "addModelTransformer", &[CENTS.value()]),
        "getParent" => Ok(TEXT_TYPE.into()),
        _ => return None,
    })
}

fn subscriber(_: &Value, name: &str, arguments: &[Value]) -> Option<Given> {
    if name == "getSubscribedEvents" {
        let submit = php_array![php_array!["first", 1], php_array!["second", 5]];
        return Some(Ok(php_array![
            "form.pre_submit" => "preSubmit",
            "form.submit" => submit,
            "form.post_submit" => php_array!["postSubmit", 2],
        ]
        .into()));
    }
    let event = &arguments[0];
    let data = call(event, "getData", &[]).unwrap();
    let data = match name {
        "preSubmit" => {
            let note = item(&data, "note");
            set(&data, "note", format!("{}!", string(&note).trim()))
        }
        "first" => {
            let seen = string(&item(&data, "seen"));
            with(&data, "events", format!("{seen}first"))
        }
        "second" => with(&data, "seen", "second,"),
        "postSubmit" => return Some(post_submit(event)),
        _ => return None,
    };
    Some(call(event, "setData", &[data]))
}

fn post_submit(event: &Value) -> Given {
    let note = call(&call(event, "getForm", &[])?, "get", &["note".into()])?;
    if call(&note, "getData", &[])? == "bad!".into() {
        let arguments = php_array!["A bad note.", Value::Null, php_array!["%n%" => "bad"]];
        call(&note, "addError", &[construct("FormError", &arguments)?])?;
    }
    Ok(Value::Null)
}

fn order_type(this: &Value, name: &str, arguments: &[Value]) -> Option<Given> {
    Some(match name {
        "configureOptions" => order_options(&arguments[0]),
        "buildForm" => build_order(this, &arguments[0], &arguments[1]),
        "buildView" => order_view(arguments),
        "finishView" => {
            let amount = item(&property(&arguments[0], "children"), "amount");
            let currency = item(&arguments[2], "currency");
            let attr = item(&property(&amount, "vars"), "attr");
            set_var(&amount, "attr", set(&attr, "data-currency", currency));
            Ok(Value::Null)
        }
        "mapDataToForms" => map_data_to_forms(arguments),
        "mapFormsToData" => map_forms_to_data(arguments),
        "getBlockPrefix" => Ok("shop_order".into()),
        _ => return None,
    })
}

fn order_options(resolver: &Value) -> Given {
    let defaults = php_array!["currency" => "EUR", "locked" => false];
    call(resolver, "setDefaults", &[defaults.into()])?;
    call(
        resolver,
        "setAllowedTypes",
        &["currency".into(), "string".into()],
    )
}

fn build_order(this: &Value, builder: &Value, options: &Value) -> Given {
    let label = php_array!["label" => item(options, "currency"), "required" => false];
    let hint = php_array!["hint" => "Say something"];
    let is_locked = item(options, "locked").is_truthy();
    let add_card = closure(move |event| {
        let gift = item(&call(event, "getData", &[])?, "gift");
        if gift.is_truthy() && !is_locked {
            let form = call(event, "getForm", &[])?;
            let name = string(&call(&form, "getName", &[])?);
            let options = php_array!["mapped" => false, "data" => format!("Dear {name}")];
            call(
                &form,
                "add",
                &["card".into(), TEXT_TYPE.into(), options.into()],
            )?;
        }
        Ok(Value::Null)
    });
    let steps: [(&str, Vec<Value>); 8] = [
        (
            "add",
            vec!["amount".into(), "AmountType".into(), label.into()],
        ),
        ("add", vec!["note".into(), TEXT_TYPE.into(), hint.into()]),
        ("add", vec!["old".into(), TEXT_TYPE.into()]),
        ("remove", vec!["old".into()]),
        ("setAttribute", vec!["kind".into(), "order".into()]),
        ("setDataMapper", vec![this.clone()]),
        ("addEventSubscriber", vec![EVENTS.value()]),
        (
            "addEventListener",
            vec!["form.pre_set_data".into(), add_card],
        ),
    ];
    let last = steps
        .iter()
        .try_fold(builder.clone(), |builder, (method, arguments)| {
            call(&builder, method, arguments)
        })?;
    let case = construct(
        "CallbackTransformer",
        &php_array![
            closure(|value| Ok(string(value).to_uppercase().into())),
            closure(|value| Ok(string(value).to_lowercase().into())),
        ],
    )?;
    call(
        &call(&last, "get", &["note".into()])?,
        "addViewTransformer",
        &[case],
    )
}

fn order_view(arguments: &[Value]) -> Given {
    set_var(&arguments[0], "currency", item(&arguments[2], "currency"));
    let config = call(&arguments[1], "getConfig", &[])?;
    let kind = call(&config, "getAttribute", &["kind".into()])?;
    set_var(&arguments[0], "kind", kind);
    Ok(Value::Null)
}

/// The keys and the values of `foreach ($iterable as $key => $value)`.
fn entries(iterable: &Value) -> Vec<(Value, Value)> {
    iterable.as_object().unwrap().traverse().unwrap().unwrap()
}

/// `iterator_to_array($forms)`.
fn forms_of(forms: &Value) -> PhpArray {
    entries(forms)
        .into_iter()
        .filter_map(|(key, value)| Some((Key::from_value(&key)?, value)))
        .collect()
}

fn map_data_to_forms(arguments: &[Value]) -> Given {
    let forms = forms_of(&arguments[1]);
    let names: Vec<String> = forms.keys().map(|key| string(&key.to_value())).collect();
    let forms = forms.into();
    call(
        &item(&forms, "amount"),
        "setData",
        &[item(&arguments[0], "amount")],
    )?;
    let note = format!("note:{}", names.join(","));
    call(&item(&forms, "note"), "setData", &[note.into()])
}

fn map_forms_to_data(arguments: &[Value]) -> Given {
    let forms = forms_of(&arguments[0]).into();
    ["amount", "note"]
        .iter()
        .try_fold(arguments[1].clone(), |data, name| {
            Ok(set(&data, name, call(&item(&forms, name), "getData", &[])?))
        })
}

fn hint_extension(_: &Value, name: &str, arguments: &[Value]) -> Option<Given> {
    Some(match name {
        "getExtendedTypes" => Ok(php_array![FORM_TYPE].into()),
        "configureOptions" => {
            call(&arguments[0], "setDefault", &["hint".into(), Value::Null]).unwrap();
            let types = php_array!["null", "string"].into();
            call(&arguments[0], "setAllowedTypes", &["hint".into(), types])
        }
        "buildView" => {
            set_var(&arguments[0], "hint", item(&arguments[2], "hint"));
            Ok(Value::Null)
        }
        _ => return None,
    })
}

#[fixture]
fn factory() -> Value {
    let mut builder = forms::create_form_factory_builder();
    for own in [&ORDER, &AMOUNT] {
        let own = own.value();
        builder.add_type(Arc::new(OwnFormType::of(own.as_object().unwrap()).unwrap()));
    }
    let hint = HINT.value();
    let hint: FormTypeExtensionRef =
        Arc::new(OwnTypeExtension::of(hint.as_object().unwrap()).unwrap());
    builder.add_type_extension(&hint);
    let factory: FormFactoryRef = builder.get_form_factory();
    factory_value(&factory)
}

/// What `json_encode()` writes for `value`.
fn to_json(value: &Value) -> Json {
    match value {
        Value::Null => Json::Null,
        Value::Bool(value) => json!(value),
        Value::Int(value) => json!(value),
        Value::Float(value) => json!(value),
        Value::Array(array) if array.is_list() => array.values().map(to_json).collect(),
        Value::Array(array) => {
            let entry = |(key, value): (&Key, &Value)| (string(&key.to_value()), to_json(value));
            Json::Object(array.iter().map(entry).collect::<Map<_, _>>())
        }
        _ => json!(string(value)),
    }
}

fn attempt(given: Result<Json, Thrown>) -> Json {
    match given {
        Ok(value) => json!({ "gives": value }),
        Err(error) => json!({
            "class": error.class,
            "message": error.message.to_string_lossy(),
            "code": error.code,
        }),
    }
}

fn recorded(part: &str, case: &str) -> Json {
    let data: Json = serde_json::from_str(include_str!("../data/objects.json")).unwrap();
    data[part][case].clone()
}

/// The recorder's `state()`.
fn state(form: &Value) -> Result<Json, Thrown> {
    let view = call(form, "createView", &[])?;
    let fields = call(form, "all", &[])?;
    let fields = fields.as_array().unwrap();
    let each = |method: &str| -> Json {
        let value = |form: &Value| to_json(&call(form, method, &[]).unwrap());
        let entry = |(name, form): (&Key, &Value)| (string(&name.to_value()), value(form));
        Json::Object(fields.iter().map(entry).collect::<Map<_, _>>())
    };
    let names = PhpArray::list(fields.keys().map(Key::to_value));
    let errors = call(form, "getErrors", &[true.into()])?;
    let errors = entries(&errors).into_iter();
    let errors: Json = errors
        .map(|(_, error)| to_json(&call(&error, "getMessage", &[]).unwrap()))
        .collect();
    let vars = property(&view, "vars");
    let children = property(&view, "children");
    let amount = property(&item(&children, "amount"), "vars");
    let note = property(&item(&children, "note"), "vars");
    Ok(json!({
        "data": to_json(&call(form, "getData", &[])?),
        "fields": to_json(&names.into()),
        "view_data": each("getViewData"),
        "synchronized": each("isSynchronized"),
        "errors": errors,
        "block_prefixes": to_json(&item(&vars, "block_prefixes")),
        "kind": to_json(&item(&vars, "kind")),
        "currency": to_json(&item(&vars, "currency")),
        "hint": to_json(&item(&note, "hint")),
        "label": to_json(&item(&amount, "label")),
        "attr": to_json(&item(&amount, "attr")),
        "amount_prefixes": to_json(&item(&amount, "block_prefixes")),
    }))
}

#[rstest]
#[case::defaults("defaults", Value::Null, php_array![], None)]
#[case::currency("currency", php_array!["amount" => 5].into(), php_array!["currency" => "JPY"], None)]
#[case::gift("gift", php_array!["amount" => 5, "gift" => true].into(), php_array![], None)]
#[case::locked_gift("locked_gift", php_array!["gift" => true].into(), php_array!["locked" => true], None)]
#[case::submitted("submitted", php_array!["amount" => 5].into(), php_array![], Some(("7 cents", " HELLO ")))]
#[case::bad_note("bad_note", php_array![].into(), php_array![], Some(("7", "BAD")))]
#[case::not_a_price("not_a_price", php_array![].into(), php_array![], Some(("free", "x")))]
#[case::own_exception("own_exception", php_array![].into(), php_array![], Some(("broken", "x")))]
#[case::wrong_option("wrong_option", php_array![].into(), php_array!["currency" => 7], None)]
#[case::unknown_option("unknown_option", php_array![].into(), php_array!["color" => 7], None)]
fn an_own_form_type_works_as_in_php(
    factory: Value,
    #[case] name: &str,
    #[case] data: Value,
    #[case] options: PhpArray,
    #[case] submitted: Option<(&str, &str)>,
) {
    let arguments = ["order".into(), "OrderType".into(), data, options.into()];
    let given = call(&factory, "createNamed", &arguments).and_then(|form| {
        if let Some((amount, note)) = submitted {
            let data = php_array!["amount" => amount, "note" => note];
            call(&form, "submit", &[data.into()])?;
        }
        state(&form)
    });
    assert_eq!(attempt(given), recorded("forms", name));
}

fn callback() -> Value {
    let arguments = php_array![
        closure(|value| Ok((ops::to_int(value) * 2).into())),
        closure(|_| Err(Thrown::new(FAILED, "No way back.", 0))),
    ];
    construct("CallbackTransformer", &arguments).unwrap()
}

/// `ReversedTransformer`, the core transformers and the mapper.
const CORE: &str = "Extension\\Core\\DataTransformer";

#[rstest]
#[case::callback("callback", Ok(callback()), "transform", 4)]
#[case::callback_fails("callback_fails", Ok(callback()), "reverseTransform", 4)]
#[case::reversed("reversed", construct("ReversedTransformer", &php_array![CENTS.value()]), "reverseTransform", "9")]
#[case::money(
    "money",
    construct(&format!("{CORE}\\MoneyToLocalizedStringTransformer"), &php_array![2, false, 6, 100]),
    "transform",
    12345
)]
#[case::money_back(
    "money_back",
    construct(
        &format!("{CORE}\\MoneyToLocalizedStringTransformer"),
        &php_array![2, false, 6, 100, Value::Null, "integer"],
    ),
    "reverseTransform",
    "12.34"
)]
#[case::percent(
    "percent",
    construct(&format!("{CORE}\\PercentToLocalizedStringTransformer"), &php_array![1]),
    "transform",
    0.125
)]
#[case::not_a_callable(
    "not_a_callable",
    construct("CallbackTransformer", &php_array!["no_such_function_", "strtolower"]),
    "transform",
    0
)]
#[case::not_a_transformer(
    "not_a_transformer",
    construct("ReversedTransformer", &php_array![data_mapper()]),
    "transform",
    0
)]
fn a_transformer_made_by_name_works_as_in_php(
    #[case] name: &str,
    #[case] transformer: Given,
    #[case] method: &str,
    #[case] value: impl Into<Value>,
) {
    let given = transformer.and_then(|object| call(&object, method, &[value.into()]));
    assert_eq!(
        attempt(given.map(|value| to_json(&value))),
        recorded("helpers", name)
    );
}

fn data_mapper() -> Value {
    construct("Extension\\Core\\DataMapper\\DataMapper", &PhpArray::new()).unwrap()
}

#[rstest]
#[case::listener("listener", "addEventListener", vec!["form.submit".into(), 5.into()])]
#[case::subscriber("subscriber", "addEventSubscriber", vec![data_mapper()])]
#[case::transformer("transformer", "addModelTransformer", vec![data_mapper()])]
#[case::mapper("mapper", "setDataMapper", vec![CENTS.value()])]
#[case::child("child", "get", vec!["missing".into()])]
fn a_wrong_argument_of_the_builder_throws_as_in_php(
    factory: Value,
    #[case] name: &str,
    #[case] method: &str,
    #[case] arguments: Vec<Value>,
) {
    let plain = ["plain".into(), FORM_TYPE.into()];
    let builder = call(&factory, "createNamedBuilder", &plain).unwrap();
    let given = call(&builder, method, &arguments);
    assert_eq!(
        attempt(given.map(|value| to_json(&value))),
        recorded("errors", name)
    );
}

/// The classes and interfaces that the recorder asks a form for.
const CLASSES: [&str; 10] = [
    "ArrayAccess",
    "Countable",
    "IteratorAggregate",
    "Symfony\\Component\\Form\\Button",
    "Symfony\\Component\\Form\\ClearableErrorsInterface",
    "Symfony\\Component\\Form\\ClickableInterface",
    "Symfony\\Component\\Form\\Form",
    "Symfony\\Component\\Form\\FormInterface",
    "Symfony\\Component\\Form\\SubmitButton",
    "Traversable",
];

#[rstest]
#[case::form("form", "FormType")]
#[case::button("button", "ButtonType")]
#[case::submit("submit", "SubmitType")]
fn a_form_is_an_instance_of_what_it_is_in_php(
    factory: Value,
    #[case] name: &str,
    #[case] r#type: &str,
) {
    let r#type = format!("Symfony\\Component\\Form\\Extension\\Core\\Type\\{type}");
    let form = call(&factory, "createNamed", &["root".into()]).unwrap();
    call(&form, "add", &["child".into(), r#type.as_str().into()]).unwrap();
    let child = call(&form, "get", &["child".into()]).unwrap();
    let child = child.as_object().unwrap();

    let classes = CLASSES.into_iter().filter(|class| child.instance_of(class));

    assert_eq!(recorded("classes", name), classes.collect::<Json>());
}
