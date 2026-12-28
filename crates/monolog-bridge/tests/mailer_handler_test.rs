//! Port of Symfony\Bridge\Monolog\Tests\Handler\MailerHandlerTest.php
//!
//! The mocked mailer keeps the e-mails it is asked to send; each test
//! checks their number (`expects($this->once())` or `never()`) and the
//! e-mail, as the `with($this->callback(...))` constraint does.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/monolog-bridge Tests/Handler/MailerHandlerTest.php

use std::sync::{Arc, Mutex};

use monolog::formatter::{HtmlFormatter, LineFormatter};
use monolog::handler::{FormattableHandlerInterface, HandlerInterface};
use monolog::{Level, LevelSpec, LogRecord, SharedFormatter};
use php2rs_compatibility_tools::value::Thrown;
use php2rs_rustfony_monolog_bridge::handler::mailer_handler::TRUNCATION_MARKER;
use php2rs_rustfony_monolog_bridge::handler::{
    MailerHandler, MailerHandlerOptions, MessageTemplate,
};
use rstest::{fixture, rstest};
use symfony_mailer::{EnvelopeRef, MailerInterface, Result, SharedMessage};
use symfony_mime::{AnyMessage, Email};

use crate::record_factory::RecordFactory;

/// `$this->createMock(MailerInterface::class)`: the e-mails sent.
#[derive(Default)]
struct MockMailer {
    sent: Mutex<Vec<Email>>,
}

impl MailerInterface for MockMailer {
    fn send(&self, message: &SharedMessage, _: Option<&EnvelopeRef>) -> Result<()> {
        let AnyMessage::Email(email) = &*message.lock() else {
            panic!("not an Email");
        };
        self.sent.lock().unwrap().push((**email).clone());
        Ok(())
    }
}

impl MockMailer {
    /// The one e-mail sent (`expects($this->once())`).
    fn sent_once(&self) -> Email {
        let sent = self.sent.lock().unwrap();
        assert_eq!(1, sent.len());
        sent[0].clone()
    }
}

/// `setUp()`.
#[fixture]
fn mailer() -> Arc<MockMailer> {
    Arc::new(MockMailer::default())
}

/// `(new Email())->subject($subject)`.
fn template(subject: &str) -> MessageTemplate {
    let mut email = Email::default();
    email.subject(subject).unwrap();
    MessageTemplate::Email(Box::new(email))
}

/// `new MailerHandler($mailer, $template, Level::Debug, true,
/// $subjectMaxLength)`.
fn handler_with_max(
    mailer: &Arc<MockMailer>,
    subject: &str,
    subject_max_length: i64,
) -> std::result::Result<MailerHandler, Thrown> {
    MailerHandler::new(
        Arc::clone(mailer) as Arc<dyn MailerInterface>,
        template(subject),
        MailerHandlerOptions {
            subject_max_length,
            ..MailerHandlerOptions::default()
        },
    )
}

/// A handler with `$formatter`.
fn with_formatter(handler: MailerHandler, formatter: SharedFormatter) -> MailerHandler {
    handler.set_formatter(formatter).unwrap();
    handler
}

/// `new LineFormatter()`.
fn line_formatter() -> SharedFormatter {
    Arc::new(LineFormatter::default())
}

/// `getRecord($level, $message)`.
fn get_record(level: Level, message: &str) -> LogRecord {
    RecordFactory {
        level,
        message: message.to_owned(),
        ..RecordFactory::default()
    }
    .create()
}

/// `$email->getSubject()`.
fn subject(email: &Email) -> String {
    String::from_utf8(email.get_subject().unwrap()).unwrap()
}

#[rstest]
fn testHandle(mailer: Arc<MockMailer>) {
    let handler = with_formatter(
        handler_with_max(&mailer, "Alert: %level_name% %message%", 200).unwrap(),
        line_formatter(),
    );

    handler
        .handle(get_record(Level::Warning, "message"))
        .unwrap();

    let email = mailer.sent_once();
    assert_eq!("Alert: WARNING message", subject(&email));
    assert!(email.get_html_body().is_none());
}

#[rstest]
fn testHandleBatch(mailer: Arc<MockMailer>) {
    let handler = with_formatter(
        handler_with_max(&mailer, "Alert: %level_name% %message%", 200).unwrap(),
        line_formatter(),
    );

    handler
        .handle_batch(vec![
            get_record(Level::Debug, "debug message 1"),
            get_record(Level::Debug, "debug message 2"),
            get_record(Level::Info, "information"),
            get_record(Level::Warning, "warning"),
            get_record(Level::Error, "error"),
        ])
        .unwrap();

    let email = mailer.sent_once();
    assert_eq!("Alert: ERROR error", subject(&email));
    assert!(email.get_html_body().is_none());
}

#[rstest]
fn testMessageCreationIsLazyWhenUsingCallback(mailer: Arc<MockMailer>) {
    let callback = MessageTemplate::Callback(Arc::new(|_, _| {
        Err(Thrown::new(
            "RuntimeException",
            "Email creation callback should not have been called in this test",
            0,
        ))
    }));
    let handler = MailerHandler::new(
        Arc::clone(&mailer) as Arc<dyn MailerInterface>,
        callback,
        MailerHandlerOptions {
            level: LevelSpec::Level(Level::Alert),
            ..MailerHandlerOptions::default()
        },
    )
    .unwrap();

    handler
        .handle_batch(vec![
            get_record(Level::Debug, "test"),
            get_record(Level::Info, "test"),
        ])
        .unwrap();

    assert!(mailer.sent.lock().unwrap().is_empty());
}

#[rstest]
fn testHtmlContent(mailer: Arc<MockMailer>) {
    let handler = with_formatter(
        handler_with_max(&mailer, "Alert: %level_name% %message%", 200).unwrap(),
        Arc::new(HtmlFormatter::new(None)),
    );

    handler
        .handle(get_record(Level::Warning, "message"))
        .unwrap();

    let email = mailer.sent_once();
    assert_eq!("Alert: WARNING message", subject(&email));
    assert!(email.get_text_body().is_none());
}

#[rstest]
#[case::testSubjectIsTruncatedWithEllipsis("Alert: %message%", 50, "a".repeat(200), format!("Alert: {}[...]", "a".repeat(38)))]
#[case::testSubjectIsNotTruncatedWhenShorterThanMax("Alert: %message%", 50, "short".to_owned(), "Alert: short".to_owned())]
#[case::testSubjectIsTruncatedSafelyForMultibyteCharacters("Alert: %message%", 50, "é".repeat(200), format!("Alert: {}[...]", "é".repeat(38)))]
#[case::testSubjectMaxLengthZeroDisablesTruncation("Alert: %message%", 0, "a".repeat(500), format!("Alert: {}", "a".repeat(500)))]
#[case::testSubjectNotTruncatedAtExactBoundary("%message%", 50, "a".repeat(50), "a".repeat(50))]
#[case::testSubjectTruncatedJustPastBoundary("%message%", 50, "a".repeat(51), format!("{}[...]", "a".repeat(45)))]
fn subject_truncation(
    mailer: Arc<MockMailer>,
    #[case] template: &str,
    #[case] subject_max_length: i64,
    #[case] message: String,
    #[case] expected: String,
) {
    let handler = with_formatter(
        handler_with_max(&mailer, template, subject_max_length).unwrap(),
        line_formatter(),
    );

    handler
        .handle(get_record(Level::Warning, &message))
        .unwrap();

    assert_eq!(expected, subject(&mailer.sent_once()));
}

#[rstest]
fn testSubjectDefaultMaxLengthTruncatesLongMessages(mailer: Arc<MockMailer>) {
    let handler = with_formatter(
        handler_with_max(&mailer, "Alert: %message%", 200).unwrap(),
        line_formatter(),
    );

    handler
        .handle(get_record(Level::Warning, &"a".repeat(500)))
        .unwrap();

    let subject = subject(&mailer.sent_once());
    assert_eq!(200, subject.chars().count());
    assert!(subject.ends_with(TRUNCATION_MARKER));
}

#[rstest]
#[case::testNegativeSubjectMaxLengthThrows(-1)]
#[case::testSubjectMaxLengthSmallerThanMarkerThrows(4)]
fn invalid_subject_max_length(mailer: Arc<MockMailer>, #[case] subject_max_length: i64) {
    let error = handler_with_max(&mailer, "Alert: %message%", subject_max_length).unwrap_err();

    assert_eq!("InvalidArgumentException", error.class);
    assert!(mailer.sent.lock().unwrap().is_empty());
}
