//! DkimSignerTest.php at symfony/mime v8.2.3. testSignWithUnsupportedAlgorithm's stub
//! `Message` is an empty `Message`: the algorithm is checked first.
//!
//! testSignatureTimeFollowsClockMockWithoutTheClockComponent is `n/a`: the
//! clock is a feature of the crate, chosen at build time.
//!
//! Upstream: symfony/mime Tests/Crypto/DkimSignerTest.php

use php2rs_compatibility_tools::date::{DateTimeImmutable, DateTimeZone};
use php2rs_compatibility_tools::value::base64;
use php2rs_rustfony_clock::test::ClockSensitiveTrait;
use php2rs_rustfony_mime::crypto::{DkimOptions, DkimSigner};
use php2rs_rustfony_mime::header::HeaderBody;
use php2rs_rustfony_mime::{Address, Email, Message};
use rsa::PrivateKey;
use rsa::pkcs1::DecodeRsaPrivateKey;
use rsa::pkcs1v15::{Signature, VerifyingKey};
use rsa::signature::Verifier;
use rstest::rstest;
use sha2::{Digest, Sha256};

use crate::common::pipe;

const PK: &str = "-----BEGIN RSA PRIVATE KEY-----
MIICXAIBAAKBgQC6lQYNOMaboSOE/c2KNl8Rwk61zoMXrEmXC926an3/jHrtj9wB
ndP2DY2nUyz0vpmJlcDOjDwTGs8U/C7zn7PDdZ8EuuxlAa7oNo/38YYV+5Oki93m
io6rGV8zLMGLLygAB1sJaJVP5W9wm0RLY776YFL4V/nekA5ZTnA4+KaIYwIDAQAB
AoGAJLhjgoKkA8kI1omkxAjDWRlmqD1Ga4hKy2FYd/GxbnPVVZ+0atUG/Cvarw2d
kWVZjkxcr8nFoPTrwHOJQgUyOXWLuIuirznoTtDKzC+4JlDsZJd8hkVohqwKfdPA
v4iYceN6V0YRQpsLVwKJinr5k6oHpCGs3sNffpHQzrXc24ECQQDb0JLiMm5OZoYZ
G3739DsYVycUmYmYJtXuUBHTIwBAaOyo0yEmeQ8Li4H5dSSWqeOO0XrfP7cQ3TOm
6LuSrIXDAkEA2Uv2PuteQXGSzOEuQbDbYeR0Le0drDUFJkXBM4oS3XB3wx2+umD+
WqpfLEIXWV3/hkuottTmlsQuuAP3Xv+o4QJAf5FyTRfbcGCLnnKYoyn4Sc36fjgE
5GpVaXLKhXAgq0C5Z9jvujYzhw21pqJXU6DQ0Ye8+WcuxPi7Czix8xNwpQJBAMm1
vexCSMivSPpuvaW1KrEAhOhtB/JndVRFxEa3kTOFx2aUIgyZJQO8y4QmBc6rdxuO
+BpgH30st8GRzPuej4ECQAsLon/QgsyhkfquBMLDC1uhO027K59C/aYRlufPyHkq
HIyrMg2pQ46h2ybEuB50Cs+xF19KwBuGafBtRjkvXdU=
-----END RSA PRIVATE KEY-----";

fn signer(defaults: &DkimOptions) -> DkimSigner {
    DkimSigner::new(PK, "testdkim.symfony.net", "sf", defaults, "").unwrap()
}

/// `(new Email())->from(new Address(..., 'Fabién'))->to(...)->subject('Tést')->text($body)`.
fn email(body: &str) -> Email {
    let mut e = Email::default();
    e.from([Address::new("fabien@testdkim.symfony.net", "Fabién").unwrap()])
        .unwrap()
        .to(["fabien.potencier@gmail.com"])
        .unwrap()
        .subject("Tést")
        .unwrap()
        .text(Some(body.into()), "utf-8")
        .unwrap();
    e
}

const SIGN_DATA: [(&str, i64, &str, &str, &str); 4] = [
    (
        "simple/simple",
        1_591_597_074,
        DkimSigner::CANON_SIMPLE,
        DkimSigner::CANON_SIMPLE,
        "v=1; q=dns/txt; a=rsa-sha256; bh=JC6qmm3afMaxL3Rm1YHxrzIpqiUuB7aAarWMcZfuca4=; d=testdkim.symfony.net; h=From: To: Subject: Date: MIME-Version: Content-Type: Content-Transfer-Encoding: Content-Type: Content-Transfer-Encoding: From: Subject: To: Cc: Reply-To; i=@testdkim.symfony.net; s=sf; t=1591597074; c=simple/simple; b=RMZZfoGcDOcLbOx9MQdykQBEoOGAnapXF/UMdM/bRjYyf9/e7nWXsAbTE+6h5j6gwCtT6gz4v sD/v6OVm4Xbwlm2DWXRiSWTbDqyMkGEBCbU8S8/BpqNlrZd9ZLJAxnnfFQCCvNPy1H/z4JIxk sDmIae7Kex/DCR9lJctt0evvg=",
    ),
    (
        "relaxed/simple",
        1_591_597_424,
        DkimSigner::CANON_RELAXED,
        DkimSigner::CANON_SIMPLE,
        "v=1; q=dns/txt; a=rsa-sha256; bh=JC6qmm3afMaxL3Rm1YHxrzIpqiUuB7aAarWMcZfuca4=; d=testdkim.symfony.net; h=From: To: Subject: Date: MIME-Version: Content-Type: Content-Transfer-Encoding: Content-Type: Content-Transfer-Encoding: From: Subject: To: Cc: Reply-To; i=@testdkim.symfony.net; s=sf; t=1591597424; c=simple/relaxed; b=Bf2WEBctEfGl+ZOXs9dHzpoCcQowdbWHZTg8dhsZyuKtwJdsfBVLKXzSGaivPyYNDD37vH3fd JnmCyhteJvlHm4VwJ95+CFRQYoeTSMQ4tfO2uiwIY6ZX43sJq9qQRga9LMEyVD9hdQ1ArZDBF AUteqr/tYOz+iJgUVXBXkh1zo=",
    ),
    (
        "relaxed/relaxed",
        1_591_597_493,
        DkimSigner::CANON_RELAXED,
        DkimSigner::CANON_RELAXED,
        "v=1; q=dns/txt; a=rsa-sha256; bh=JC6qmm3afMaxL3Rm1YHxrzIpqiUuB7aAarWMcZfuca4=; d=testdkim.symfony.net; h=From: To: Subject: Date: MIME-Version: Content-Type: Content-Transfer-Encoding: Content-Type: Content-Transfer-Encoding: From: Subject: To: Cc: Reply-To; i=@testdkim.symfony.net; s=sf; t=1591597493; c=relaxed/relaxed; b=MAHfBv8KjsPI163pop92CklpLcWngP6IErJCI2m+jRhmTyDn33zfSGRFYcbjeKQ/BwEcy7tfh lY8KeI5It1XME+fQB/R58jGNVxtEWM+6WgoBnro1WaXy5Jan4/ABPQUnn2NjnihzY1AjL2OQY 3G5n0Nd6g/zGVQOP48gDUjAhQ=",
    ),
    (
        "simple/relaxed",
        1_591_597_612,
        DkimSigner::CANON_SIMPLE,
        DkimSigner::CANON_RELAXED,
        "v=1; q=dns/txt; a=rsa-sha256; bh=JC6qmm3afMaxL3Rm1YHxrzIpqiUuB7aAarWMcZfuca4=; d=testdkim.symfony.net; h=From: To: Subject: Date: MIME-Version: Content-Type: Content-Transfer-Encoding: Content-Type: Content-Transfer-Encoding: From: Subject: To: Cc: Reply-To; i=@testdkim.symfony.net; s=sf; t=1591597612; c=relaxed/simple; b=Y5F0AN/Aoo4sCGm0kbdtw9DP1VzfiYIu8cPv0f+u0zB3EFQXjFiTLpOhzukAETzJvFjzR3mLv m+9/oFkgX69eQdxBRcT+al/2r7rWGegoH9vIkXEu5HNYGYg6/hL0utdRYlp1UgrsQgf9FODq8 Cje4qo4Qz5p1Ardm6vTLLK4MA=",
    ),
];

#[test]
fn testSign() {
    for (name, time, body_canon, header_canon, header) in SIGN_DATA {
        let _clock = ClockSensitiveTrait::before_test();
        ClockSensitiveTrait::mock_time(DateTimeImmutable::create_from_timestamp(time).unwrap())
            .unwrap();

        let mut message = email(
            "Some body \n \n This \r\n\r\n is really interesting and at the same time very long line to see if everything works as expected, does it?\r\n\r\n\r\n\r\n",
        );
        let zone = DateTimeZone::new("Europe/Paris").unwrap();
        message
            .date(DateTimeImmutable::new("2005-10-15", Some(&zone)).unwrap())
            .unwrap();

        let signed_message = signer(&DkimOptions::default())
            .sign(
                &message,
                DkimOptions::new()
                    .header_canon(header_canon)
                    .body_canon(body_canon)
                    .headers_to_ignore(["Message-ID"]),
            )
            .unwrap();

        assert_eq!(
            message.get_body().unwrap().to_string().unwrap(),
            signed_message.get_body().unwrap().to_string().unwrap(),
            "{name}"
        );
        assert!(signed_message.get_headers().has("DKIM-Signature"), "{name}");
        assert_eq!(
            HeaderBody::Text(header.as_bytes().to_vec()),
            signed_message
                .get_headers()
                .get("DKIM-Signature")
                .unwrap()
                .get_body(),
            "{name}"
        );
    }
}

/// Verifies a relaxed/relaxed signature like a receiver does (RFC 6376,
/// section 6.1).
fn is_signature_valid(email: &str) -> bool {
    let unfolded = |text: &str| {
        text.split([' ', '\t'])
            .filter(|word| !word.is_empty())
            .collect::<Vec<_>>()
            .join(" ")
    };
    let canonicalize = |field: &str| {
        let (name, value) = field.split_once(':').unwrap();
        let value = unfolded(&value.replace("\r\n", ""));
        format!("{}:{value}", name.trim().to_lowercase())
    };
    let (head, body) = email.split_once("\r\n\r\n").unwrap();
    let mut fields: Vec<String> = Vec::new();
    for line in head.split("\r\n") {
        match fields.last_mut() {
            Some(field) if line.starts_with([' ', '\t']) => {
                field.push_str("\r\n");
                field.push_str(line);
            }
            _ => fields.push(line.to_owned()),
        }
    }
    let signature = fields
        .iter()
        .position(|field| field.starts_with("DKIM-Signature:"))
        .unwrap();
    let signature = canonicalize(&fields.remove(signature));
    let tag = |name: &str| {
        let (_, rest) = signature.split_once(&format!(" {name}=")).unwrap();
        rest.split(';').next().unwrap()
    };

    // each run of white space of a line is one space, and none at its end
    let lines = body.split("\r\n").map(|line| {
        let mut canonical = String::new();
        for c in line.chars() {
            match c {
                ' ' | '\t' if canonical.ends_with(' ') => {}
                '\t' => canonical.push(' '),
                c => canonical.push(c),
            }
        }
        canonical.trim_end_matches(' ').to_owned()
    });
    let body = lines.collect::<Vec<_>>().join("\r\n");
    let body = match body.trim_end_matches(['\r', '\n']) {
        "" => String::new(),
        body => format!("{body}\r\n"),
    };
    if base64::encode(&Sha256::digest(body.as_bytes())) != tag("bh") {
        return false;
    }

    let mut data = String::new();
    for name in tag("h").split(':') {
        // each name takes the last field that is not taken yet (RFC 6376, section 5.4.2)
        let field = fields.iter().rposition(|field| {
            let (field_name, _) = field.split_once(':').unwrap();
            field_name.eq_ignore_ascii_case(name.trim())
        });
        if let Some(field) = field {
            data.push_str(&canonicalize(&fields.remove(field)));
            data.push_str("\r\n");
        }
    }
    let b = tag("b");
    data.push_str(signature.strip_suffix(b).unwrap());
    let key = PrivateKey::from_pkcs1_pem(PK).unwrap().to_public_key();
    let b = base64::decode(b.replace(' ', "").as_bytes());
    let b = Signature::try_from(b.as_slice()).unwrap();
    VerifyingKey::<Sha256>::new(key)
        .verify(data.as_bytes(), &b)
        .is_ok()
}

fn signed(message: &Email, options: &DkimOptions) -> Message {
    signer(&DkimOptions::default())
        .sign(message, options)
        .unwrap()
}

fn to_string(message: &Message) -> String {
    String::from_utf8(message.to_string().unwrap()).unwrap()
}

/// `(new Email())->from(...)->to(...)->text($body)`.
fn text_email(body: &str) -> Email {
    let mut e = Email::default();
    e.from(["fabien@testdkim.symfony.net"])
        .unwrap()
        .to(["fabien.potencier@gmail.com"])
        .unwrap()
        .text(Some(body.into()), "utf-8")
        .unwrap();
    e
}

#[test]
fn testSignatureExpirationFollowsTheClock() {
    let _clock = ClockSensitiveTrait::before_test();
    ClockSensitiveTrait::mock_time(
        DateTimeImmutable::create_from_timestamp(1_591_597_074).unwrap(),
    )
    .unwrap();

    let signed_message = signer(DkimOptions::new().signature_expiration_delay(3600))
        .sign(&text_email("Some body"), &DkimOptions::default())
        .unwrap();

    let HeaderBody::Text(signature) = signed_message
        .get_headers()
        .get("DKIM-Signature")
        .unwrap()
        .get_body()
    else {
        panic!("not a text");
    };
    assert!(
        String::from_utf8(signature)
            .unwrap()
            .contains(" t=1591597074; c=relaxed/relaxed; x=1591600674; b=")
    );
}

#[rstest]
#[case::content_type_replaced(|email: &str| email.replace(
    "Content-Type: text/plain; charset=utf-8\r\n",
    "Content-Type: multipart/mixed; boundary=x\r\n",
))]
#[case::content_transfer_encoding_removed(|email: &str| email.replace("Content-Transfer-Encoding: quoted-printable\r\n", ""))]
#[case::content_type_prepended(|email: &str| format!("Content-Type: multipart/mixed; boundary=x\r\n{email}"))]
#[case::content_transfer_encoding_prepended(|email: &str| format!("Content-Transfer-Encoding: base64\r\n{email}"))]
fn testSignHeadersOfTheBody(#[case] forge: fn(&str) -> String) {
    let mut message = text_email(
        "Someone wrote:\r\n\r\n--x\r\nContent-Type: text/html\r\n\r\n<h1>Hello</h1>\r\n--x--\r\n",
    );
    message.subject("New comment").unwrap();

    let email = to_string(&signed(&message, &DkimOptions::default()));
    let forged_email = forge(&email);

    assert_ne!(email, forged_email);
    assert!(is_signature_valid(&email));
    assert!(!is_signature_valid(&forged_email));
}

#[rstest]
#[case::from("From: attacker@example.com\r\n")]
#[case::subject("Subject: Urgent\r\n")]
#[case::to("To: victim@example.com\r\n")]
#[case::cc("Cc: victim@example.com\r\n")]
#[case::reply_to("Reply-To: attacker@example.com\r\n")]
fn testSignHeadersOneMoreTimeThanTheyOccur(#[case] added_headers: &str) {
    let mut message = text_email("Some body");
    message
        .reply_to(["support@testdkim.symfony.net"])
        .unwrap()
        .subject("New comment")
        .unwrap();

    let email = to_string(&signed(&message, &DkimOptions::default()));

    assert!(is_signature_valid(&email));
    assert!(!is_signature_valid(&format!("{added_headers}{email}")));
}

#[test]
fn testSignHeaderWithASingleTab() {
    let mut message = text_email("Some body");
    message.subject("New\tcomment").unwrap();

    let email = to_string(&signed(&message, &DkimOptions::default()));

    assert!(is_signature_valid(&email));
}

#[test]
fn testSignAttachmentFromNonSeekableResource() {
    let mut message = text_email("Some body");
    message
        .attach(pipe("content\n"), Some(b"content.txt"), None)
        .unwrap();

    let email = to_string(&signed(&message, &DkimOptions::default()));

    assert!(is_signature_valid(&email));
    assert!(email.contains("Y29udGVud"));
}

#[test]
fn testIgnoreTheHeaderThatTransportsReplace() {
    let mut message = text_email("Some body");
    message
        .get_headers_mut()
        .add_text_header("X-Track", "opens=false; clicks=false")
        .unwrap();

    let mut signed_message = signed(&message, &DkimOptions::default());
    signed_message.get_headers_mut().remove("X-Track");

    assert!(is_signature_valid(&to_string(&signed_message)));
}

#[test]
fn testSignHeadersOfAMultipartBody() {
    let mut message = text_email("Some body");
    message
        .html(Some("<p>Some body</p>".into()), "utf-8")
        .unwrap();

    let email = to_string(&signed(&message, &DkimOptions::default()));

    assert!(is_signature_valid(&email));
    assert!(!is_signature_valid(&email.replace(
        "Content-Type: multipart/alternative;",
        "Content-Type: multipart/mixed;"
    )));
    assert!(!is_signature_valid(&format!(
        "Content-Transfer-Encoding: base64\r\n{email}"
    )));
}

#[test]
fn testIgnoreHeadersOfTheBody() {
    let signed_message = signed(
        &text_email("Some body"),
        DkimOptions::new().headers_to_ignore(["Content-Type", "Content-Transfer-Encoding"]),
    );

    let signature = signed_message.get_headers().get("DKIM-Signature").unwrap();
    let HeaderBody::Text(signature) = signature.get_body() else {
        panic!("a text header");
    };
    let signature = String::from_utf8(signature).unwrap();
    assert!(
        signature.contains(
            " h=From: To: MIME-Version: Date: Message-ID: From: Subject: To: Cc: Reply-To;"
        ),
        "{signature}"
    );
}

#[test]
fn testSignWithUnsupportedAlgorithm() {
    let message = Message::default();
    let signer = signer(DkimOptions::new().algorithm("unsupported-value"));

    let error = signer.sign(&message, &DkimOptions::new()).unwrap_err();
    assert!(error.is_a("LogicException"));
    assert_eq!(
        "Invalid DKIM signing algorithm \"unsupported-value\".",
        error.message()
    );
}

const CANONICALIZE_HEADER_DATA: [(&str, &str, &str, &str, i64); 16] = [
    (
        "simple_empty",
        DkimSigner::CANON_SIMPLE,
        "\r\n",
        "",
        i64::MAX,
    ),
    ("relaxed_empty", DkimSigner::CANON_RELAXED, "", "", i64::MAX),
    (
        "simple_empty_single_ending_CLRF",
        DkimSigner::CANON_SIMPLE,
        "\r\n",
        "\r\n",
        i64::MAX,
    ),
    (
        "relaxed_empty_single_ending_CLRF",
        DkimSigner::CANON_RELAXED,
        "",
        "\r\n",
        i64::MAX,
    ),
    (
        "simple_multiple_ending_CLRF",
        DkimSigner::CANON_SIMPLE,
        "Some body\r\n",
        "Some body\r\n\r\n\r\n\r\n\r\n\r\n",
        i64::MAX,
    ),
    (
        "relaxed_multiple_ending_CLRF",
        DkimSigner::CANON_RELAXED,
        "Some body\r\n",
        "Some body\r\n\r\n\r\n\r\n\r\n\r\n",
        i64::MAX,
    ),
    (
        "simple_basic",
        DkimSigner::CANON_SIMPLE,
        "Some body\r\n",
        "Some body\r\n",
        i64::MAX,
    ),
    (
        "relaxed_basic",
        DkimSigner::CANON_RELAXED,
        "Some body\r\n",
        "Some body\r\n",
        i64::MAX,
    ),
    (
        "simple_with_many_inline_whitespaces",
        DkimSigner::CANON_SIMPLE,
        "Some    body      with whitespaces\r\n",
        "Some    body      with whitespaces\r\n",
        i64::MAX,
    ),
    (
        "relaxed_with_many_inline_whitespaces",
        DkimSigner::CANON_RELAXED,
        "Some body with whitespaces\r\n",
        "Some    body      with whitespaces\r\n",
        i64::MAX,
    ),
    (
        "simple_basic_with_length",
        DkimSigner::CANON_SIMPLE,
        "Some b",
        "Some body\r\n",
        6,
    ),
    (
        "relaxed_basic_with_length",
        DkimSigner::CANON_RELAXED,
        "Some b",
        "Some body\r\n",
        6,
    ),
    (
        "simple_without_ending_CLRF_with_length",
        DkimSigner::CANON_SIMPLE,
        "Some b",
        "Some body",
        6,
    ),
    (
        "relaxed_without_ending_CLRF_with_length",
        DkimSigner::CANON_RELAXED,
        "Some b",
        "Some body",
        6,
    ),
    (
        "simple_length_in_the_ending_CLRF",
        DkimSigner::CANON_SIMPLE,
        "Some body\r",
        "Some body",
        10,
    ),
    (
        "relaxed_length_in_the_ending_CLRF",
        DkimSigner::CANON_RELAXED,
        "Some body\r",
        "Some body",
        10,
    ),
];

#[test]
fn testCanonicalizeHeader() {
    for (name, body_canon, canon_body, body, max_length) in CANONICALIZE_HEADER_DATA {
        let message = email(body);
        let signed_message = signer(&DkimOptions::default())
            .sign(
                &message,
                DkimOptions::new()
                    .body_canon(body_canon)
                    .body_max_length(max_length)
                    .body_show_length(true),
            )
            .unwrap();

        // preg_match('{bh=([^;]+).+l=([^;]+)}', ...)
        let HeaderBody::Text(value) = signed_message
            .get_headers()
            .get("DKIM-Signature")
            .unwrap()
            .get_body()
        else {
            panic!("a text header");
        };
        let value = String::from_utf8(value).unwrap();
        let bh = value
            .split("bh=")
            .nth(1)
            .unwrap()
            .split(';')
            .next()
            .unwrap();
        let l = value
            .split("; l=")
            .nth(1)
            .unwrap()
            .split(';')
            .next()
            .unwrap();

        let digest = Sha256::digest(canon_body.as_bytes());
        assert_eq!(base64::encode(&digest), bh, "{name}");
        assert_eq!(canon_body.len().to_string(), l, "{name}");
    }
}
