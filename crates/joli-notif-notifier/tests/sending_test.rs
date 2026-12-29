//! What the transport gives to the notifier, and what it makes of the answer.
//!
//! Upstream: none

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_joli_notif_notifier::jolinotif::{Error, Notification, NotifierInterface};
use php2rs_rustfony_joli_notif_notifier::{JoliNotifOptions, JoliNotifTransport};
use symfony_notifier::test::TestOptions;
use symfony_notifier::test::messages::desktop;
use symfony_notifier::transport::TransportInterface as _;

/// Keeps the notifications and gives one answer.
struct Recorder {
    answer: Result<bool, Error>,
    sent: Mutex<Vec<Notification>>,
}

impl NotifierInterface for Recorder {
    fn send(&self, notification: &Notification) -> Result<bool, Error> {
        self.sent.lock().unwrap().push(notification.clone());
        self.answer.clone()
    }
}

fn recorder(answer: Result<bool, Error>) -> (Arc<Recorder>, JoliNotifTransport) {
    let recorder = Arc::new(Recorder {
        answer,
        sent: Mutex::default(),
    });
    let transport = JoliNotifTransport::new(Arc::clone(&recorder) as _, None);
    (recorder, transport)
}

#[test]
fn a_message_becomes_a_notification() {
    let (recorder, transport) = recorder(Ok(true));
    let icon = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/image.gif");
    let options = JoliNotifOptions::default()
        .set_icon_path(icon)
        .set_extra_option("sound", "Frog")
        .set_extra_option("count", 3);

    let sent = transport
        .send(&desktop("Title", "Text", Some(Arc::new(options))))
        .unwrap()
        .unwrap();

    assert_eq!("jolinotif://localhost", sent.get_transport());
    let sent = recorder.sent.lock().unwrap();
    let [notification] = sent.as_slice() else {
        panic!("one notification")
    };
    assert_eq!(Some("Title"), notification.get_title());
    assert_eq!(Some("Text"), notification.get_body());
    assert!(notification.get_icon().unwrap().ends_with("image.gif"));
    assert_eq!(Some(&Value::from("Frog")), notification.get_option("sound"));
    assert_eq!(Some(&Value::from(3)), notification.get_option("count"));
    drop(sent);
}

#[test]
fn a_failure_is_an_exception() {
    let (_, transport) = recorder(Ok(false));

    let error = transport.send(&desktop("Title", "Text", None)).unwrap_err();

    assert_eq!(
        "An error occurred while sending a notification via the \
         \"Symfony\\Component\\Notifier\\Bridge\\JoliNotif\\JoliNotifTransport\" transport.",
        error.message()
    );
}

#[test]
fn an_exception_of_the_library_is_thrown() {
    let message = "Notification body can not be empty";
    let (_, transport) = recorder(Err(Error::InvalidNotification(message.to_owned())));

    let error = transport.send(&desktop("Title", "", None)).unwrap_err();

    assert_eq!(message, error.message());
}

#[test]
fn options_of_another_bridge_are_not_supported() {
    let (recorder, transport) = recorder(Ok(true));

    let error = transport
        .send(&desktop(
            "Title",
            "Text",
            Some(Arc::new(TestOptions::default())),
        ))
        .unwrap_err();

    assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\UnsupportedOptionsException"));
    assert!(recorder.sent.lock().unwrap().is_empty());
}
