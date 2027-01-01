//! A message bus and its envelopes, called by name on PHP values, checked
//! against `tests/data/objects_by_name.json`, recorded by
//! `oracle/recorders/objects_by_name.php` (`scripts/record.sh
//! objects-by-name`). Each case here makes the same calls as the recorder's
//! case of the same name.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::object::{GenericObject, StdClass};
use php2rs_compatibility_tools::value::vectors::{Outcome, outcome};
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value, php_array};
use php2rs_rustfony_messenger::dependency_injection::services::MessageBusObject;
use php2rs_rustfony_messenger::handler::{HandlerDescriptor, HandlersLocator};
use php2rs_rustfony_messenger::middleware::HandleMessageMiddleware;
use php2rs_rustfony_messenger::stamp::{BusNameStamp, DelayStamp, HandledStamp, STAMP_INTERFACE};
use php2rs_rustfony_messenger::{Envelope, MessageBus};
use rstest::rstest;

type Case = Result<Value, Thrown>;

fn message(text: &str) -> Value {
    Value::new_object(GenericObject::new("Message", php_array!["text" => text]))
}

fn text_of(message: &Value) -> Value {
    let properties = message.as_object().unwrap().properties();
    properties.get(&"text".into()).cloned().unwrap()
}

/// The bus of the recorder: one handler, in capitals or with an exception.
fn bus() -> Value {
    let handler = HandlerDescriptor::closure(
        |arguments| {
            let text = text_of(&arguments[0]).to_php_string().unwrap();
            if text == "fail" {
                let refused = Thrown::new("DomainException", "The message is refused.", 7);
                return Err(Arc::new(refused));
            }
            Ok(text.to_string_lossy().to_uppercase().into())
        },
        PhpArray::new(),
    );
    let handlers = HandlersLocator::new(vec![("Message".to_owned(), vec![handler])]);
    let middleware = HandleMessageMiddleware::new(Arc::new(handlers), false, None);
    let bus = MessageBus::new(vec![Arc::new(middleware)]);
    MessageBusObject::value("Symfony\\Component\\Messenger\\MessageBus", Arc::new(bus))
}

/// `OwnStamp` of the recorder.
#[derive(Debug)]
struct OwnStamp;

impl PhpObject for OwnStamp {
    fn class(&self) -> &'static str {
        "OwnStamp"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class == "OwnStamp" || class == STAMP_INTERFACE
    }

    fn call_method(&self, name: &str, _: &[Value]) -> Option<Case> {
        (name == "getNote").then(|| Ok("own".into()))
    }
}

fn call(object: &Value, method: &str, arguments: &[Value]) -> Case {
    let object = object.as_object().unwrap();
    object.call_method(method, arguments).unwrap()
}

fn delay(delay: i64) -> Value {
    Value::new_object(DelayStamp::new(delay))
}

fn bus_name(name: &str) -> Value {
    Value::new_object(BusNameStamp::new(name))
}

fn dispatch<const N: usize>(message: Value, stamps: [Value; N]) -> Case {
    call(
        &bus(),
        "dispatch",
        &[message, PhpArray::list(stamps).into()],
    )
}

/// `count($envelope->all($class))`.
fn count(envelope: &Value, class: Option<&str>) -> Case {
    let class: Vec<Value> = class.map(Value::from).into_iter().collect();
    let all = call(envelope, "all", &class)?;
    Ok(i64::try_from(all.as_array().unwrap().len()).unwrap().into())
}

fn last(envelope: &Value, class: &str) -> Case {
    call(envelope, "last", &[class.into()])
}

fn list<const N: usize>(values: [Case; N]) -> Case {
    let values: Result<Vec<Value>, Thrown> = values.into_iter().collect();
    Ok(PhpArray::list(values?).into())
}

fn the_result_of_a_handler() -> Case {
    let message = message("ship");
    let envelope = call(&bus(), "dispatch", std::slice::from_ref(&message))?;
    list([
        Ok(envelope.as_object().unwrap().class().into()),
        call(&last(&envelope, HandledStamp::CLASS)?, "getResult", &[]),
        count(&envelope, Some(HandledStamp::CLASS)),
        Ok(call(&envelope, "getMessage", &[])?
            .identical(&message)
            .into()),
    ])
}

fn stamps_of_a_message() -> Case {
    let envelope = dispatch(message("ship"), [delay(5), bus_name("shop"), delay(7)])?;
    let all = call(&envelope, "all", &[])?;
    let classes = all
        .as_array()
        .unwrap()
        .iter()
        .map(|(class, _)| class.to_value());
    let delays = call(&envelope, "all", &[DelayStamp::CLASS.into()])?;
    let delays: Result<Vec<Value>, Thrown> = delays
        .as_array()
        .unwrap()
        .values()
        .map(|stamp| call(stamp, "getDelay", &[]))
        .collect();
    list([
        Ok(PhpArray::list(classes).into()),
        call(&last(&envelope, DelayStamp::CLASS)?, "getDelay", &[]),
        Ok(PhpArray::list(delays?).into()),
        call(&last(&envelope, BusNameStamp::CLASS)?, "getBusName", &[]),
        last(&envelope, "None"),
        call(&envelope, "all", &["None".into()]),
    ])
}

fn envelope() -> Value {
    let message = message("ship").as_object().cloned().unwrap();
    Value::new_object(Envelope::new(
        message,
        vec![Arc::new(DelayStamp::new(1)) as _],
    ))
}

fn an_envelope_as_message() -> Case {
    let envelope = dispatch(envelope(), [delay(2)])?;
    list([
        Ok(text_of(&call(&envelope, "getMessage", &[])?)),
        count(&envelope, Some(DelayStamp::CLASS)),
    ])
}

fn an_own_stamp() -> Case {
    let stamp = Value::new_object(OwnStamp);
    let envelope = dispatch(message("ship"), [stamp.clone()])?;
    let last = last(&envelope, "OwnStamp")?;
    list([
        Ok(last.identical(&stamp).into()),
        call(&last, "getNote", &[]),
    ])
}

fn an_envelope_does_not_change() -> Case {
    let envelope = envelope();
    let changed =
        |method: &str, arguments: &[Value]| count(&call(&envelope, method, arguments)?, None);
    list([
        changed("with", &[delay(2), bus_name("a")]),
        changed("withoutAll", &[DelayStamp::CLASS.into()]),
        changed("withoutStampsOfType", &[STAMP_INTERFACE.into()]),
        count(&envelope, None),
    ])
}

fn the_cause_of_a_failure() -> Case {
    let cause = dispatch(message("fail"), []).unwrap_err().previous.unwrap();
    list([
        Ok(cause.class.as_str().into()),
        Ok(cause.message.clone().into()),
        Ok(cause.code.into()),
    ])
}

fn recorded(name: &str) -> Outcome {
    let cases: serde_json::Value =
        serde_json::from_str(include_str!("data/objects_by_name.json")).unwrap();
    let mut cases = cases.as_array().unwrap().iter();
    let case = cases.find(|case| case["name"] == name).unwrap();
    match outcome(&case["outcome"]).unwrap() {
        // where PHP called the method from
        Outcome::Throws { class, message } => Outcome::Throws {
            class,
            message: message.split(", called in").next().unwrap().to_owned(),
        },
        value @ Outcome::Value(_) => value,
    }
}

#[rstest]
#[case::the_result_of_a_handler("the_result_of_a_handler", the_result_of_a_handler())]
#[case::stamps_of_a_message("stamps_of_a_message", stamps_of_a_message())]
#[case::an_envelope_as_message("an_envelope_as_message", an_envelope_as_message())]
#[case::an_own_stamp("an_own_stamp", an_own_stamp())]
#[case::an_envelope_does_not_change("an_envelope_does_not_change", an_envelope_does_not_change())]
#[case::a_handler_that_throws("a_handler_that_throws", dispatch(message("fail"), []))]
#[case::the_cause_of_a_failure("the_cause_of_a_failure", the_cause_of_a_failure())]
#[case::no_handler("no_handler", dispatch(StdClass::object(PhpArray::new()), []))]
#[case::a_message_that_is_no_object("a_message_that_is_no_object", dispatch("text".into(), []))]
#[case::a_stamp_that_is_no_stamp(
    "a_stamp_that_is_no_stamp",
    dispatch(message("ship"), [StdClass::object(PhpArray::new())])
)]
fn the_bus_does_what_php_does(#[case] name: &str, #[case] actual: Case) {
    let actual = match actual {
        Ok(value) => Outcome::Value(value),
        Err(thrown) => Outcome::Throws {
            class: thrown.class,
            message: thrown.message.to_string(),
        },
    };
    assert_eq!(actual, recorded(name));
}
