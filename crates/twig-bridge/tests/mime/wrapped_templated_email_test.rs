//! Port of Symfony\Bridge\Twig\Tests\Mime\WrappedTemplatedEmailTest.php.
//!
//! The templates (`tests/fixtures/mime/templates`, copies of upstream's
//! `Tests/Fixtures/templates/email`) are compiled ahead of time
//! (build.rs); the images of the `@assets` namespace are read from
//! upstream's `Tests/Fixtures/assets`.
//!
//! Upstream: symfony/twig-bridge Tests/Mime/WrappedTemplatedEmailTest.php

#![expect(
    clippy::disallowed_types,
    reason = "twig's Environment takes its loaders as Rc"
)]

use std::rc::Rc;
use std::sync::{Arc, Mutex};

use symfony_mime::part::{Body, DataPart};
use symfony_mime::{AnyMessage, BodyRendererInterface, Email};
use symfony_twig_bridge::mime::{
    BodyRenderer, EnvironmentFn, TemplatedEmail, TemplatedEmailExt, WrappedTemplatedEmail,
};
use twig::Environment;
use twig::loader::{ArrayLoader, CompiledLoader, FilesystemLoader};

use crate::engine;

const TEMPLATES: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/mime/templates/"
);
const ASSETS: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../upstream/symfony/twig-bridge/Tests/Fixtures/assets"
);

/// `$email->toString()`.
fn to_string(email: &Email) -> String {
    String::from_utf8(email.to_string().unwrap()).unwrap()
}

/// `str_replace("\n", "\r\n", $part)`.
fn crlf(part: &str) -> String {
    part.replace('\n', "\r\n")
}

#[test]
fn testEmailImage() {
    let email = build_email("email/image.html.twig");
    let Some(Body::String(html)) = email.get_html_body() else {
        panic!("an HTML body")
    };
    let html = String::from_utf8(html.clone()).unwrap();
    let body = to_string(&email);

    let inline_parts: Vec<DataPart> = email
        .get_attachments()
        .into_iter()
        .filter(DataPart::has_content_id)
        .collect();
    assert_eq!(3, inline_parts.len());

    let content_id1 = inline_parts[0].get_content_id().unwrap();
    let content_id2 = inline_parts[1].get_content_id().unwrap();
    let content_id3 = inline_parts[2].get_content_id().unwrap();

    assert!(html.contains(&format!("cid:{content_id1}")));
    assert!(html.contains(&format!("cid:{content_id2}")));
    assert!(html.contains(&format!("cid:{content_id3}")));

    let part1 = crlf(&format!(
        "Content-ID: <{content_id1}>\nContent-Type: image/png; name=logo1.png\nContent-Transfer-Encoding: base64\nContent-Disposition: inline; name=logo1.png; filename=logo1.png\n\n"
    ));
    let part2 = crlf(&format!(
        "Content-ID: <{content_id2}>\nContent-Type: image/png; name=image.png\nContent-Transfer-Encoding: base64\nContent-Disposition: inline; name=image.png; filename=image.png\n\n"
    ));
    let part3 = crlf(&format!(
        "Content-ID: <{content_id3}>\nContent-Type: image/png; name=\"dir/custom.png\"\nContent-Transfer-Encoding: base64\nContent-Disposition: inline; name=\"dir/custom.png\";\n filename=\"dir/custom.png\"\n\n"
    ));

    assert!(body.contains(&part1), "{body}");
    assert!(body.contains(&part2), "{body}");
    assert!(body.contains(&part3), "{body}");
}

#[test]
fn testEmailAttach() {
    let email = build_email("email/attach.html.twig");
    let body = to_string(&email);

    let part1 = crlf(
        "Content-Type: image/png; name=logo1.png\nContent-Transfer-Encoding: base64\nContent-Disposition: attachment; name=logo1.png; filename=logo1.png\n\n",
    );
    let part2 = crlf(
        "Content-Type: image/png; name=image.png\nContent-Transfer-Encoding: base64\nContent-Disposition: attachment; name=image.png; filename=image.png\n\n",
    );

    assert!(body.contains(&part1), "{body}");
    assert!(body.contains(&part2), "{body}");
}

/// `buildEmail()`.
fn build_email(template: &str) -> Email {
    let mut email = TemplatedEmail::create(None, None);
    email.from(["a.hofbauer@fify.at"]).unwrap();
    email.html_template(Some(template)).unwrap();

    let twig = EnvironmentFn::new(|| {
        let loader = FilesystemLoader::new([TEMPLATES], None)?;
        loader.add_path(ASSETS, "assets")?;
        let environment = Environment::new(Vec::new())?;
        engine::set_loader(
            &environment,
            Rc::new(CompiledLoader::new(
                Rc::new(loader),
                super::generated::files::TEMPLATES.iter().copied(),
            )),
        );
        Ok(environment)
    });
    let renderer = BodyRenderer::new(
        twig,
        php2rs_compatibility_tools::value::PhpArray::new(),
        None,
        None,
    );
    let mut message = AnyMessage::from(email);
    renderer.render(&mut message).unwrap();
    let AnyMessage::Email(email) = message else {
        unreachable!("an e-mail stays an e-mail")
    };
    *email
}

/// `new WrappedTemplatedEmail(new Environment(new ArrayLoader()), $message)`.
fn wrapped(message: Email) -> WrappedTemplatedEmail {
    let twig = EnvironmentFn::new(|| {
        let environment = Environment::new(Vec::new())?;
        engine::set_loader(
            &environment,
            Rc::new(CompiledLoader::new(Rc::new(ArrayLoader::default()), [])),
        );
        Ok(environment)
    });
    WrappedTemplatedEmail::new(twig, Arc::new(Mutex::new(message)))
}

#[test]
fn testGetReturnPathWhenNull() {
    let message = TemplatedEmail::create(None, None);
    let email = wrapped(message);

    assert_eq!("", email.get_return_path().unwrap());
}

#[test]
fn testGetReturnPathWhenSet() {
    let mut message = TemplatedEmail::create(None, None);
    message.return_path("test@example.com").unwrap();
    let email = wrapped(message);

    assert_eq!("test@example.com", email.get_return_path().unwrap());
}
