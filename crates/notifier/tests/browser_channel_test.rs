//! Upstream: symfony/notifier Tests/Channel/BrowserChannelTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Handle;
use php2rs_rustfony_notifier::channel::{BrowserChannel, ChannelInterface};
use php2rs_rustfony_notifier::flash_message::ImportanceMapper;
use php2rs_rustfony_notifier::notification::{
    IMPORTANCE_HIGH, IMPORTANCE_LOW, IMPORTANCE_MEDIUM, IMPORTANCE_URGENT, Notification,
};
use php2rs_rustfony_notifier::recipient::Recipient;
use rstest::rstest;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestStack;
use symfony_http_foundation::session::Session;
use symfony_http_foundation::session::flash::flash_bag::FlashBag;
use symfony_http_foundation::session::flash_bag_aware_session_interface::FlashBagAwareSessionInterface;
use symfony_http_foundation::session::session_interface::SessionInterface;
use symfony_http_foundation::session::storage::mock_array_session_storage::MockArraySessionStorage;

fn session() -> Arc<Session> {
    Arc::new(
        Session::new(
            Arc::new(MockArraySessionStorage::default()),
            None,
            Some(Arc::new(FlashBag::default())),
            None,
        )
        .expect("session"),
    )
}

fn browser_channel(session: &Arc<Session>, mapper: ImportanceMapper) -> BrowserChannel {
    let mut request = Request::create("/").expect("request");
    let session: Arc<dyn SessionInterface> = session.clone();
    request.set_session(session);
    let stack = RequestStack::default();
    stack.push(Handle::new(request));
    BrowserChannel::new(stack, Some(Arc::new(mapper)))
}

#[rstest]
#[case::default_urgent(ImportanceMapper::DEFAULT, IMPORTANCE_URGENT, "notification")]
#[case::default_high(ImportanceMapper::DEFAULT, IMPORTANCE_HIGH, "notification")]
#[case::default_medium(ImportanceMapper::DEFAULT, IMPORTANCE_MEDIUM, "notification")]
#[case::default_low(ImportanceMapper::DEFAULT, IMPORTANCE_LOW, "notification")]
#[case::bootstrap_urgent(ImportanceMapper::BOOTSTRAP, IMPORTANCE_URGENT, "danger")]
#[case::bootstrap_high(ImportanceMapper::BOOTSTRAP, IMPORTANCE_HIGH, "warning")]
#[case::bootstrap_medium(ImportanceMapper::BOOTSTRAP, IMPORTANCE_MEDIUM, "info")]
#[case::bootstrap_low(ImportanceMapper::BOOTSTRAP, IMPORTANCE_LOW, "success")]
fn testImportanceLevelIsReflectedInFlashMessageType(
    #[case] mapper: ImportanceMapper,
    #[case] importance: &str,
    #[case] expected_flash_message_type: &str,
) {
    let session = session();
    let browser_channel = browser_channel(&session, mapper);
    let notification = Notification::shared("", &[]);
    notification.importance(importance);
    let recipient = Recipient::new("hello@example.com", "").expect("recipient");

    browser_channel
        .notify(&notification, &recipient, None)
        .expect("notified");

    let flashes = session
        .get_flash_bag()
        .expect("flash bag")
        .all()
        .expect("all");
    let first = flashes
        .keys()
        .next()
        .map(|k| String::from_utf8_lossy(&k.bytes()).into_owned());
    assert_eq!(Some(expected_flash_message_type.to_owned()), first);
}

#[test]
fn testUnknownImportanceMappingIsReported() {
    let session = session();
    let browser_channel = browser_channel(&session, ImportanceMapper::DEFAULT);
    let notification = Notification::shared("", &[]);
    notification.importance("unknown-importance-string");
    let recipient = Recipient::new("hello@example.com", "").expect("recipient");

    let error = browser_channel
        .notify(&notification, &recipient, None)
        .expect_err("FlashMessageImportanceMapperException");
    assert!(
        error
            .is_a("Symfony\\Component\\Notifier\\Exception\\FlashMessageImportanceMapperException")
    );
}
