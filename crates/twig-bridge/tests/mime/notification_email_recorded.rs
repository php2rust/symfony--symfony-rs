//! The bodies of `NotificationEmail` with the bridge's own templates, as PHP
//! renders them (`scripts/record.sh twig-bridge-notification-email`): the
//! emails of `tests/data/notification_emails.json`.
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "twig's Environment takes its extensions and loaders as Rc"
)]

use std::rc::Rc;
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::regex::Pcre;
use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};
use rstest::rstest;
use serde_json::Value as Json;
use symfony_mime::html_to_text_converter::DefaultHtmlToTextConverter;
use symfony_mime::part::Body;
use symfony_mime::{AnyMessage, BodyRendererInterface as _, Email};
use symfony_twig_bridge::mime::{
    BodyRenderer, EnvironmentFn, NotificationEmail, NotificationEmailExt as _,
    TemplatedEmailExt as _, WrappedTemplatedEmail, email_templates,
};
use twig::Environment;
use twig::loader::CompiledArrayLoader;
use twig::runtime_loader::{FactoryRuntimeLoader, Runtime};
use twig_cssinliner_extra::CssInlinerExtension;
use twig_inky_extra::InkyExtension;
use twig_markdown_extra::runtime::RUNTIME_CLASS;
use twig_markdown_extra::{MarkdownExtension, MarkdownInterface, MarkdownRuntime};

use crate::engine;

const EMAILS: &str = include_str!("../data/notification_emails.json");
const BODIES: &str = include_str!("../data/notification_email_bodies.json");

/// The converter of the recorder.
struct Bold;

impl MarkdownInterface for Bold {
    fn convert(&self, body: &[u8]) -> Result<Vec<u8>, twig::Error> {
        let bold = Pcre::new(br"/\*\*(.+?)\*\*/").unwrap();
        let body = bold.replace(body, b"<strong>$1</strong>").unwrap();
        Ok([b"<p>".as_slice(), &body, b"</p>\n"].concat())
    }
}

fn environment() -> Result<Environment, twig::Error> {
    let environment = Environment::new(vec![
        Rc::new(CssInlinerExtension),
        Rc::new(InkyExtension),
        Rc::new(MarkdownExtension),
    ])?;
    environment.add_runtime_loader(Rc::new(FactoryRuntimeLoader::default().with(
        RUNTIME_CLASS,
        || {
            let runtime: Runtime = Rc::new(MarkdownRuntime::new(Box::new(Bold)));
            Ok(runtime)
        },
    )));
    engine::set_loader(
        &environment,
        Rc::new(CompiledArrayLoader {
            templates: email_templates::templates(),
        }),
    );
    Ok(environment)
}

fn email(given: &Json) -> Email {
    let text = |key: &str| given[key].as_str();
    let mut email = if given["public"] == true {
        NotificationEmail::as_public_email(None, None)
    } else {
        NotificationEmail::create(None, None)
    };
    email.subject(text("subject").unwrap()).unwrap();
    email.theme(text("theme").unwrap()).unwrap();
    if let Some(markdown) = text("markdown") {
        email.markdown(markdown).unwrap();
    } else {
        let raw = given["raw"] == true;
        email.content(text("content").unwrap(), raw).unwrap();
    }
    if let Some(importance) = text("importance") {
        email.importance(importance).unwrap();
    }
    if let [Json::String(name), Json::String(url)] =
        given["action"].as_array().map_or(&[][..], Vec::as_slice)
    {
        email.action(name, url).unwrap();
    }
    let mut context = PhpArray::new();
    context.insert("exception", Value::Bool(given["exception"] == true));
    if let Some(footer) = given["context"]["footer_text"].as_str() {
        context.insert("footer_text", Value::from(footer));
    }
    email.context(context).unwrap();
    email
}

#[rstest]
#[case("plain")]
#[case("zurb_2 theme")]
#[case("public")]
#[case("lines and special characters")]
#[case("raw")]
#[case("markdown")]
#[case("action")]
#[case("urgent")]
#[case("high")]
#[case("medium")]
#[case("exception")]
#[case("footer")]
#[case("empty content")]
fn renders_as_php(#[case] name: &str) {
    let emails: Json = serde_json::from_str(EMAILS).unwrap();
    let bodies: Json = serde_json::from_str(BODIES).unwrap();
    assert_eq!(13, emails.as_object().unwrap().len());
    let renderer = BodyRenderer::new(
        EnvironmentFn::new(environment),
        PhpArray::new(),
        Some(Arc::new(DefaultHtmlToTextConverter::new())),
        None,
    );

    let mut message = AnyMessage::from(email(&emails[name]));
    renderer.render(&mut message).unwrap();

    let AnyMessage::Email(email) = message else {
        unreachable!("an e-mail stays an e-mail")
    };
    let body = |body: Option<&Body>| match body {
        Some(Body::String(body)) => String::from_utf8(body.clone()).unwrap(),
        other => panic!("a text: {other:?}"),
    };
    assert_eq!(bodies[name]["text"], body(email.get_text_body()));
    let html = body(email.get_html_body());
    let expected = bodies[name]["html"].as_str().unwrap();
    for (expected, actual) in expected.lines().zip(html.lines()) {
        assert_eq!(expected, actual);
    }
    assert_eq!(expected, html);
}

/// `NotificationEmailTest::testTextTemplateWithException`.
#[test]
fn testTextTemplateWithException() {
    let mut email = NotificationEmail::create(None, None);
    email
        .content("Foo", false)
        .unwrap()
        .exception(&Thrown::new("Exception", "Bar", 0))
        .unwrap();
    let template = email.get_text_template().unwrap().unwrap();
    let mut context = email.get_context().unwrap();
    let twig = EnvironmentFn::new(environment);
    let wrapped = WrappedTemplatedEmail::new(twig, Arc::new(Mutex::new(email)));
    context.insert("email", Value::new_object(wrapped));

    let text = environment()
        .unwrap()
        .render(template.as_bytes(), context)
        .unwrap();

    let text = String::from_utf8(text).unwrap();
    let lines: Vec<&str> = text
        .trim()
        .lines()
        .filter(|line| !line.is_empty())
        .collect();
    assert_eq!(vec!["Bar", "Foo", "Exception stack trace attached."], lines);
}
