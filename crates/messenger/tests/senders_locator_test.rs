//! Upstream: symfony/messenger Tests/Transport/Sender/SendersLocatorTest.php Tests/Fixtures/DummyMessageWithAttribute.php Tests/Fixtures/DummyMessageWithParentWithAttribute.php Tests/Fixtures/DummyMessageWithInterfaceWithAttribute.php Tests/Fixtures/DummyMessageInterfaceWithAttribute1.php Tests/Fixtures/DummyMessageInterfaceWithAttribute2.php

use std::sync::Arc;

use php2rs_rustfony_messenger::Envelope;
use php2rs_rustfony_messenger::container::ServiceMap;
use php2rs_rustfony_messenger::handler::MessageClass;
use php2rs_rustfony_messenger::stamp::{TransportNamesStamp, stamp};
use php2rs_rustfony_messenger::transport::sender::{
    AsMessage, AsMessageMap, Sender, SenderInterface, Senders, SendersLocator,
    SendersLocatorInterface,
};
use rstest::rstest;

use crate::support::{
    DUMMY_MESSAGE, DUMMY_MESSAGE_INTERFACE, MockSender, dummy_message, fixture_message,
    second_message,
};

const FIXTURES: &str = "Symfony\\Component\\Messenger\\Tests\\Fixtures\\";

fn fixture(name: &str) -> String {
    format!("{FIXTURES}{name}")
}

fn create_container(senders: &[(&str, &Sender)]) -> Arc<ServiceMap<dyn SenderInterface>> {
    let mut container = ServiceMap::default();
    for (id, sender) in senders {
        container.set(*id, Arc::clone(sender));
    }
    Arc::new(container)
}

fn sender() -> Sender {
    Arc::new(MockSender::default())
}

fn map(entries: &[(&str, &[&str])]) -> Vec<(String, Vec<String>)> {
    entries
        .iter()
        .map(|(class, aliases)| {
            (
                (*class).to_owned(),
                aliases.iter().map(|&a| a.to_owned()).collect(),
            )
        })
        .collect()
}

/// `assertSame([$alias => $sender, ...], iterator_to_array(...))`.
fn same_senders(expected: &[(&str, &Sender)], actual: &Senders) -> bool {
    expected.len() == actual.len()
        && expected
            .iter()
            .zip(actual)
            .all(|((ea, es), (aa, as_))| *ea == aa && Arc::ptr_eq(es, as_))
}

/// The `#[AsMessage]` attributes of the fixtures.
fn attributes() -> AsMessageMap {
    let transport = |names: &[&str]| AsMessage {
        transport: names.iter().map(|&n| n.to_owned()).collect(),
        ..AsMessage::default()
    };
    AsMessageMap(vec![
        (
            fixture("DummyMessageWithAttribute"),
            vec![transport(&["first_sender", "second_sender"])],
        ),
        (
            fixture("DummyMessageWithParentWithAttribute"),
            vec![transport(&["third_sender"])],
        ),
        (
            fixture("DummyMessageInterfaceWithAttribute1"),
            vec![transport(&["first_sender", "third_sender"])],
        ),
        (
            fixture("DummyMessageInterfaceWithAttribute2"),
            vec![transport(&["second_sender"])],
        ),
    ])
}

fn dummy_message_with_attribute(message: &str) -> php2rs_compatibility_tools::value::Object {
    fixture_message(
        &fixture("DummyMessageWithAttribute"),
        &[],
        &[DUMMY_MESSAGE_INTERFACE],
        message,
    )
}

/// A fixture class, as `class_parents()` and `class_implements()` tell.
fn message_class(name: &str) -> MessageClass {
    let (parents, interfaces): (&[&str], &[&str]) = match name {
        "ChildDummyMessage" => (&["DummyMessage"], &["DummyMessageInterface"]),
        "DummyMessage" | "DummyMessageWithAttribute" => (&[], &["DummyMessageInterface"]),
        "DummyMessageWithParentWithAttribute" => {
            (&["DummyMessageWithAttribute"], &["DummyMessageInterface"])
        }
        "DummyMessageWithInterfaceWithAttribute" => (
            &[],
            &[
                "DummyMessageInterfaceWithAttribute1",
                "DummyMessageInterfaceWithAttribute2",
            ],
        ),
        _ => (&[], &[]),
    };
    MessageClass {
        name: fixture(name),
        parents: parents.iter().map(|parent| fixture(parent)).collect(),
        interfaces: interfaces.iter().map(|name| fixture(name)).collect(),
    }
}

#[rstest]
#[case("DummyMessage", &[("DummyMessage", &["first"][..]), ("**", &["fallback"][..])], &["first"])]
#[case("DummyMessage", &[("DummyMessage", &["first", "second"][..])], &["first", "second"])]
#[case("ChildDummyMessage", &[("DummyMessage", &["parent"][..])], &["parent"])]
#[case("DummyMessage", &[("*", &["namespace"][..]), ("**", &["fallback"][..])], &["namespace"])]
#[case("SecondMessage", &[("DummyMessage", &["first"][..]), ("**", &["fallback"][..])], &["fallback"])]
#[case("DummyMessageWithAttribute", &[], &["first_sender", "second_sender"])]
#[case(
    "DummyMessageWithParentWithAttribute",
    &[],
    &["third_sender", "first_sender", "second_sender"]
)]
#[case(
    "DummyMessageWithInterfaceWithAttribute",
    &[],
    &["first_sender", "third_sender", "second_sender"]
)]
#[case(
    "DummyMessageWithAttribute",
    &[("DummyMessageInterface", &["configured"][..])],
    &["configured"]
)]
#[case("DummyMessageWithAttribute", &[("**", &["fallback"][..])], &["fallback"])]
fn testItGetsSenderAliasesForMessageClass(
    #[case] class: &str,
    #[case] senders_map: &[(&str, &[&str])],
    #[case] expected_aliases: &[&str],
) {
    // `**` is the fallback `*`, `*` the wildcard of the fixtures' namespace
    let senders_map: Vec<(String, Vec<String>)> = senders_map
        .iter()
        .map(|(name, aliases)| {
            let r#type = if *name == "**" {
                "*".to_owned()
            } else {
                fixture(name)
            };
            (r#type, aliases.iter().map(|&a| a.to_owned()).collect())
        })
        .collect();

    assert_eq!(
        expected_aliases,
        SendersLocator::get_sender_aliases(&message_class(class), &senders_map, &attributes())
    );
}

#[test]
fn testItReturnsTheSenderBasedOnTheMessageClass() {
    let sender = sender();
    let senders_locator = create_container(&[("my_sender", &sender)]);
    let locator = SendersLocator::new(map(&[(DUMMY_MESSAGE, &["my_sender"])]), senders_locator);
    assert!(same_senders(
        &[("my_sender", &sender)],
        &locator
            .get_senders(&Envelope::new(dummy_message("a"), vec![]))
            .unwrap()
    ));
    assert!(
        locator
            .get_senders(&Envelope::new(second_message(), vec![]))
            .unwrap()
            .is_empty()
    );
}

#[test]
fn testItReturnsTheSenderBasedOnTransportNamesStamp() {
    let (my_sender, other_sender) = (sender(), sender());
    let senders_locator =
        create_container(&[("my_sender", &my_sender), ("other_sender", &other_sender)]);
    let locator = SendersLocator::new(map(&[(DUMMY_MESSAGE, &["my_sender"])]), senders_locator);
    let envelope = Envelope::new(
        dummy_message("a"),
        vec![stamp(TransportNamesStamp::new(["other_sender"]))],
    );
    assert!(same_senders(
        &[("other_sender", &other_sender)],
        &locator.get_senders(&envelope).unwrap()
    ));
    assert!(
        locator
            .get_senders(&Envelope::new(second_message(), vec![]))
            .unwrap()
            .is_empty()
    );
}

#[test]
fn testItReturnsTheSenderBasedOnAsMessageAttribute() {
    let with_attribute = fixture("DummyMessageWithAttribute");
    let cases: [(php2rs_compatibility_tools::value::Object, &[&str]); 3] = [
        (
            dummy_message_with_attribute("a"),
            &["first_sender", "second_sender"],
        ),
        (
            fixture_message(
                &fixture("DummyMessageWithParentWithAttribute"),
                &[&with_attribute],
                &[DUMMY_MESSAGE_INTERFACE],
                "a",
            ),
            &["third_sender", "first_sender", "second_sender"],
        ),
        (
            fixture_message(
                &fixture("DummyMessageWithInterfaceWithAttribute"),
                &[],
                &[
                    &fixture("DummyMessageInterfaceWithAttribute1"),
                    &fixture("DummyMessageInterfaceWithAttribute2"),
                ],
                "a",
            ),
            &["first_sender", "third_sender", "second_sender"],
        ),
    ];
    for (message, expected_senders) in cases {
        let (first, second, third, other) = (sender(), sender(), sender(), sender());
        let senders_locator = create_container(&[
            ("first_sender", &first),
            ("second_sender", &second),
            ("third_sender", &third),
            ("other_sender", &other),
        ]);
        let locator = SendersLocator::new(vec![], senders_locator).with_attributes(attributes());
        let aliases: Vec<String> = locator
            .get_senders(&Envelope::new(message, vec![]))
            .unwrap()
            .into_iter()
            .map(|(alias, _)| alias)
            .collect();
        assert_eq!(expected_senders, aliases.as_slice());
        assert!(
            locator
                .get_senders(&Envelope::new(second_message(), vec![]))
                .unwrap()
                .is_empty()
        );
    }
}

#[test]
fn testAsMessageAttributeIsOverridenByTransportNamesStamp() {
    let (first, second, other) = (sender(), sender(), sender());
    let senders_locator = create_container(&[
        ("first_sender", &first),
        ("second_sender", &second),
        ("other_sender", &other),
    ]);
    let locator = SendersLocator::new(vec![], senders_locator).with_attributes(attributes());
    let envelope = Envelope::new(
        dummy_message_with_attribute("a"),
        vec![stamp(TransportNamesStamp::new(["other_sender"]))],
    );
    assert!(same_senders(
        &[("other_sender", &other)],
        &locator.get_senders(&envelope).unwrap()
    ));
    assert!(
        locator
            .get_senders(&Envelope::new(second_message(), vec![]))
            .unwrap()
            .is_empty()
    );
}

#[test]
fn testAsMessageAttributeIsOverridenByUserConfiguration() {
    let (first, second, other) = (sender(), sender(), sender());
    let senders_locator = create_container(&[
        ("first_sender", &first),
        ("second_sender", &second),
        ("other_sender", &other),
    ]);
    let locator = SendersLocator::new(
        map(&[(DUMMY_MESSAGE_INTERFACE, &["other_sender"])]),
        senders_locator,
    )
    .with_attributes(attributes());
    assert!(same_senders(
        &[("other_sender", &other)],
        &locator
            .get_senders(&Envelope::new(dummy_message_with_attribute("a"), vec![]))
            .unwrap()
    ));
    assert!(
        locator
            .get_senders(&Envelope::new(second_message(), vec![]))
            .unwrap()
            .is_empty()
    );
}

#[test]
fn testSendersMapWithFallback() {
    let (first, second, third) = (sender(), sender(), sender());
    let senders_locator =
        create_container(&[("first", &first), ("second", &second), ("third", &third)]);
    let locator = SendersLocator::new(
        map(&[(DUMMY_MESSAGE, &["first"]), ("*", &["second", "third"])]),
        senders_locator,
    );
    assert!(
        same_senders(
            &[("first", &first)],
            &locator
                .get_senders(&Envelope::new(dummy_message("a"), vec![]))
                .unwrap()
        ),
        "Unexpected senders for configured message"
    );
    assert!(
        same_senders(
            &[("second", &second), ("third", &third)],
            &locator
                .get_senders(&Envelope::new(second_message(), vec![]))
                .unwrap()
        ),
        "Unexpected senders for unconfigured message"
    );
}
