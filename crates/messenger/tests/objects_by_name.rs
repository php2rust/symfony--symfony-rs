//! A message bus and its envelopes, called by name on PHP values, checked
//! against `tests/data/objects_by_name.json`, recorded by
//! `oracle/recorders/objects_by_name.php` (`scripts/record.sh
//! objects-by-name`). Each case here makes the same calls as the recorder's
//! case of the same name.
//!
//! Upstream: none

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::object::{GenericObject, StdClass};
use php2rs_compatibility_tools::value::vectors::{Outcome, outcome};
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value, php_array};
use php2rs_rustfony_messenger::dependency_injection::services::{
    MessageBusObject, MiddlewareObject, register_classes,
};
use php2rs_rustfony_messenger::exception::HandlerFailedException;
use php2rs_rustfony_messenger::handler::{HandlerDescriptor, HandlersLocator};
use php2rs_rustfony_messenger::middleware::HandleMessageMiddleware;
use php2rs_rustfony_messenger::stamp::{BusNameStamp, DelayStamp, HandledStamp, STAMP_INTERFACE};
use php2rs_rustfony_messenger::{Envelope, MessageBus};
use rstest::rstest;
use symfony_dependency_injection::class_metadata::ClassRegistry;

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
    let bus = MessageBus::new(vec![Arc::new(handle_message())]);
    MessageBusObject::value("Symfony\\Component\\Messenger\\MessageBus", Arc::new(bus))
}

fn handle_message() -> HandleMessageMiddleware {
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
    HandleMessageMiddleware::new(Arc::new(handlers), false, None)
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

/// `OwnMiddleware` of the recorder, which does what its mode says.
#[derive(Debug)]
struct OwnMiddleware {
    mode: &'static str,
    log: Arc<Mutex<Vec<Value>>>,
}

impl OwnMiddleware {
    fn handle(&self, envelope: &Value, stack: &Value) -> Case {
        let text = text_of(&call(envelope, "getMessage", &[])?);
        let entry = list([Ok(self.mode.into()), Ok(text), count(envelope, None)])?;
        self.log.lock().unwrap().push(entry);
        match self.mode {
            "stop" => return Ok(envelope.clone()),
            "twice" => {
                call(stack, "next", &[])?;
            }
            "fail" => return Err(Thrown::new("DomainException", "Not this one.", 3)),
            _ => {}
        }
        let envelope = call(envelope, "with", &[bus_name(self.mode)])?;
        let next = call(stack, "next", &[])?;
        let envelope = call(&next, "handle", &[envelope, stack.clone()]).map_err(|thrown| {
            let is_unpacked =
                self.mode == "unpack" && thrown.class == HandlerFailedException::CLASS;
            match thrown.previous {
                Some(cause) if is_unpacked => *cause,
                _ => thrown,
            }
        })?;
        let entry = list([Ok(self.mode.into()), Ok("end".into()), result_of(&envelope)])?;
        self.log.lock().unwrap().push(entry);
        Ok(envelope)
    }
}

impl PhpObject for OwnMiddleware {
    fn class(&self) -> &'static str {
        "OwnMiddleware"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Case> {
        (name == "handle").then(|| self.handle(&arguments[0], &arguments[1]))
    }
}

/// `$envelope->last(HandledStamp::class)?->getResult()`.
fn result_of(envelope: &Value) -> Case {
    let stamp = last(envelope, HandledStamp::CLASS)?;
    if stamp.is_null() {
        return Ok(stamp);
    }
    call(&stamp, "getResult", &[])
}

/// The bus service of a container with own middleware, which has the handler
/// of [`bus`] at its end.
fn own<const N: usize>(text: &str, modes: [&'static str; N]) -> Case {
    let log = Arc::default();
    let middleware = modes.map(|mode| {
        Value::new_object(OwnMiddleware {
            mode,
            log: Arc::clone(&log),
        })
    });
    let handle = MiddlewareObject::value(
        "Symfony\\Component\\Messenger\\Middleware\\HandleMessageMiddleware",
        Arc::new(handle_message()),
    );
    let mut all = PhpArray::list(middleware);
    all.push(handle).unwrap();
    let mut registry = ClassRegistry::default();
    register_classes(&mut registry);
    let class = registry.class("Symfony\\Component\\Messenger\\MessageBus");
    let constructor = class.unwrap().constructor.clone().unwrap();
    let bus = constructor.call(&PhpArray::list([all.into()])).unwrap();
    let end = match call(&bus, "dispatch", &[message(text)]) {
        Ok(envelope) => list([
            count(&envelope, Some(BusNameStamp::CLASS)),
            result_of(&envelope),
        ]),
        Err(thrown) => list([
            Ok(thrown.class.as_str().into()),
            Ok(thrown.message.clone().into()),
            Ok(thrown.code.into()),
            Ok(thrown
                .previous
                .map_or(Value::Null, |previous| previous.class.into())),
        ]),
    };
    let entries = log.lock().unwrap().clone();
    list([Ok(PhpArray::list(entries).into()), end])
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
#[case::own_middleware("own_middleware", own("ship", ["first", "second"]))]
#[case::own_middleware_that_stops("own_middleware_that_stops", own("ship", ["first", "stop"]))]
#[case::own_middleware_that_skips_the_next(
    "own_middleware_that_skips_the_next",
    own("ship", ["twice", "second"])
)]
#[case::own_middleware_that_throws("own_middleware_that_throws", own("ship", ["first", "fail"]))]
#[case::own_middleware_lets_an_exception_through(
    "own_middleware_lets_an_exception_through",
    own("fail", ["first"])
)]
#[case::own_middleware_throws_the_cause(
    "own_middleware_throws_the_cause",
    own("fail", ["unpack", "second"])
)]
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
