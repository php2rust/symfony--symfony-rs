//! Port of Symfony\Bundle\WebProfilerBundle\Tests\Resources\MailerPanelTest.php.
//!
//! The panel is the compiled `@WebProfiler/Collector/mailer.html.twig`
//! ([`ViewsLoader`]), rendered with `strict_variables` and the bundle's
//! Twig `WebProfilerExtension`; the collector is the one read back from
//! its serialized data, as the profiler stores it.
//!
//! Upstream: symfony/web-profiler-bundle Tests/Resources/MailerPanelTest.php

#![expect(
    clippy::disallowed_types,
    reason = "Twig environments and extensions are Rc"
)]

use std::collections::HashSet;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::value::php_array;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::data_collector::DataCollectorInterface;
use symfony_http_kernel::profiler::ProfiledCollector;
use symfony_http_kernel::profiler::collector::collector as shared_collector;
use symfony_mailer::data_collector::MessageDataCollector;
use symfony_mailer::envelope::Envelope;
use symfony_mailer::event::MessageEvent;
use symfony_mailer::event_listener::MessageLoggerListener;
use symfony_mailer::shared::{EnvelopeRef, SharedMessage};
use symfony_mime::header::Headers;
use symfony_mime::part::{DataPart, File};
use symfony_mime::{Address, AnyMessage, Email, Message};
use symfony_web_profiler_bundle::controller::profiler_controller::collector_value;
use symfony_web_profiler_bundle::twig::web_profiler_extension::WebProfilerExtension;
use symfony_web_profiler_bundle::views::ViewsLoader;
use twig::{Environment, EnvironmentOptions};

/// `tempnam(sys_get_temp_dir(), 'sf_mailer_panel_')` with
/// `'attachment content'` in it; removed when dropped (`tearDown()`).
struct Attachment(PathBuf);

impl Attachment {
    fn new() -> Self {
        static COUNT: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "sf_mailer_panel_{}_{}",
            std::process::id(),
            COUNT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::write(&path, "attachment content").unwrap();
        Self(path)
    }

    fn path(&self) -> String {
        self.0.to_string_lossy().into_owned()
    }
}

impl Drop for Attachment {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// `createEmail()`.
fn create_email(attachment: &Attachment) -> AnyMessage {
    let mut email = Email::new(None, None);
    email.from(["fabien@example.com"]).unwrap();
    email.to(["helene@example.com"]).unwrap();
    email.subject("Hello").unwrap();
    email.text(Some("Hello!".into()), "utf-8").unwrap();
    email.html(Some("<p>Hello!</p>".into()), "utf-8").unwrap();
    email
        .attach_from_path(attachment.path(), Some(b"file.txt"), Some("text/plain"))
        .unwrap();
    email.into()
}

/// `renderPanel($message, $deleteFile)`.
fn render_panel(message: AnyMessage, attachment: &Attachment, delete_file: bool) -> String {
    let listener = Arc::new(MessageLoggerListener::new(None));
    listener.on_message(&MessageEvent::new(
        SharedMessage::new(message),
        EnvelopeRef::new(
            Envelope::new(
                Address::create("fabien@example.com").unwrap(),
                vec![Address::create("helene@example.com").unwrap()],
            )
            .unwrap(),
        ),
        "null://",
        false,
    ));

    render_panel_of_listener(listener, || {
        if delete_file {
            std::fs::remove_file(&attachment.0).unwrap();
        }
    })
}

/// `renderPanelOfListener($listener, $deleteFile)`; `before_render` deletes
/// the file.
fn render_panel_of_listener(
    listener: Arc<MessageLoggerListener>,
    before_render: impl FnOnce(),
) -> String {
    let mut collector = MessageDataCollector::new(listener);
    collector.collect(&Request::default(), &Response::default(), None);

    // the profiler renders the panel from the stored profile, long after the request
    let collector = MessageDataCollector::from_serialized(&collector.serialize());

    before_render();

    let twig = Environment::with_options(
        vec![Rc::new(WebProfilerExtension::new(None))],
        EnvironmentOptions {
            strict_variables: true,
            ..EnvironmentOptions::default()
        },
    )
    .unwrap();
    twig.set_loader(Rc::new(ViewsLoader));

    let boxed: Box<dyn ProfiledCollector> = Box::new(collector);
    let panel = twig
        .load(b"@WebProfiler/Collector/mailer.html.twig")
        .unwrap()
        .render_block(
            &twig,
            b"panel",
            php_array!["collector" => collector_value(shared_collector(boxed))],
        )
        .unwrap();
    String::from_utf8(panel).unwrap()
}

#[test]
fn testPanelRendersTheAttachmentAndTheRawMessage() {
    let attachment = Attachment::new();
    let panel = render_panel(create_email(&attachment), &attachment, false);

    assert!(panel.contains("Attachments <span>(1 file / 18 bytes)</span>"));
    assert!(panel.contains("file.txt"));
    assert!(panel.contains("Download as EML file"));
    assert!(!panel.contains("not readable anymore"));
}

#[test]
fn testPanelRendersWhenTheAttachedFileIsDeleted() {
    let attachment = Attachment::new();
    let panel = render_panel(create_email(&attachment), &attachment, true);

    assert!(panel.contains("Attachments <span>(1 file / 0 bytes)</span>"));
    assert!(panel.contains("(the file is not readable anymore)"));
    assert!(panel.contains("The raw message cannot be generated."));
    assert!(!panel.contains("Download as EML file"));
}

#[test]
fn testPanelRendersWhenTheFileOfANonEmailMessageIsDeleted() {
    let attachment = Attachment::new();
    let mut headers = Headers::default();
    headers
        .add_mailbox_list_header("From", ["fabien@example.com"])
        .unwrap();
    let message = Message::new(
        Some(headers),
        Some(
            DataPart::new(
                File::new(attachment.path(), None),
                Some(b"file.txt"),
                Some("text/plain"),
                None,
            )
            .unwrap()
            .into(),
        ),
    );

    let panel = render_panel(message.into(), &attachment, true);

    assert!(panel.contains("The body is not readable anymore."));
    assert!(panel.contains("The raw message cannot be generated."));
}

#[test]
fn testPanelRendersAnEmailWithoutBody() {
    let mut email = Email::new(None, None);
    email.from(["fabien@example.com"]).unwrap();
    email.to(["helene@example.com"]).unwrap();
    email.subject("Hello").unwrap();

    let panel = render_panel(email.into(), &Attachment::new(), false);

    assert!(panel.contains("The text body is empty."));
    assert!(panel.contains("The HTML body is empty."));
    assert_eq!(2, panel.matches("The message has no body.").count());
    assert!(!panel.contains("Download as EML file"));
}

#[test]
fn testPanelRendersAMessageWithoutBody() {
    let mut headers = Headers::default();
    headers
        .add_mailbox_list_header("From", ["fabien@example.com"])
        .unwrap();

    let message = Message::new(Some(headers), None);
    let panel = render_panel(message.into(), &Attachment::new(), false);

    assert!(panel.contains("The body is empty."));
    assert_eq!(1, panel.matches("The message has no body.").count());
    assert!(panel.contains("Download as EML file"));
}

#[test]
fn testPanelRendersAnEmailWithoutSender() {
    let mut email = Email::new(None, None);
    email.to(["helene@example.com"]).unwrap();
    email.subject("Hello").unwrap();
    email.text(Some("Hello!".into()), "utf-8").unwrap();

    let panel = render_panel(email.into(), &Attachment::new(), false);

    assert!(panel.contains("text/plain charset: utf-8"));
    assert!(panel.contains("The raw message cannot be generated."));
    assert!(!panel.contains("The message has no body."));
    assert!(!panel.contains("Download as EML file"));
}

/// The names that start with `prefix` and stand between `start` and a `"`.
pub fn names<'a>(panel: &'a str, start: &str, prefix: &str) -> Vec<&'a str> {
    panel
        .split(start)
        .skip(1)
        .filter_map(|rest| rest.split_once('"'))
        .map(|(name, _)| name)
        .filter(|name| name.starts_with(prefix))
        .collect()
}

#[test]
fn testPanelLinksEachRowToTheEmailOfItsTransport() {
    let listener = Arc::new(MessageLoggerListener::new(None));
    for transport in ["main", "backup"] {
        for subject in ["First", "Second"] {
            let mut email = Email::new(None, None);
            email.from(["fabien@example.com"]).unwrap();
            email.to(["helene@example.com"]).unwrap();
            email.subject(subject).unwrap();
            email.text(Some("Hello!".into()), "utf-8").unwrap();
            let message = SharedMessage::new(AnyMessage::from(email));
            let envelope = Envelope::create(&message).unwrap();
            listener.on_message(&MessageEvent::new(
                message,
                EnvelopeRef::new(envelope),
                transport,
                false,
            ));
        }
    }

    let panel = render_panel_of_listener(listener, || {});

    let rows: String = panel
        .split("<tr ")
        .skip(1)
        .filter_map(|rest| rest.split_once('>'))
        .map(|(attributes, _)| attributes)
        .collect();
    let targets = names(&rows, "data-target=\"#", "email-");
    let ids = names(&panel, "id=\"", "email-");

    assert_eq!(4, ids.iter().collect::<HashSet<_>>().len());
    assert_eq!(ids, targets);
}
