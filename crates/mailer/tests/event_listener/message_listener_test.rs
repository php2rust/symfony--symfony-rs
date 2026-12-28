//! Upstream: symfony/mailer Tests/EventListener/MessageListenerTest.php

use php2rs_rustfony_mailer::event::MessageEvent;
use php2rs_rustfony_mailer::event_listener::MessageListener;
use php2rs_rustfony_mailer::{EnvelopeRef, SharedMessage};
use rstest::rstest;
use symfony_mime::header::{Header, Headers, MailboxListHeader, UnstructuredHeader};
use symfony_mime::{AddressListEntry, Group, Message};

use crate::support::{address, envelope};

fn text(name: &str, value: &str) -> Header {
    Header::Unstructured(UnstructuredHeader::new(name, value).expect("header"))
}

fn mailboxes(name: &str, addresses: &[&str]) -> Header {
    Header::MailboxList(
        MailboxListHeader::new(name, addresses.iter().map(|a| address(a)).collect())
            .expect("header"),
    )
}

fn mailbox_list(name: &str, addresses: Vec<AddressListEntry>) -> Header {
    Header::MailboxList(MailboxListHeader::new(name, addresses).expect("header"))
}

/// `new Group('Watchers', [new Address('bcc-default@example.com')])`.
fn watchers() -> AddressListEntry {
    Group::new("Watchers", [address("bcc-default@example.com")])
        .expect("group")
        .into()
}

fn headers(list: Vec<Header>) -> Headers {
    let mut headers = Headers::default();
    for header in list {
        headers.add(header).expect("header");
    }
    headers
}

const DEFAULT_RULES: &[(&str, i64)] = &MessageListener::DEFAULT_RULES;

#[rstest]
#[case::no_defaults_all_headers_copied_over(
    headers(vec![]),
    headers(vec![mailboxes("from", &["from-default@example.com"])]),
    headers(vec![mailboxes("from", &["from-default@example.com"])]),
    DEFAULT_RULES
)]
#[case::no_defaults_default_is_to_set_if_empty(
    headers(vec![]),
    headers(vec![text("foo", "bar"), text("bar", "foo")]),
    headers(vec![text("foo", "bar"), text("bar", "foo")]),
    DEFAULT_RULES
)]
#[case::some_defaults_default_is_to_set_if_empty(
    headers(vec![text("foo", "initial")]),
    headers(vec![text("foo", "bar"), text("bar", "foo")]),
    headers(vec![text("foo", "initial"), text("bar", "foo")]),
    DEFAULT_RULES
)]
#[case::some_defaults_replace_if_set(
    headers(vec![text("foo", "initial")]),
    headers(vec![text("foo", "bar"), text("bar", "foo")]),
    headers(vec![text("foo", "bar"), text("bar", "foo")]),
    &[("foo", MessageListener::HEADER_REPLACE)]
)]
#[case::some_defaults_add_if_set_not_unique_header(
    headers(vec![text("foo", "bar")]),
    headers(vec![text("foo", "foo")]),
    headers(vec![text("foo", "bar"), text("foo", "foo")]),
    &[("foo", MessageListener::HEADER_ADD)]
)]
#[case::bcc_add_another_bcc_unique_header(
    headers(vec![mailboxes("bcc", &["bcc-initial@example.com"])]),
    headers(vec![mailboxes("bcc", &["bcc-default@example.com", "bcc-default-1@example.com"])]),
    headers(vec![mailboxes(
        "bcc",
        &["bcc-initial@example.com", "bcc-default@example.com", "bcc-default-1@example.com"]
    )]),
    DEFAULT_RULES
)]
#[case::bcc_add_a_bcc_holding_a_group_unique_header(
    headers(vec![mailboxes("bcc", &["bcc-initial@example.com"])]),
    headers(vec![mailbox_list("bcc", vec![watchers()])]),
    headers(vec![mailbox_list(
        "bcc",
        vec![address("bcc-initial@example.com").into(), watchers()]
    )]),
    DEFAULT_RULES
)]
#[case::capitalized_header_rule_case_insensitive_replace_if_set(
    headers(vec![text("foo", "initial")]),
    headers(vec![text("foo", "bar"), text("bar", "foo")]),
    headers(vec![text("foo", "bar"), text("bar", "foo")]),
    &[("Foo", MessageListener::HEADER_REPLACE)]
)]
fn testHeaders(
    #[case] initial_headers: Headers,
    #[case] default_headers: Headers,
    #[case] expected_headers: Headers,
    #[case] rules: &[(&str, i64)],
) {
    let message = SharedMessage::from(Message::new(Some(initial_headers), None));
    let listener = MessageListener::new(Some(default_headers), None, rules).expect("listener");
    let envelope: EnvelopeRef = envelope("sender@example.com", "recipient@example.com");
    let mut event = MessageEvent::new(message, envelope, "smtp", false);
    listener.on_message(&mut event).expect("listener");
    assert_eq!(
        Some(expected_headers),
        event.get_message().with_headers(Clone::clone)
    );
}

#[test]
fn testDefaultHeadersAreNotSharedBetweenMessages() {
    let listener = MessageListener::new(
        Some(headers(vec![
            mailboxes("bcc", &["bcc-default@example.com"]),
            text("foo", "default"),
            text("bar", "default"),
        ])),
        None,
        &[
            ("foo", MessageListener::HEADER_REPLACE),
            ("bar", MessageListener::HEADER_ADD),
        ],
    )
    .expect("listener");
    let send = || {
        let initial = headers(vec![text("foo", "initial"), text("bar", "initial")]);
        let message = SharedMessage::from(Message::new(Some(initial), None));
        let envelope = envelope("sender@example.com", "recipient@example.com");
        let mut event = MessageEvent::new(message.clone(), envelope, "smtp", false);
        listener.on_message(&mut event).expect("listener");
        message
    };

    send().with_headers_mut(|headers| {
        for name in ["bcc", "foo", "bar"] {
            match headers.get_mut(name).expect("header") {
                Header::MailboxList(list) => {
                    list.add_address(address("bcc-first-message@example.com"));
                }
                Header::Unstructured(header) => header.set_value("changed"),
                other => panic!("{other:?}"),
            }
        }
    });

    assert_eq!(
        Some(headers(vec![
            text("bar", "initial"),
            mailboxes("bcc", &["bcc-default@example.com"]),
            text("foo", "default"),
            text("bar", "default"),
        ])),
        send().with_headers(Clone::clone)
    );
}
