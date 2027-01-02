//! EmailTest.php at symfony/mime v8.2.3. `assertSame()` of addresses and
//! parts compares values. The serialization tests use
//! `php2rs_rustfony_mime::serialization`; the testSymfony... tests need
//! symfony/serializer and are in the serializer crate
//! (`crates/serializer/tests/mime_component/email_test.rs`). The `...ToStringGadget` class does not exist in
//! Rust: it reads as an object of an unknown class, and no `__toString()`
//! can run.
//!
//! Upstream: symfony/mime Tests/EmailTest.php

use std::time::{Duration, Instant};

use php2rs_compatibility_tools::regex::Pcre;
use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_mime::address::AddressArg;
use php2rs_rustfony_mime::header::{Header, MailboxListHeader};
use php2rs_rustfony_mime::part::{Body, DataPart, File, MultipartPart, Part, TextPart};
use php2rs_rustfony_mime::serialization::{
    serialize_message, serialize_message_data, serialize_payload, unserialize_message,
};
use php2rs_rustfony_mime::stream::Stream;
use php2rs_rustfony_mime::test::constraint::{Constraint, EmailHeaderSame, Error};
use php2rs_rustfony_mime::{Address, AddressListEntry, AnyMessage, Class, Email, Group};
use rstest::rstest;

use crate::common::{assert_matches_format, fixture, fixtures, gadget, pipe, std_class};

fn path(name: &str) -> String {
    String::from_utf8(fixture(name)).unwrap()
}

/// `fopen($name, 'r')`.
fn fopen(name: &str) -> Stream {
    Stream::seekable(std::fs::File::open(path(name)).unwrap())
}

#[expect(
    clippy::unnecessary_wraps,
    reason = "a string body for text() and html()"
)]
fn s(value: &str) -> Option<Body> {
    Some(value.into())
}

/// `(new Email())->from('me@example.com')->to('you@example.com')`.
fn email() -> Email {
    let mut e = Email::default();
    e.from(["me@example.com"])
        .unwrap()
        .to(["you@example.com"])
        .unwrap();
    e
}

fn data(body: impl Into<Body>, name: Option<&str>) -> DataPart {
    DataPart::new(body, name.map(str::as_bytes), None, None).unwrap()
}

fn inline(mut part: DataPart) -> DataPart {
    part.as_inline();
    part
}

fn text_part(body: &str) -> Part {
    TextPart::new(body, Some("utf-8"), "plain", None)
        .unwrap()
        .into()
}

fn html_part(body: &str) -> Part {
    TextPart::new(body, Some("utf-8"), "html", None)
        .unwrap()
        .into()
}

fn mixed(parts: Vec<Part>) -> Part {
    MultipartPart::mixed(parts).into()
}

fn alternative(parts: Vec<Part>) -> Part {
    MultipartPart::alternative(parts).into()
}

/// `$part->getParts()` of a multipart part.
fn parts(part: &Part) -> Vec<Part> {
    match part {
        Part::Multipart(m) => m.get_parts().unwrap(),
        other => panic!("not a multipart part: {}", other.class()),
    }
}

/// `$part->getBody()` of a text part.
fn text_body(part: &Part) -> Vec<u8> {
    match part {
        Part::Text(p) => p.get_body().unwrap(),
        Part::Data(p) => p.get_body().unwrap(),
        other => panic!("not a text part: {}", other.class()),
    }
}

fn data_part(part: &Part) -> &DataPart {
    match part {
        Part::Data(p) => p,
        other => panic!("not a data part: {}", other.class()),
    }
}

const RELATED: &str = "Symfony\\Component\\Mime\\Part\\Multipart\\RelatedPart";
const MIXED: &str = "Symfony\\Component\\Mime\\Part\\Multipart\\MixedPart";
const ALTERNATIVE: &str = "Symfony\\Component\\Mime\\Part\\Multipart\\AlternativePart";

/// `generateSomeParts()`: text, html, filePart, file, imagePart, image.
struct SomeParts {
    text: Part,
    html: Part,
    file_part: DataPart,
    file: Stream,
    image_part: DataPart,
    image: Stream,
}

fn generate_some_parts() -> SomeParts {
    let file = fopen("mimetypes/test");
    let image = fopen("mimetypes/test.gif");
    SomeParts {
        text: text_part("text content"),
        html: html_part("html content"),
        file_part: data(file.clone(), None),
        file,
        image_part: data(image.clone(), Some("test.gif")),
        image,
    }
}

#[test]
fn testSubject() {
    let mut e = Email::default();
    e.subject("Subject").unwrap();
    assert_eq!(Some(b"Subject".to_vec()), e.get_subject());
}

#[test]
fn testDate() {
    let mut e = Email::default();
    let d = php2rs_compatibility_tools::date::DateTimeImmutable::now();
    e.date(d.clone()).unwrap();
    assert_eq!(Some(d), e.get_date());
}

#[test]
fn testReturnPath() {
    let mut e = Email::default();
    e.return_path("fabien@symfony.com").unwrap();
    assert_eq!(
        Some(Address::new("fabien@symfony.com", "").unwrap()),
        e.get_return_path()
    );
}

#[test]
fn testSender() {
    let mut e = Email::default();
    e.sender("fabien@symfony.com").unwrap();
    assert_eq!(
        Some(Address::new("fabien@symfony.com", "").unwrap()),
        e.get_sender()
    );

    let fabien = Address::new("fabien@symfony.com", "").unwrap();
    e.sender(fabien.clone()).unwrap();
    assert_eq!(Some(fabien), e.get_sender());
}

#[test]
fn testFromWithNoAddress() {
    let mut e = Email::default();
    let error = e.from(Vec::<AddressArg>::new()).unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Mime\\Exception\\LogicException"));
}

type Set = fn(&mut Email, Vec<AddressArg>) -> php2rs_rustfony_mime::Result<&mut Email>;
type Get = fn(&Email) -> Vec<Address>;

/// The body of testFrom, testReplyTo, testTo, testCc and testBcc.
fn check_list(set: Set, add: Set, get: Get) {
    let mut e = Email::default();
    let helene = Address::new("helene@symfony.com", "").unwrap();
    let thomas = Address::new("thomas@symfony.com", "Thomas").unwrap();
    let caramel = Address::new("caramel@symfony.com", "").unwrap();
    let fabien = Address::new("fabien@symfony.com", "").unwrap();
    let lucas = Address::new("lucas@symfony.com", "").unwrap();

    set(
        &mut e,
        vec![
            "fabien@symfony.com".into(),
            helene.clone().into(),
            thomas.clone().into(),
        ],
    )
    .unwrap();
    let v = get(&e);
    assert_eq!(3, v.len());
    assert_eq!(fabien, v[0]);
    assert_eq!(helene, v[1]);
    assert_eq!(thomas, v[2]);

    add(
        &mut e,
        vec!["lucas@symfony.com".into(), caramel.clone().into()],
    )
    .unwrap();
    let v = get(&e);
    assert_eq!(5, v.len());
    assert_eq!(fabien, v[0]);
    assert_eq!(helene, v[1]);
    assert_eq!(thomas, v[2]);
    assert_eq!(lucas, v[3]);
    assert_eq!(caramel, v[4]);

    let mut e = Email::default();
    add(
        &mut e,
        vec!["lucas@symfony.com".into(), caramel.clone().into()],
    )
    .unwrap();
    assert_eq!(2, get(&e).len());

    let mut e = Email::default();
    set(&mut e, vec!["lucas@symfony.com".into()]).unwrap();
    set(&mut e, vec![caramel.clone().into()]).unwrap();
    assert_eq!(vec![caramel], get(&e));
}

#[test]
fn testFrom() {
    check_list(Email::from, Email::add_from, Email::get_from);
}

#[test]
fn testReplyTo() {
    check_list(Email::reply_to, Email::add_reply_to, Email::get_reply_to);
}

/// `$e->getHeaders()->get('To')`.
fn to_header(e: &Email) -> &MailboxListHeader {
    match e.get_headers().get("To") {
        Some(Header::MailboxList(header)) => header,
        _ => panic!("no To header"),
    }
}

#[test]
fn testToWithAnEmptyGroup() {
    let group = Group::empty("undisclosed-recipients").unwrap();
    let mut e = Email::default();
    e.from(["fabien@symfony.com"])
        .unwrap()
        .bcc(["helene@symfony.com"])
        .unwrap()
        .text(s("content"), "utf-8")
        .unwrap();
    e.get_headers_mut()
        .add_mailbox_list_header("To", [group.clone()])
        .unwrap();

    assert_eq!(Vec::<Address>::new(), e.get_to());
    assert_eq!(
        [AddressListEntry::from(group)],
        to_header(&e).get_address_list()
    );
    assert_eq!(
        b"To: undisclosed-recipients:;".to_vec(),
        to_header(&e).to_string().unwrap()
    );

    e.ensure_validity().unwrap();
}

#[test]
fn testGetToFlattensTheGroups() {
    let chair = Address::new("chair@symfony.com", "").unwrap();
    let observer = Address::new("observer@symfony.com", "").unwrap();
    let mut e = Email::default();
    e.from(["fabien@symfony.com"]).unwrap();
    e.get_headers_mut()
        .add_mailbox_list_header(
            "To",
            [
                AddressListEntry::from(Group::new("Board", [chair.clone()]).unwrap()),
                observer.clone().into(),
            ],
        )
        .unwrap();

    assert_eq!(vec![chair, observer], e.get_to());
    assert_eq!(
        b"To: Board: chair@symfony.com;, observer@symfony.com".to_vec(),
        to_header(&e).to_string().unwrap()
    );
}

#[test]
fn testTo() {
    check_list(Email::to, Email::add_to, Email::get_to);
}

#[test]
fn testCc() {
    check_list(Email::cc, Email::add_cc, Email::get_cc);
}

#[test]
fn testBcc() {
    check_list(Email::bcc, Email::add_bcc, Email::get_bcc);
}

#[test]
fn testPriority() {
    let mut e = Email::default();
    assert_eq!(3, e.get_priority());

    e.priority(1).unwrap();
    assert_eq!(1, e.get_priority());
    e.priority(10).unwrap();
    assert_eq!(5, e.get_priority());
    e.priority(-10).unwrap();
    assert_eq!(1, e.get_priority());
}

#[test]
fn testGenerateBodyThrowsWhenEmptyBody() {
    let error = Email::default().get_body().unwrap_err();
    assert!(error.is_a("LogicException"));
}

#[test]
fn testGetBody() {
    let mut e = Email::default();
    let text = text_part("text content");
    e.set_body(Some(text.clone()));
    assert_eq!(text, e.get_body().unwrap());
}

#[test]
fn testGenerateBodyWithTextOnly() {
    let text = text_part("text content");
    let mut e = email();
    e.text(s("text content"), "utf-8").unwrap();
    assert_eq!(text, e.get_body().unwrap());
    assert_eq!(Some(&Body::from("text content")), e.get_text_body());
}

#[test]
fn testGenerateBodyWithHtmlOnly() {
    let html = html_part("html content");
    let mut e = email();
    e.html(s("html content"), "utf-8").unwrap();
    assert_eq!(html, e.get_body().unwrap());
    assert_eq!(Some(&Body::from("html content")), e.get_html_body());
}

#[test]
fn testGenerateBodyWithTextAndHtml() {
    let text = text_part("text content");
    let html = html_part("html content");
    let mut e = email();
    e.html(s("html content"), "utf-8").unwrap();
    e.text(s("text content"), "utf-8").unwrap();
    assert_eq!(alternative(vec![text, html]), e.get_body().unwrap());
}

#[test]
fn testGenerateBodyWithTextAndHtmlNotUtf8() {
    let mut e = email();
    e.html(s("html content"), "iso-8859-1").unwrap();
    e.text(s("text content"), "iso-8859-1").unwrap();
    assert_eq!(Some("iso-8859-1"), e.get_text_charset());
    assert_eq!(Some("iso-8859-1"), e.get_html_charset());
    assert_eq!(
        alternative(vec![
            TextPart::new("text content", Some("iso-8859-1"), "plain", None)
                .unwrap()
                .into(),
            TextPart::new("html content", Some("iso-8859-1"), "html", None)
                .unwrap()
                .into(),
        ]),
        e.get_body().unwrap()
    );
}

#[test]
fn testGenerateBodyWithTextContentAndAttachedFile() {
    let p = generate_some_parts();
    let mut e = email();
    e.add_part(data(p.file.clone(), None));
    e.text(s("text content"), "utf-8").unwrap();
    assert_eq!(
        mixed(vec![p.text, p.file_part.into()]),
        e.get_body().unwrap()
    );
}

#[test]
fn testGenerateBodyWithHtmlContentAndAttachedFile() {
    let p = generate_some_parts();
    let mut e = email();
    e.add_part(data(p.file.clone(), None));
    e.html(s("html content"), "utf-8").unwrap();
    assert_eq!(
        mixed(vec![p.html, p.file_part.into()]),
        e.get_body().unwrap()
    );
}

#[test]
fn testGenerateBodyWithHtmlContentAndInlineImageNotreferenced() {
    let p = generate_some_parts();
    let image = fopen("mimetypes/test.gif");
    let image_part = inline(data(image.clone(), None));
    let mut e = email();
    e.add_part(inline(data(image, None)));
    e.html(s("html content"), "utf-8").unwrap();
    assert_eq!(
        mixed(vec![p.html, image_part.into()]),
        e.get_body().unwrap()
    );
}

#[test]
fn testGenerateBodyWithAttachedFileOnly() {
    let p = generate_some_parts();
    let mut e = email();
    e.add_part(data(p.file.clone(), None));
    assert_eq!(mixed(vec![p.file_part.into()]), e.get_body().unwrap());
}

#[test]
fn testGenerateBodyWithInlineImageOnly() {
    let image = fopen("mimetypes/test.gif");
    let image_part = inline(data(image.clone(), None));
    let mut e = email();
    e.add_part(inline(data(image, None)));
    assert_eq!(mixed(vec![image_part.into()]), e.get_body().unwrap());
}

#[test]
fn testGenerateBodyWithEmbeddedImageOnly() {
    let image = fopen("mimetypes/test.gif");
    let mut image_part = data(image.clone(), None);
    let mut e = email();
    e.add_part(inline(data(image, None)));
    image_part.as_inline();
    assert_eq!(mixed(vec![image_part.into()]), e.get_body().unwrap());
}

#[test]
fn testGenerateBodyWithTextAndHtmlContentAndAttachedFile() {
    let p = generate_some_parts();
    let mut e = email();
    e.html(s("html content"), "utf-8").unwrap();
    e.text(s("text content"), "utf-8").unwrap();
    e.add_part(data(p.file.clone(), None));
    assert_eq!(
        mixed(vec![alternative(vec![p.text, p.html]), p.file_part.into()]),
        e.get_body().unwrap()
    );
}

#[test]
fn testGenerateBodyWithTextAndHtmlAndAttachedFileAndAttachedImageNotReferenced() {
    let p = generate_some_parts();
    let mut e = email();
    e.html(s("html content"), "utf-8").unwrap();
    e.text(s("text content"), "utf-8").unwrap();
    e.add_part(data(p.file.clone(), None));
    e.add_part(data(p.image.clone(), Some("test.gif")));
    assert_eq!(
        mixed(vec![
            alternative(vec![p.text, p.html]),
            p.file_part.into(),
            p.image_part.into(),
        ]),
        e.get_body().unwrap()
    );
}

#[test]
fn testGenerateBodyWithTextAndAttachedFileAndAttachedImageNotReferenced() {
    let p = generate_some_parts();
    let mut e = email();
    e.text(s("text content"), "utf-8").unwrap();
    e.add_part(data(p.file.clone(), None));
    e.add_part(data(p.image.clone(), Some("test.gif")));
    assert_eq!(
        mixed(vec![p.text, p.file_part.into(), p.image_part.into()]),
        e.get_body().unwrap()
    );
}

#[test]
fn testGenerateBodyWithTextAndHtmlAndAttachedFileAndAttachedImageNotReferencedViaCid() {
    let p = generate_some_parts();
    let mut e = email();
    let content = "html content <img src=\"test.gif\">";
    e.html(s(content), "utf-8").unwrap();
    e.text(s("text content"), "utf-8").unwrap();
    e.add_part(data(p.file.clone(), None));
    e.add_part(data(p.image.clone(), Some("test.gif")));
    let fullhtml = html_part(content);
    assert_eq!(
        mixed(vec![
            alternative(vec![p.text, fullhtml]),
            p.file_part.into(),
            p.image_part.into(),
        ]),
        e.get_body().unwrap()
    );
}

#[test]
fn testGenerateBodyWithTextAndHtmlAndAttachedFileAndAttachedImageReferencedViaCid() {
    let p = generate_some_parts();
    let mut e = email();
    e.html(s("html content <img src=\"cid:test.gif\">"), "utf-8")
        .unwrap();
    e.text(s("text content"), "utf-8").unwrap();
    e.add_part(data(p.file.clone(), None));
    e.add_part(data(p.image.clone(), Some("test.gif")));
    let body = e.get_body().unwrap();
    assert_eq!(MIXED, body.class());
    let related = parts(&body);
    assert_eq!(2, related.len());
    assert_eq!(RELATED, related[0].class());
    assert_eq!(Part::from(p.file_part), related[1]);
    let parts = parts(&related[0]);
    assert_eq!(2, parts.len());
    assert_eq!(ALTERNATIVE, parts[0].class());
    let generated_html = &self::parts(&parts[0])[1];
    let cid = format!("cid:{}", data_part(&parts[1]).get_content_id().unwrap());
    let html = String::from_utf8(text_body(generated_html)).unwrap();
    assert!(html.contains(&cid), "{html}");
}

#[test]
fn testGenerateBodyWithTextAndHtmlAndAttachedFileAndAttachedImageReferencedViaCidAndContentId() {
    let p = generate_some_parts();
    let mut e = email();
    e.text(s("text content"), "utf-8").unwrap();
    e.add_part(data(p.file.clone(), None));
    let img = data(p.image.clone(), Some("test.gif"));
    let content = format!(
        "html content <img src=\"cid:{}\">",
        img.get_content_id().unwrap()
    );
    e.add_part(img);
    e.html(s(&content), "utf-8").unwrap();
    let body = e.get_body().unwrap();
    assert_eq!(MIXED, body.class());
    let related = parts(&body);
    assert_eq!(2, related.len());
    assert_eq!(RELATED, related[0].class());
    assert_eq!(Part::from(p.file_part), related[1]);
    let parts = parts(&related[0]);
    assert_eq!(2, parts.len());
    assert_eq!(ALTERNATIVE, parts[0].class());
}

#[test]
fn testGenerateBodyWithHtmlAndInlinedImageTwiceReferencedViaCid() {
    // inline image (twice) referenced in the HTML content
    let content = "html content <img src=\"cid:test.gif\">";
    let r = Stream::memory(content);
    r.rewind().unwrap();

    let mut e = email();
    e.html(Some(r.into()), "utf-8").unwrap();
    // embedding the same image twice results in one image only in the email
    let image = fopen("mimetypes/test.gif");
    e.add_part(inline(data(image.clone(), Some("test.gif"))));
    e.add_part(inline(data(image.clone(), Some("test.gif"))));
    let body = e.get_body().unwrap();
    assert_eq!(RELATED, body.class());
    // 2 parts only, not 3 (text + embedded image once)
    let p = parts(&body);
    assert_eq!(2, p.len());
    assert_matches_format(
        "html content <img src=3D\"cid:%s@symfony\">",
        &String::from_utf8(p[0].body_to_string().unwrap()).unwrap(),
    );

    let mut e = email();
    e.html(s("<div background=\"cid:test.gif\"></div>"), "utf-8")
        .unwrap();
    e.add_part(inline(data(image, Some("test.gif"))));
    let body = e.get_body().unwrap();
    assert_eq!(RELATED, body.class());
    let p = parts(&body);
    assert_eq!(2, p.len());
    assert_matches_format(
        "<div background=3D\"cid:%s@symfony\"></div>",
        &String::from_utf8(p[0].body_to_string().unwrap()).unwrap(),
    );
}

#[test]
fn testInlinedPartReferencedViaCidPreservesFilename() {
    let image = fopen("mimetypes/test.gif");
    let mut e = email();
    e.html(s("html content <img src=\"cid:logo-image.gif\">"), "utf-8")
        .unwrap();
    e.add_part(inline(data(image, Some("logo-image.gif"))));

    let body = e.get_body().unwrap();
    assert_eq!(RELATED, body.class());
    let parts = parts(&body);
    let inline_part = data_part(&parts[1]);

    assert_eq!(Some(&b"logo-image.gif"[..]), inline_part.get_name());
    let headers = String::from_utf8(
        inline_part
            .get_prepared_headers()
            .unwrap()
            .to_string()
            .unwrap(),
    )
    .unwrap();
    assert!(headers.contains("name=logo-image.gif"), "{headers}");
    let by_cid = format!("name={}", inline_part.get_content_id().unwrap());
    assert!(!headers.contains(&by_cid), "{headers}");
}

fn gif(name: &str) -> DataPart {
    inline(data(fopen("mimetypes/test.gif"), Some(name)))
}

#[test]
fn testGenerateBodyWithInlinedImagesWhoseCidNamesArePrefixesOfEachOther() {
    // "logo" is a strict prefix of "logo_2", the shorter one is added first
    let mut e = email();
    e.html(
        s("html content <img src=\"cid:logo\"> <img src=\"cid:logo_2\">"),
        "utf-8",
    )
    .unwrap();
    e.add_part(gif("logo"));
    e.add_part(gif("logo_2"));
    assert_inlined_images_are_referenced_via_their_content_id(&e, 2);

    // same pair, the longer one is added first
    let mut e = email();
    e.html(
        s("html content <img src=\"cid:logo\"> <img src=\"cid:logo_2\">"),
        "utf-8",
    )
    .unwrap();
    e.add_part(gif("logo_2"));
    e.add_part(gif("logo"));
    assert_inlined_images_are_referenced_via_their_content_id(&e, 2);
}

#[test]
fn testGenerateBodyWithInlinedImagesWhoseCidNamesAreNested() {
    let mut e = email();
    e.html(
        s("html content <img src=\"cid:logo\"> <img src=\"cid:logo_2\"> <img src=\"cid:logo_2_3\">"),
        "utf-8",
    )
    .unwrap();
    e.add_part(gif("logo"));
    e.add_part(gif("logo_2"));
    e.add_part(gif("logo_2_3"));
    assert_inlined_images_are_referenced_via_their_content_id(&e, 3);
}

#[test]
fn testGenerateBodyWithInlinedImagesWhoseCidNamesDoNotCollide() {
    let mut e = email();
    e.html(
        s("html content <img src=\"cid:one.gif\"> <img src=\"cid:two.gif\">"),
        "utf-8",
    )
    .unwrap();
    e.add_part(gif("one.gif"));
    e.add_part(gif("two.gif"));
    assert_inlined_images_are_referenced_via_their_content_id(&e, 2);
}

#[test]
fn testGenerateBodyWithInlinedImageReferencedByAContentIdPrefixedByAnotherName() {
    let mut e = email();
    e.html(
        s("html content <img src=\"cid:logo\"> <img src=\"cid:logo@example.com\">"),
        "utf-8",
    )
    .unwrap();
    e.add_part(gif("logo"));
    let mut by_id = data(fopen("mimetypes/test.gif"), None);
    by_id
        .set_content_id("logo@example.com")
        .unwrap()
        .as_inline();
    e.add_part(by_id);
    assert_inlined_images_are_referenced_via_their_content_id(&e, 2);
}

/// `preg_match_all('/cid:([^"\s>]++)/', $html)`: the ids.
fn cid_references(html: &[u8]) -> Vec<Vec<u8>> {
    let mut ids = Vec::new();
    let mut i = 0;
    while let Some(at) = html[i..].windows(4).position(|w| w == b"cid:") {
        let start = i + at + 4;
        let len = html[start..]
            .iter()
            .position(|&b| b == b'"' || b == b'>' || b.is_ascii_whitespace() || b == 0x0b)
            .unwrap_or(html.len() - start);
        if len > 0 {
            ids.push(html[start..start + len].to_vec());
        }
        i = start + len;
    }
    ids
}

fn assert_inlined_images_are_referenced_via_their_content_id(e: &Email, expected_images: usize) {
    let body = e.get_body().unwrap();
    assert_eq!(RELATED, body.class());
    let mut parts = parts(&body);
    let html_part = parts.remove(0);
    assert_eq!(expected_images, parts.len());

    let content_ids: Vec<Vec<u8>> = parts
        .iter()
        .map(|p| data_part(p).get_content_id().unwrap().into_bytes())
        .collect();
    let matches = cid_references(&text_body(&html_part));
    assert_eq!(expected_images, matches.len());
    for content_id in &matches {
        assert!(
            content_ids.contains(content_id),
            "\"cid:{}\" does not reference any related part.",
            String::from_utf8_lossy(content_id)
        );
    }
    let mut unique = matches;
    unique.sort();
    unique.dedup();
    assert_eq!(
        expected_images,
        unique.len(),
        "Several references point to the same related part."
    );
}

#[test]
fn testAttachments() {
    // inline part
    let name = path("mimetypes/test");
    let contents = std::fs::read(&name).unwrap();
    let file = fopen("mimetypes/test");
    let att = data(file.clone(), Some("test"));
    let inline_part = inline(data(contents.clone(), Some("test")));
    let mut e = Email::default();
    e.add_part(data(file, Some("test")));
    e.add_part(inline(data(contents, Some("test"))));
    assert_eq!(vec![att, inline_part], e.get_attachments());

    // inline part from path
    let att = DataPart::from_path(&name, Some(b"test"), None).unwrap();
    let inline_part = inline(DataPart::from_path(&name, Some(b"test"), None).unwrap());
    let mut e = Email::default();
    e.add_part(data(File::new(&name, None), None));
    e.add_part(inline(data(File::new(&name, None), None)));
    let attachments = e.get_attachments();
    assert_eq!(
        vec![
            att.body_to_string().unwrap(),
            inline_part.body_to_string().unwrap()
        ],
        attachments
            .iter()
            .map(|a| a.body_to_string().unwrap())
            .collect::<Vec<_>>()
    );
    assert_eq!(
        vec![
            att.get_prepared_headers().unwrap(),
            inline_part.get_prepared_headers().unwrap()
        ],
        attachments
            .iter()
            .map(|a| a.get_prepared_headers().unwrap())
            .collect::<Vec<_>>()
    );
}

#[test]
fn testHtmlBodyAcceptedTypes() {
    let mut email = Email::default();

    email.html(s("foo"), "utf-8").unwrap();
    assert_eq!(Some(&Body::from("foo")), email.get_html_body());

    email.html(None, "utf-8").unwrap();
    assert_eq!(None, email.get_html_body());

    let contents = std::fs::read(path("mimetypes/test")).unwrap();
    email.html(Some(contents.clone().into()), "utf-8").unwrap();
    assert_eq!(Some(&Body::from(contents)), email.get_html_body());
}

#[test]
fn testTextBodyAcceptedTypes() {
    let mut email = Email::default();

    email.text(s("foo"), "utf-8").unwrap();
    assert_eq!(Some(&Body::from("foo")), email.get_text_body());

    email.text(None, "utf-8").unwrap();
    assert_eq!(None, email.get_text_body());

    let contents = std::fs::read(path("mimetypes/test")).unwrap();
    email.text(Some(contents.clone().into()), "utf-8").unwrap();
    assert_eq!(Some(&Body::from(contents)), email.get_text_body());
}

#[test]
fn testBodyCache() {
    let mut email = Email::default();
    email.from(["fabien@symfony.com"]).unwrap();
    email.to(["fabien@symfony.com"]).unwrap();
    email.text(s("foo"), "utf-8").unwrap();
    let body1 = email.get_body().unwrap();
    let body2 = email.get_body().unwrap();
    // the same object: the cached body is given back
    assert_eq!(Some(&body1), email.get_cached_body().as_ref());
    assert_eq!(
        body1, body2,
        "The two bodies must reference the same object, so the body cache ensures that the hash for the DKIM signature is unique."
    );

    let mut email = Email::default();
    email.from(["fabien@symfony.com"]).unwrap();
    email.to(["fabien@symfony.com"]).unwrap();
    email.text(s("foo"), "utf-8").unwrap();
    let body1 = email.get_body().unwrap();
    email.html(s("<b>bar</b>"), "utf-8").unwrap(); // We change a part to reset the body cache.
    assert_eq!(None, email.get_cached_body());
    let body2 = email.get_body().unwrap();
    assert_ne!(
        body1, body2,
        "The two bodies must not reference the same object, so the body cache does not ensure that the hash for the DKIM signature is unique."
    );
}

#[test]
fn testInvalidBodyWithEmptyEmail() {
    let error = Email::default().ensure_validity().unwrap_err();
    assert!(error.is_a("LogicException"));
    assert_eq!(
        "A message must have a text or an HTML part or attachments.",
        error.message()
    );
}

fn valid_email() -> Email {
    let mut email = Email::default();
    email
        .to(["test@example.com"])
        .unwrap()
        .from(["test@example.com"])
        .unwrap();
    email
}

#[test]
fn testBodyWithTextIsValid() {
    let mut email = valid_email();
    email.text(s("foo"), "utf-8").unwrap();
    email.ensure_validity().unwrap();
}

#[test]
fn testBodyWithHtmlIsValid() {
    let mut email = valid_email();
    email.html(s("foo"), "utf-8").unwrap();
    email.ensure_validity().unwrap();
}

#[test]
fn testEmptyBodyWithAttachmentsIsValid() {
    let mut email = valid_email();
    email.add_part(data("foo", None));
    email.ensure_validity().unwrap();
}

#[test]
fn testSetBodyIsValid() {
    let mut email = valid_email();
    email.set_body(Some(text_part("foo")));
    email.ensure_validity().unwrap();
}

#[test]
fn testMissingHeaderDoesNotThrowError() {
    let e = Email::default();
    let email_header_same = EmailHeaderSame::new("foo", "bar");
    match email_header_same.evaluate(&AnyMessage::from(e), "", false) {
        Err(Error::ExpectationFailed(message)) => assert_eq!(
            "Failed asserting that the Email has header \"foo\" with value \"bar\" (value is null).",
            message
        ),
        other => panic!("expected an ExpectationFailedException, got {other:?}"),
    }
}

fn serialized(email: Email) -> Vec<u8> {
    serialize_message(&mut AnyMessage::from(email)).unwrap()
}

fn reread(email: Email) -> Email {
    match unserialize_message(&serialized(email)).unwrap() {
        Some(AnyMessage::Email(email)) => *email,
        other => panic!("not an Email: {other:?}"),
    }
}

fn foo_attachment() -> String {
    format!("{}/foo_attachment.txt", fixtures())
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}

#[test]
fn testAttachmentBodyIsNotPartOfTheSerializationEmailPayloadWhenUsingAttachFromPathMethod() {
    let mut email = Email::new(None, None);
    email
        .attach_from_path(foo_attachment(), None, None)
        .unwrap();

    assert!(!contains(&serialized(email), b"foo_bar_xyz_123"));
}

#[test]
fn testAttachmentBodyIsPartOfTheSerializationEmailPayloadWhenUsingAttachMethod() {
    let mut email = Email::new(None, None);
    let contents = std::fs::read(foo_attachment()).unwrap_or_default();
    email.attach(contents, None, None).unwrap();

    assert!(contains(&serialized(email), b"foo_bar_xyz_123"));
}

#[test]
fn testEmailsWithAttachmentsWhichAreAFileInstanceCanBeUnserialized() {
    let mut email = Email::new(None, None);
    email
        .attach_from_path(foo_attachment(), None, None)
        .unwrap();

    let email = reread(email);

    let attachments = email.get_attachments();

    assert_eq!(1, attachments.len());
    assert!(contains(
        &attachments[0].get_body().unwrap(),
        b"foo_bar_xyz_123"
    ));
}

#[test]
fn testSerialize() {
    let stream = Stream::memory("Text content");

    let mut email = Email::new(None, None);
    email.from(["fabien@symfony.com"]).unwrap();
    email.to(["you@example.com"]).unwrap();
    email.text(Some(stream.clone().into()), "utf-8").unwrap();
    email.html(Some(stream.into()), "utf-8").unwrap();
    let name = format!("{}/mimetypes/test", fixtures());
    let file = Stream::seekable(std::fs::File::open(&name).unwrap());
    email.add_part(DataPart::new(file, Some(b"test"), None, None).unwrap());
    email
        .attach_from_path(&name, Some(b"same_test"), None)
        .unwrap();
    let expected = email.clone();
    let mut message = AnyMessage::from(email);
    let reread = unserialize_message(&serialize_message(&mut message).unwrap())
        .unwrap()
        .unwrap();
    let (AnyMessage::Email(email), AnyMessage::Email(reread)) = (message, reread) else {
        panic!("not an Email");
    };
    assert_eq!(expected.get_headers(), reread.get_headers());
    let normalize = |body: Vec<u8>| {
        let boundary = Pcre::new(b"{boundary=.+\r\n}").unwrap();
        let line = Pcre::new(b"{^\\-\\-.+\r\n}m").unwrap();
        let body = boundary.replace(&body, b"boundary=x").unwrap();
        String::from_utf8(line.replace(&body, b"--x").unwrap()).unwrap()
    };
    let left = normalize(email.get_body().unwrap().to_string().unwrap());
    let right = normalize(reread.get_body().unwrap().to_string().unwrap());
    assert_eq!(left, right);
}

/// `$email->__serialize()` of an e-mail with a text and an HTML body.
fn template() -> php2rs_compatibility_tools::value::PhpArray {
    let mut email = Email::new(None, None);
    email.text(Some("text body".into()), "utf-8").unwrap();
    email.html(Some("html body".into()), "utf-8").unwrap();
    serialize_message_data(&mut email.into()).unwrap()
}

#[test]
fn testUnserializeRejectsObjectInTypedCharsetProperty() {
    // provideTrampolineSlots()
    for (name, slot) in [("textCharset", 1), ("htmlCharset", 3)] {
        let mut data = template();
        data.insert(slot, gadget("EmailTestToStringGadget"));
        let e = unserialize_message(&serialize_payload(Email::CLASS, &data)).unwrap_err();
        assert_eq!(Class::BadMethodCall, e.class(), "{name}");
    }
}

#[test]
fn testUnserializeRejectsNonStringCharset() {
    // provideNonStringCharsets()
    for (name, slot) in [("textCharset", 1), ("htmlCharset", 3)] {
        for (kind, value) in [("int", Value::Int(123)), ("object", std_class())] {
            let mut data = template();
            data.insert(slot, value);
            let e = unserialize_message(&serialize_payload(Email::CLASS, &data)).unwrap_err();
            assert_eq!(Class::BadMethodCall, e.class(), "{name} {kind}");
        }
    }
}

#[test]
fn testInlinedPartWithZeroName() {
    let mut e = email();
    e.html(s("<img src=\"cid:0\">"), "utf-8").unwrap();
    let part = inline(DataPart::new("content", Some(b"0"), Some("image/gif"), None).unwrap());
    e.add_part(part.clone());

    assert_inlined_images_are_referenced_via_their_content_id(&e, 1);
    assert_eq!(Some(&b"0"[..]), part.get_name());
}

/// `$e->html($html)` with `test.gif` embedded once for each name.
fn email_embedding(html: &str, names: &[&str]) -> Email {
    let mut e = email();
    e.html(s(html), "utf-8").unwrap();
    for name in names {
        e.embed(fopen("mimetypes/test.gif"), Some(name.as_bytes()), None)
            .unwrap();
    }
    e
}

/// `$html` where each name is the content ID of its part, from the second.
fn with_content_ids(html: &str, names: &[&str], parts: &[Part]) -> String {
    let references = names.iter().zip(&parts[1..]);
    references.fold(html.to_owned(), |html, (name, part)| {
        let id = data_part(part).get_content_id().unwrap();
        html.replace(&format!("cid:{name}"), &format!("cid:{id}"))
    })
}

/// Upstream lowers `pcre.backtrack_limit`, so that a pattern that
/// backtracks over the white space fails fast; here the time is limited.
#[test]
fn testGenerateBodyWithLongWhiteSpaceAfterATagName() {
    let html = format!(
        "<img{}alt=\"logo: ours\"><img src=\"cid:test.gif\"><div background=\"cid:background.gif\"></div>",
        "\n".repeat(100_000)
    );
    let names = ["test.gif", "background.gif"];
    let e = email_embedding(&html, &names);

    let start = Instant::now();
    let body = e.get_body().unwrap();
    assert!(start.elapsed() < Duration::from_secs(1));

    assert_eq!(RELATED, body.class());
    let related = parts(&body);
    assert_eq!(3, related.len());
    let expected = with_content_ids(&html, &names, &related);
    assert_eq!(expected.as_bytes(), text_body(&related[0]));
}

#[test]
fn testGenerateBodyWithManyUnclosedTags() {
    let html = format!("{}><img src=\"cid:test.gif\">", "<img ".repeat(20_000));
    let e = email_embedding(&html, &["test.gif"]);

    let start = Instant::now();
    let body = e.get_body().unwrap();
    assert!(start.elapsed() < Duration::from_secs(1));

    assert_eq!(RELATED, body.class());
    let related = parts(&body);
    assert_eq!(2, related.len());
    let expected = with_content_ids(&html, &["test.gif"], &related);
    assert_eq!(expected.as_bytes(), text_body(&related[0]));
}

#[rstest]
#[case::double_quotes("<img src=\"cid:test.gif\">")]
#[case::single_quotes("<img src='cid:test.gif'>")]
#[case::no_quotes("<img src=cid:test.gif>")]
#[case::no_quotes_before_a_slash("<img src=cid:test.gif />")]
#[case::upper_case("<IMG SRC=\"cid:test.gif\">")]
#[case::other_attributes("<img alt=\"logo\" src=\"cid:test.gif\" width=\"10\">")]
#[case::white_space("<img\n  alt=\"logo\"\n  src = \"cid:test.gif\"\n>")]
#[case::surrounding_tags("<p>Hello</p><img src=\"cid:test.gif\"><p>Bye</p>")]
#[case::several_references("<img src=\"cid:test.gif\"><br><img src=\"cid:test.gif\">")]
#[case::angle_bracket_after_the_reference("<img src=\"cid:test.gif\" alt=\"a > b\">")]
#[case::angle_bracket_before_the_reference("<img alt=\"a < b\" src=\"cid:test.gif\">")]
fn testGenerateBodyWithHtmlReferencingAnEmbeddedImage(#[case] html: &str) {
    let body = email_embedding(html, &["test.gif"]).get_body().unwrap();

    assert_eq!(RELATED, body.class());
    let related = parts(&body);
    assert_eq!(2, related.len());
    let expected = with_content_ids(html, &["test.gif"], &related);
    assert_eq!(expected.as_bytes(), text_body(&related[0]));
}

#[rstest]
#[case::no_cid("<img src=\"test.gif\">")]
#[case::other_attribute("<img alt=\"cid:test.gif\" src=\"logo.gif\">")]
#[case::other_tag("<a href=\"cid:test.gif\">logo</a>")]
#[case::text("<p>cid:test.gif</p>")]
fn testGenerateBodyWithHtmlNotReferencingAnEmbeddedImage(#[case] html: &str) {
    let body = email_embedding(html, &["test.gif"]).get_body().unwrap();

    assert_eq!(MIXED, body.class());
    let related = parts(&body);
    assert_eq!(2, related.len());
    assert_eq!(html.as_bytes(), text_body(&related[0]));
}

#[test]
fn testInlinedImageWithMixedCaseCidSchemes() {
    let mut e = email();
    e.html(
        s("<img src=\"CID:logo\"><div background=Cid:logo></div>"),
        "utf-8",
    )
    .unwrap();
    e.embed("image", Some(b"logo"), Some("image/png")).unwrap();

    let parts = parts(&e.get_body().unwrap());
    let cid = format!("cid:{}", data_part(&parts[1]).get_content_id().unwrap());

    let Part::Text(html) = &parts[0] else {
        panic!("a text part");
    };
    assert_eq!(
        format!("<img src=\"{cid}\"><div background={cid}></div>").into_bytes(),
        html.get_body().unwrap()
    );
}

#[test]
fn testSerializationPreservesRenderedBodiesFromPipes() {
    let mut e = Email::default();
    e.from(["sender@example.org"])
        .unwrap()
        .to(["receiver@example.org"])
        .unwrap()
        .text(Some(pipe("plain\n").into()), "utf-8")
        .unwrap()
        .html(Some(pipe("html\n").into()), "utf-8")
        .unwrap();

    e.to_string().unwrap();
    let queued = unserialize_message(&serialize_message(&mut AnyMessage::from(e)).unwrap())
        .unwrap()
        .unwrap();

    let AnyMessage::Email(queued) = queued else {
        panic!("an email");
    };
    assert_eq!(Some(&Body::from("plain\n")), queued.get_text_body());
    assert_eq!(Some(&Body::from("html\n")), queued.get_html_body());
}
