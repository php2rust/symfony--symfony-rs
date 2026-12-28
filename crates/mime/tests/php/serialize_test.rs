//! `serialize()` and `unserialize()` of the parts and messages against PHP
//! 8.4's answers (`tests/data/serialize.json`, recorded with
//! `scripts/record.sh mime-serialize`): the same objects built here give
//! PHP's bytes, and PHP's bytes read back give what PHP writes again.
//!
//! Upstream: none

use php2rs_compatibility_tools::date::{DateTimeImmutable, DateTimeZone};
use php2rs_compatibility_tools::value::base64;
use php2rs_rustfony_mime::email::PRIORITY_HIGH;
use php2rs_rustfony_mime::header::Headers;
use php2rs_rustfony_mime::part::multipart::FormValue;
use php2rs_rustfony_mime::part::{
    DataPart, File, MessagePart, MultipartPart, Part, SMimePart, TextPart,
};
use php2rs_rustfony_mime::raw_message::RawMessage;
use php2rs_rustfony_mime::serialization::{
    serialize_message, serialize_part, unserialize_message, unserialize_part,
};
use php2rs_rustfony_mime::stream::Stream;
use php2rs_rustfony_mime::{Address, AnyMessage, Email, Message};

#[expect(clippy::large_enum_variant, reason = "a test value, built once")]
enum Case {
    Part(Part),
    Message(AnyMessage),
}

fn date() -> DateTimeImmutable {
    let zone = DateTimeZone::new("Europe/Paris").unwrap();
    DateTimeImmutable::new("2026-12-14 10:20:30.123456", Some(&zone)).unwrap()
}

fn text(body: &str) -> TextPart {
    TextPart::plain(body).unwrap()
}

fn data(body: &str, name: &str, content_type: Option<&str>) -> DataPart {
    DataPart::new(body, Some(name.as_bytes()), content_type, None).unwrap()
}

#[expect(clippy::too_many_lines, reason = "one arm per recorded case")]
fn case(name: &str) -> Case {
    match name {
        "text_part" => {
            let mut p = text("content");
            p.get_headers_mut().add_text_header("X-Foo", "bar").unwrap();
            Case::Part(p.into())
        }
        "text_part_html" => {
            let mut p = TextPart::new(
                b"caf\xe9".as_slice(),
                Some("iso-8859-1"),
                "html",
                Some("8bit"),
            )
            .unwrap();
            p.set_disposition("inline");
            p.set_name("page.html");
            Case::Part(p.into())
        }
        "text_part_stream" => Case::Part(
            TextPart::plain(Stream::memory("streamed\r\nbody"))
                .unwrap()
                .into(),
        ),
        "text_part_file" => Case::Part(
            TextPart::plain(File::new("attachments/notes.txt", None))
                .unwrap()
                .into(),
        ),
        "data_part" => Case::Part(data("Some Text file", "test.txt", Some("text/plain")).into()),
        "data_part_inline" => {
            let mut p = data("<svg/>", "logo.svg", Some("image/svg+xml"));
            p.set_content_id("logo@example.com").unwrap();
            p.as_inline();
            Case::Part(p.into())
        }
        "data_part_file" => Case::Part(
            DataPart::new(File::new("attachments/report.pdf", None), None, None, None)
                .unwrap()
                .into(),
        ),
        "data_part_file_named" => Case::Part(
            DataPart::new(
                File::new("attachments/report.pdf", Some(b"Q4.pdf")),
                Some(b"Rapport.pdf"),
                None,
                None,
            )
            .unwrap()
            .into(),
        ),
        "message_part" => {
            let mut headers = Headers::default();
            headers
                .add_mailbox_list_header("From", ["fabien@symfony.com"])
                .unwrap()
                .add_text_header("Subject", "Hello")
                .unwrap();
            let m = Message::new(Some(headers), Some(text("inner").into()));
            Case::Part(MessagePart::new(m).unwrap().into())
        }
        "mixed" => Case::Part(
            MultipartPart::mixed([text("text").into(), data("data", "data.bin", None).into()])
                .into(),
        ),
        "alternative" => {
            let html = TextPart::new("<b>html</b>", Some("utf-8"), "html", None).unwrap();
            Case::Part(MultipartPart::alternative([text("text").into(), html.into()]).into())
        }
        "digest" => Case::Part(
            MultipartPart::digest([
                MessagePart::new(RawMessage::new("raw one")).unwrap(),
                MessagePart::new(RawMessage::new("raw two")).unwrap(),
            ])
            .into(),
        ),
        "related" => {
            let mut image = data("GIF89a", "image.gif", Some("image/gif"));
            image
                .get_headers_mut()
                .add_id_header("Content-ID", ["image@example.com"])
                .unwrap();
            let main = TextPart::new(
                "<img src=\"cid:image@example.com\">",
                Some("utf-8"),
                "html",
                None,
            )
            .unwrap();
            Case::Part(
                MultipartPart::related(main.into(), image.into(), [])
                    .unwrap()
                    .into(),
            )
        }
        "form_data" => Case::Part(
            MultipartPart::form_data([
                ("name".into(), FormValue::from("Fabien")),
                (
                    "file".into(),
                    data("file content", "upload.txt", Some("text/plain")).into(),
                ),
                ("tags".into(), FormValue::list(["a".into(), "b".into()])),
                (
                    "nested".into(),
                    FormValue::array([("x", FormValue::array([("y", "z".into())]))]),
                ),
                ("7".into(), "numeric key".into()),
            ])
            .into(),
        ),
        "smime" => Case::Part(
            SMimePart::new(
                "signed body",
                "application",
                "pkcs7-mime",
                [
                    ("smime-type", Some("enveloped-data")),
                    ("name", Some("smime.p7m")),
                ],
            )
            .into(),
        ),
        "raw_message" => Case::Message(RawMessage::new("Subject: raw\r\n\r\nbody").into()),
        "message" => {
            let mut h = Headers::default();
            h.add_date_header("Date", date())
                .unwrap()
                .add_mailbox_list_header(
                    "From",
                    [
                        Address::new("fabien@symfony.com", "Fabien").unwrap().into(),
                        php2rs_rustfony_mime::address::AddressArg::from("helene@symfony.com"),
                    ],
                )
                .unwrap()
                .add_mailbox_header(
                    "Sender",
                    Address::new("sender@symfony.com", "Sender Name").unwrap(),
                )
                .unwrap()
                .add_path_header("Return-Path", "bounces@symfony.com")
                .unwrap()
                .add_id_header("Message-ID", ["id@symfony.com"])
                .unwrap()
                .add_id_header("References", ["a@symfony.com", "b@symfony.com"])
                .unwrap()
                .add_parameterized_header(
                    "X-Params",
                    "value",
                    [("a", Some("b")), ("c", None), ("5", Some("five"))],
                )
                .unwrap()
                .add_text_header("X-Text", "text")
                .unwrap()
                .add_text_header("X-Text", "again")
                .unwrap();
            h.set_max_line_length(100);
            Case::Message(Message::new(Some(h), Some(text("message body").into())).into())
        }
        "message_without_body" => {
            let mut h = Headers::default();
            h.add_mailbox_list_header("To", ["you@example.com"])
                .unwrap();
            Case::Message(Message::new(Some(h), None).into())
        }
        "email" => {
            let mut e = Email::new(None, None);
            e.from([Address::new("fabien@symfony.com", "Fabien").unwrap()])
                .unwrap()
                .to(["you@example.com"])
                .unwrap()
                .cc(["cc@example.com"])
                .unwrap()
                .bcc(["bcc@example.com"])
                .unwrap()
                .reply_to(["reply@example.com"])
                .unwrap()
                .subject("Subject")
                .unwrap()
                .date(date())
                .unwrap()
                .priority(PRIORITY_HIGH)
                .unwrap()
                .text(Some("Text content".into()), "utf-8")
                .unwrap()
                .html(Some("<p>HTML content</p>".into()), "iso-8859-1")
                .unwrap()
                .attach("attachment", Some(b"a.txt"), Some("text/plain"))
                .unwrap()
                .attach_from_path("attachments/report.pdf", Some(b"report.pdf"), None)
                .unwrap()
                .embed("<svg/>", Some(b"logo.svg"), Some("image/svg+xml"))
                .unwrap();
            Case::Message(e.into())
        }
        "email_stream" => {
            let mut e = Email::new(None, None);
            e.to(["you@example.com"])
                .unwrap()
                .text(Some(Stream::memory("streamed text").into()), "utf-8")
                .unwrap();
            Case::Message(e.into())
        }
        "email_empty" => Case::Message(Email::new(None, None).into()),
        "email_with_body" => {
            let mut e = Email::new(None, None);
            e.from(["fabien@symfony.com"]).unwrap();
            e.set_body(Some(text("set body").into()));
            Case::Message(e.into())
        }
        "draft_email" => {
            let mut e = Email::draft(None, None).unwrap();
            e.to(["you@example.com"])
                .unwrap()
                .text(Some("draft".into()), "utf-8")
                .unwrap();
            Case::Message(e.into())
        }
        other => panic!("no Rust case for {other}"),
    }
}

fn cases() -> Vec<serde_json::Value> {
    let data: serde_json::Value =
        serde_json::from_str(include_str!("../data/serialize.json")).unwrap();
    data["cases"].as_array().unwrap().clone()
}

fn decoded(case: &serde_json::Value, key: &str) -> Vec<u8> {
    base64::decode(case[key].as_str().unwrap().as_bytes())
}

fn show(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).replace('\0', "~")
}

#[test]
fn serialize_matches_php() {
    let cases = cases();
    assert_eq!(23, cases.len());
    for recorded in cases {
        let name = recorded["name"].as_str().unwrap();
        let bytes = match case(name) {
            Case::Part(mut p) => {
                assert_eq!(recorded["class"].as_str().unwrap(), p.class(), "{name}");
                serialize_part(&mut p).unwrap()
            }
            Case::Message(mut m) => serialize_message(&mut m).unwrap(),
        };
        assert_eq!(
            show(&decoded(&recorded, "serialized")),
            show(&bytes),
            "{name}"
        );
    }
}

#[test]
fn unserialize_reads_php() {
    for recorded in cases() {
        let name = recorded["name"].as_str().unwrap();
        let serialized = decoded(&recorded, "serialized");
        let bytes = if let Some(mut p) = unserialize_part(&serialized).ok().flatten() {
            serialize_part(&mut p).unwrap()
        } else {
            let mut m = unserialize_message(&serialized).unwrap().unwrap();
            serialize_message(&mut m).unwrap()
        };
        assert_eq!(show(&decoded(&recorded, "reread")), show(&bytes), "{name}");
    }
}
