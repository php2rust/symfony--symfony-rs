//! Port of Symfony\Bridge\Twig\Tests\Mime\BodyRendererTest.php.
//!
//! The `ArrayLoader` templates are compiled ahead of time (build.rs,
//! `tests/fixtures/mime/body_renderer.json`); the test's
//! `TwigFunction('locale_switcher_locale', [$localeSwitcher, 'getLocale'])`
//! is [`locale_switcher_locale`], over the switcher of the running test.
//!
//! Upstream: symfony/twig-bridge Tests/Mime/BodyRendererTest.php

#![expect(
    clippy::disallowed_types,
    reason = "twig's Environment takes its extensions and loaders as Rc"
)]

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use php2rs_compatibility_tools::value::object::Closure;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use symfony_mime::html_to_text_converter::DefaultHtmlToTextConverter;
use symfony_mime::part::{Body, DataPart, Part};
use symfony_mime::{AnyMessage, BodyRendererInterface, Class, Email};
use symfony_translation::locale_switcher::LocaleSwitcher;
use symfony_twig_bridge::mime::body_renderer::SharedConverter;
use symfony_twig_bridge::mime::{BodyRenderer, EnvironmentFn, TemplatedEmail, TemplatedEmailExt};
use twig::extension::Extension;
use twig::loader::{ArrayLoader, CompiledLoader};
use twig::runtime::{Call, R};
use twig::{Environment, TwigCallable};

use crate::engine;

thread_local! {
    /// The `LocaleSwitcher` of the running test.
    static LOCALE_SWITCHER: RefCell<Option<Arc<LocaleSwitcher>>> = const { RefCell::new(None) };
}

/// `locale_switcher_locale()`: `$localeSwitcher->getLocale()`.
#[expect(clippy::unnecessary_wraps, reason = "a Twig function returns R")]
pub fn locale_switcher_locale(_call: &Call<'_>, _arguments: Vec<Value>) -> R {
    let locale = LOCALE_SWITCHER.with(|switcher| {
        switcher
            .borrow()
            .as_ref()
            .map(|switcher| switcher.get_locale())
    });
    Ok(locale.map_or(Value::Null, Value::from))
}

/// The tests' extension, as the build compiled the templates with it.
struct MimeTestExtension;

impl Extension for MimeTestExtension {
    fn name(&self) -> &'static str {
        "MimeTestExtension"
    }

    fn functions(&self) -> Vec<TwigCallable> {
        vec![TwigCallable::function("locale_switcher_locale", None).rust(
            "crate::mime::body_renderer_test::locale_switcher_locale",
            Vec::new(),
        )]
    }
}

/// `new Environment(new ArrayLoader($templates))`.
fn twig(templates: Vec<(&'static str, &'static str)>) -> Arc<EnvironmentFn> {
    EnvironmentFn::new(move || {
        let extensions: Vec<Rc<dyn Extension>> = vec![Rc::new(MimeTestExtension)];
        let environment = Environment::new(extensions)?;
        let loader = ArrayLoader::new(templates.clone());
        engine::set_loader(
            &environment,
            Rc::new(CompiledLoader::new(
                Rc::new(loader),
                super::generated::array::templates(),
            )),
        );
        Ok(environment)
    })
}

/// `(new TemplatedEmail())->to('fabien@symfony.com')->from('helene@symfony.com')`.
fn templated_email() -> Email {
    let mut email = TemplatedEmail::create(None, None);
    email.to(["fabien@symfony.com"]).unwrap();
    email.from(["helene@symfony.com"]).unwrap();
    email
}

/// `$renderer->render($email)`.
fn render(renderer: &BodyRenderer, email: Email) -> Result<Email, symfony_mime::Error> {
    let mut message = AnyMessage::from(email);
    renderer.render(&mut message)?;
    match message {
        AnyMessage::Email(email) => Ok(*email),
        _ => unreachable!("an e-mail stays an e-mail"),
    }
}

/// `prepareEmail()`.
fn prepare_email(
    text: Option<&'static str>,
    html: Option<&'static str>,
    context: PhpArray,
    converter: Option<SharedConverter>,
    locale_switcher: Option<Arc<LocaleSwitcher>>,
    locale: Option<&str>,
) -> Result<Email, symfony_mime::Error> {
    let twig = twig(vec![
        ("text", text.unwrap_or_default()),
        ("html", html.unwrap_or_default()),
        ("document.txt", "Some text document..."),
        ("image.jpg", "Some image data"),
    ]);

    LOCALE_SWITCHER.with(|switcher| switcher.borrow_mut().clone_from(&locale_switcher));

    let renderer = BodyRenderer::new(twig, PhpArray::new(), converter, locale_switcher);
    let mut email = templated_email();
    email.locale(locale)?.context(context)?;

    if text.is_some() {
        email.text_template(Some("text"))?;
    }
    if html.is_some() {
        email.html_template(Some("html"))?;
    }
    render(&renderer, email)
}

fn default_converter() -> SharedConverter {
    Arc::new(DefaultHtmlToTextConverter::new())
}

/// `$body->getParts()` of an `AlternativePart`, as bodies.
fn alternative_parts(email: &Email) -> Vec<String> {
    let body = email.get_body().unwrap();
    assert_eq!(
        "Symfony\\Component\\Mime\\Part\\Multipart\\AlternativePart",
        body.class()
    );
    let Part::Multipart(body) = body else {
        unreachable!("an AlternativePart")
    };
    body.get_parts()
        .unwrap()
        .iter()
        .map(|part| String::from_utf8(part.body_to_string().unwrap()).unwrap())
        .collect()
}

/// `str_replace(['=', "\n"], ['=3D', "\r\n"], $html)`.
fn quoted(html: &str) -> String {
    html.replace('=', "=3D").replace('\n', "\r\n")
}

fn text_body(email: &Email) -> Option<String> {
    match email.get_text_body() {
        Some(Body::String(text)) => Some(String::from_utf8(text.clone()).unwrap()),
        _ => None,
    }
}

fn html_body(email: &Email) -> Option<String> {
    match email.get_html_body() {
        Some(Body::String(html)) => Some(String::from_utf8(html.clone()).unwrap()),
        _ => None,
    }
}

#[test]
fn testRenderTextOnly() {
    let email = prepare_email(Some("Text"), None, PhpArray::new(), None, None, None).unwrap();
    assert_eq!(
        b"Text".to_vec(),
        email.get_body().unwrap().body_to_string().unwrap()
    );
}

#[test]
fn testRenderHtmlOnlyWithDefaultConverter() {
    let html = r#"<head><meta charset="utf-8"></head><b>HTML</b><style>css</style>"#;
    let email = prepare_email(
        None,
        Some(html),
        PhpArray::new(),
        Some(default_converter()),
        None,
        None,
    )
    .unwrap();
    let parts = alternative_parts(&email);
    assert_eq!("HTML", parts[0]);
    assert_eq!(quoted(html), parts[1]);
}

#[test]
fn testRenderHtmlOnlyWithLeagueConverter() {
    let html = r#"<head><meta charset="utf-8"></head><b>HTML</b><style>css</style>"#;
    let email = prepare_email(None, Some(html), PhpArray::new(), None, None, None).unwrap();
    let parts = alternative_parts(&email);
    assert_eq!("**HTML**", parts[0]);
    assert_eq!(quoted(html), parts[1]);
}

#[test]
fn testRenderMultiLineHtmlOnly() {
    let html = "<head>\n<style type=\"text/css\">\ncss\n</style>\n</head>\n<b>HTML</b>";
    let email = prepare_email(None, Some(html), PhpArray::new(), None, None, None).unwrap();
    let parts = alternative_parts(&email);
    assert_eq!("**HTML**", parts[0].replace(['\r', '\n'], ""));
    assert_eq!(quoted(html), parts[1]);
}

#[test]
fn testRenderHtmlOnlyWithTextSet() {
    let mut email =
        prepare_email(None, Some("<b>HTML</b>"), PhpArray::new(), None, None, None).unwrap();
    email.text(Some(Body::from("Text")), "utf-8").unwrap();
    let parts = alternative_parts(&email);
    assert_eq!("Text", parts[0]);
    assert_eq!("<b>HTML</b>", parts[1]);
}

#[test]
fn testRenderTextAndHtml() {
    let email = prepare_email(
        Some("Text"),
        Some("<b>HTML</b>"),
        PhpArray::new(),
        None,
        None,
        None,
    )
    .unwrap();
    let parts = alternative_parts(&email);
    assert_eq!("Text", parts[0]);
    assert_eq!("<b>HTML</b>", parts[1]);
}

#[test]
fn testRenderWithContextReservedEmailEntry() {
    let error = prepare_email(
        Some("Text"),
        Some(""),
        php_array!["email" => Value::from("reserved!")],
        None,
        None,
        None,
    )
    .unwrap_err();
    assert_eq!(Class::InvalidArgument, error.class());
}

#[test]
fn testRenderedOnce() {
    let twig = twig(vec![("text", "Text")]);
    let renderer = BodyRenderer::new(twig, PhpArray::new(), None, None);
    let mut email = templated_email();
    email.text_template(Some("text")).unwrap();

    assert!(!email.is_rendered().unwrap());
    let mut email = render(&renderer, email).unwrap();
    assert!(email.is_rendered().unwrap());

    assert_eq!(Some("Text".to_owned()), text_body(&email));

    email.text(Some(Body::from("reset")), "utf-8").unwrap();
    assert!(email.is_rendered().unwrap());

    let email = render(&renderer, email).unwrap();
    assert_eq!(Some("reset".to_owned()), text_body(&email));
}

#[test]
fn testRenderedOnceUnserializableContext() {
    let twig = twig(vec![("text", "Text")]);
    let renderer = BodyRenderer::new(twig, PhpArray::new(), None, None);
    let mut email = templated_email();
    email.text_template(Some("text")).unwrap();
    email
        .context(php_array!["foo" => Closure::object(|_| Value::from("bar"))])
        .unwrap();

    let email = render(&renderer, email).unwrap();
    assert_eq!(Some("Text".to_owned()), text_body(&email));
}

#[test]
fn testRenderWithLocale() {
    let locale_switcher = Arc::new(LocaleSwitcher::new("en", Vec::new(), None));
    let email = prepare_email(
        None,
        Some("Locale: {{ locale_switcher_locale() }}"),
        PhpArray::new(),
        Some(default_converter()),
        Some(locale_switcher),
        Some("fr"),
    )
    .unwrap();

    assert_eq!(Some("Locale: fr".to_owned()), text_body(&email));
    assert_eq!(Some("Locale: fr".to_owned()), html_body(&email));
}

#[test]
fn testImageReturnsDataPartContentId() {
    let email = prepare_email(
        None,
        Some(r#"{{ email.image("image.jpg") }}"#),
        PhpArray::new(),
        None,
        None,
        None,
    )
    .unwrap();
    let html = html_body(&email).unwrap();

    assert!(html.starts_with("cid:"), "{html}");
    let cid = &html[4..];

    let inline_parts: Vec<DataPart> = email
        .get_attachments()
        .into_iter()
        .filter(DataPart::has_content_id)
        .collect();
    assert_eq!(1, inline_parts.len());

    assert_eq!(cid, inline_parts[0].get_content_id().unwrap());
}

#[test]
fn testRepeatedImageIsEmbeddedOnce() {
    let email = prepare_email(
        None,
        Some(r#"<img src="{{ email.image("image.jpg") }}"><img src="{{ email.image("image.jpg") }}">"#),
        PhpArray::new(),
        None,
        None,
        None,
    )
    .unwrap();

    let attachments = email.get_attachments();
    assert_eq!(1, attachments.len());
    let cid = attachments[0].clone().get_content_id().unwrap();
    assert_eq!(
        Some(format!(r#"<img src="cid:{cid}"><img src="cid:{cid}">"#)),
        html_body(&email)
    );
    let text = String::from_utf8(email.to_string().unwrap()).unwrap();
    assert_eq!(1, text.matches(&format!("Content-ID: <{cid}>")).count());
}
