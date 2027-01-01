//! An email, its headers and an address called with PHP values, checked
//! against `tests/data/objects_by_name.json`, recorded by
//! `oracle/recorders/objects_by_name.php` (`scripts/record.sh
//! objects-by-name`). Each case here makes the same calls as the recorder's
//! case of the same name.
//!
//! Upstream: none

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::date::object::DateTime;
use php2rs_compatibility_tools::value::vectors::{Outcome, outcome};
use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value, php_array};
use php2rs_rustfony_mime::objects::{AddressObject, EmailObject};
use rstest::rstest;

type PhpResult = Result<Value, Thrown>;

fn recorded(name: &str) -> Outcome {
    let cases: serde_json::Value =
        serde_json::from_str(include_str!("data/objects_by_name.json")).unwrap();
    let mut cases = cases.as_array().unwrap().iter();
    let case = cases.find(|case| case["name"] == name).unwrap();
    outcome(&case["outcome"]).unwrap()
}

/// The result of a call, as the recorder writes it.
fn told(result: PhpResult) -> Outcome {
    match result {
        Ok(value) => Outcome::Value(value),
        Err(thrown) => Outcome::Throws {
            class: thrown.class,
            message: thrown.message.to_string(),
        },
    }
}

/// `$object->$method(...$arguments)`.
fn call(object: &Value, method: &str, arguments: &[Value]) -> PhpResult {
    let answer = object.as_object().unwrap().call_method(method, arguments);
    answer.unwrap_or_else(|| panic!("no method {method}()"))
}

/// The calls one after the other, each on the answer of the last one.
fn chain(object: Value, calls: &[(&str, &[Value])]) -> PhpResult {
    let mut calls = calls.iter();
    calls.try_fold(object, |object, (method, arguments)| {
        call(&object, method, arguments)
    })
}

/// The text of each address in a list.
fn texts(addresses: PhpResult) -> PhpResult {
    let addresses = addresses?;
    let addresses = addresses.as_array().unwrap().values();
    let texts = addresses.map(|address| call(address, "toString", &[]));
    Ok(Value::Array(PhpArray::list(
        texts.collect::<Result<Vec<_>, _>>()?,
    )))
}

fn address(address: &str, name: &str) -> Value {
    AddressObject::construct(&[address.into(), name.into()]).unwrap()
}

/// `$order()` of the recorder.
fn order() -> Value {
    let calls: [(&str, &[Value]); 3] = [
        ("from", &[address("shop@example.com", "The Shop")]),
        ("to", &["ada@example.com".into()]),
        ("subject", &["Order é 12".into()]),
    ];
    chain(EmailObject::construct(), &calls).unwrap()
}

/// `same_text()` of the recorder: the message with the same date, boundary
/// and ids at each run.
fn same_text(message: PhpResult) -> PhpResult {
    let message = message?.to_php_string().unwrap().to_string();
    let line = |line: &str| match line.split_once(": ") {
        Some((name @ ("Date" | "Message-ID"), _)) => format!("{name}: x"),
        _ => line.to_owned(),
    };
    let mut text = message
        .split("\r\n")
        .map(line)
        .collect::<Vec<_>>()
        .join("\r\n");
    for (before, end) in [("boundary=", "\r\n"), ("Content-ID: <", ">")] {
        let found: Vec<String> = text
            .split(before)
            .skip(1)
            .filter_map(|rest| Some(rest.split_once(end)?.0.to_owned()))
            .collect();
        for (i, random) in found.iter().enumerate() {
            text = text.replace(random, &format!("random{i}"));
        }
    }
    Ok(text.into())
}

#[rstest]
#[case::name("address_name", &["ada@example.com", "Ada"], "getName")]
#[case::without_a_name("address_without_a_name", &[" ada@example.com "], "toString")]
#[case::with_an_encoded_name(
    "address_with_an_encoded_name",
    &["ada@exämple.com", "Ada, É"],
    "toString"
)]
#[case::wrong("address_that_is_wrong", &["ada"], "toString")]
fn an_address_is_made_as_in_php(
    #[case] name: &str,
    #[case] arguments: &[&str],
    #[case] method: &str,
) {
    let arguments: Vec<Value> = arguments.iter().copied().map(Value::from).collect();

    let address = AddressObject::construct(&arguments);

    let answer = address.and_then(|address| call(&address, method, &[]));
    assert_eq!(told(answer), recorded(name));
}

#[rstest]
fn an_address_is_made_from_a_text() {
    let address = AddressObject::create(&["Ada L <ada@example.com>".into()]).unwrap();

    let name = call(&address, "getName", &[]);

    assert_eq!(told(name), recorded("address_from_a_text"));
}

#[rstest]
#[case::subject("subject", order(), &[("getSubject", &[] as &[Value])])]
#[case::no_subject("no_subject", EmailObject::construct(), &[("getSubject", &[] as &[Value])])]
#[case::from_nobody("from_nobody", EmailObject::construct(), &[("from", &[] as &[Value])])]
#[case::sender(
    "sender",
    order(),
    &[("sender", &["Shop <s@example.com>".into()] as &[Value]), ("getSender", &[]), ("getName", &[])]
)]
#[case::no_sender("no_sender", order(), &[("getSender", &[] as &[Value])])]
#[case::priority(
    "priority",
    order(),
    &[("priority", &[Value::Int(2)] as &[Value]), ("getPriority", &[])]
)]
#[case::wrong_recipient("wrong_recipient", order(), &[("addTo", &["nobody".into()] as &[Value])])]
#[case::without_a_body("without_a_body", order(), &[("toString", &[] as &[Value])])]
#[case::header_names("header_names", order(), &[("getHeaders", &[] as &[Value]), ("getNames", &[])])]
fn an_email_answers_as_in_php(
    #[case] name: &str,
    #[case] email: Value,
    #[case] calls: &[(&str, &[Value])],
) {
    assert_eq!(told(chain(email, calls)), recorded(name));
}

#[rstest]
#[case::from("from", &[("getFrom", &[] as &[Value])])]
#[case::more(
    "recipients",
    &[
        ("addTo", &["bob@example.com".into(), address("eve@example.com", "Eve")] as &[Value]),
        ("getTo", &[]),
    ]
)]
#[case::replaced(
    "replaced_recipients",
    &[("to", &["bob@example.com".into()] as &[Value]), ("getTo", &[])]
)]
#[case::copies(
    "copies",
    &[
        ("addCc", &["bob@example.com".into()] as &[Value]),
        ("addCc", &["eve@example.com".into()]),
        ("getCc", &[]),
    ]
)]
#[case::hidden_copies(
    "hidden_copies",
    &[
        ("bcc", &["bob@example.com".into()] as &[Value]),
        ("addBcc", &["eve@example.com".into()]),
        ("getBcc", &[]),
    ]
)]
#[case::reply_to(
    "reply_to",
    &[("replyTo", &["help@example.com".into()] as &[Value]), ("getReplyTo", &[])]
)]
fn an_email_has_the_addresses_of_php(#[case] name: &str, #[case] calls: &[(&str, &[Value])]) {
    assert_eq!(told(texts(chain(order(), calls))), recorded(name));
}

#[rstest]
#[case::html("message", &[("html", &["<p>é</p>".into()] as &[Value])])]
#[case::with_files(
    "message_with_files",
    &[
        ("text", &["Hello".into()] as &[Value]),
        ("html", &["<p>Hello <img src=\"cid:logo\"></p>".into()]),
        ("attach", &["a,b".into(), "list.csv".into(), "text/csv".into()]),
        ("embed", &["GIF".into(), "logo".into(), "image/gif".into()]),
    ]
)]
#[case::with_a_missing_file(
    "attached_path",
    &[
        ("text", &["Hello".into()] as &[Value]),
        ("attachFromPath", &["/demo/no-file.txt".into()]),
    ]
)]
fn a_message_is_written_as_in_php(#[case] name: &str, #[case] calls: &[(&str, &[Value])]) {
    let email = chain(order(), calls);

    let message = email.and_then(|email| call(&email, "toString", &[]));

    assert_eq!(told(same_text(message)), recorded(name));
}

#[rstest]
fn a_header_is_added_to_the_email() {
    let email = chain(order(), &[("text", &["Hello".into()])]).unwrap();
    let calls: [(&str, &[Value]); 3] = [
        ("getHeaders", &[]),
        ("addTextHeader", &["X-Shop".into(), "one".into()]),
        ("addTextHeader", &["X-Order".into(), "12".into()]),
    ];
    chain(email.clone(), &calls).unwrap();

    let message = call(&email, "toString", &[]);

    assert_eq!(told(same_text(message)), recorded("own_header"));
}

#[rstest]
fn a_header_is_removed_from_the_email() {
    let email = order();
    let headers = call(&email, "getHeaders", &[]).unwrap();
    call(&headers, "remove", &["Subject".into()]).unwrap();

    let left = php_array![
        call(&headers, "has", &["Subject".into()]).unwrap(),
        call(&headers, "has", &["From".into()]).unwrap(),
        call(&email, "getSubject", &[]).unwrap(),
    ];

    assert_eq!(told(Ok(left.into())), recorded("removed_header"));
}

#[rstest]
#[case::given(
    "bodies",
    &[
        ("html", &["<p>é</p>".into()] as &[Value]),
        ("text", &["e".into(), "iso-8859-1".into()]),
    ],
    &["getHtmlBody", "getHtmlCharset", "getTextBody", "getTextCharset"]
)]
#[case::none("no_body", &[], &["getHtmlBody", "getHtmlCharset"])]
fn an_email_has_the_bodies_of_php(
    #[case] name: &str,
    #[case] calls: &[(&str, &[Value])],
    #[case] getters: &[&str],
) {
    let email = chain(order(), calls).unwrap();

    let bodies = getters.iter().map(|getter| call(&email, getter, &[]));

    let bodies = bodies.collect::<Result<Vec<_>, _>>();
    let bodies = bodies.map(|bodies| Value::Array(PhpArray::list(bodies)));
    assert_eq!(told(bodies), recorded(name));
}

#[rstest]
fn an_email_keeps_its_date() {
    let date = DateTimeImmutable::new("2024-02-29 12:00:00 UTC", None).unwrap();
    let calls: [(&str, &[Value]); 3] = [
        ("date", &[DateTime::object(date)]),
        ("getDate", &[]),
        ("format", &["c".into()]),
    ];

    assert_eq!(told(chain(order(), &calls)), recorded("date"));
}

#[rstest]
fn an_email_has_the_types_of_php() {
    let email = EmailObject::construct();
    let object = email.as_object().unwrap();
    let is = |name: &str| object.instance_of(&format!("Symfony\\Component\\Mime\\{name}"));

    let types = php_array![
        is("RawMessage"),
        is("Message"),
        is("Address"),
        object.class()
    ];

    assert_eq!(told(Ok(types.into())), recorded("types"));
}
