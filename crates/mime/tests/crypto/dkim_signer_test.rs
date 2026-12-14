//! DkimSignerTest.php at symfony/mime v8.1.10. `ClockMock` is
//! `php_value::clock::mock`. testSignWithUnsupportedAlgorithm's stub
//! `Message` is an empty `Message`: the algorithm is checked first.
//!
//! Upstream: symfony/mime Tests/Crypto/DkimSignerTest.php

use openssl::hash::{MessageDigest, hash};
use php_date::{DateTimeImmutable, DateTimeZone};
use php_value::base64;
use symfony_mime::crypto::{DkimOptions, DkimSigner};
use symfony_mime::header::HeaderBody;
use symfony_mime::{Address, Email, Message};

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
        "v=1; q=dns/txt; a=rsa-sha256; bh=JC6qmm3afMaxL3Rm1YHxrzIpqiUuB7aAarWMcZfuca4=; d=testdkim.symfony.net; h=From: To: Subject: Date: MIME-Version; i=@testdkim.symfony.net; s=sf; t=1591597074; c=simple/simple; b=Z+KvV7QwQ7gdTy49sOzT1c+UDZbT8nFUClbiW8cCKtj4HVuIxGUgWMSN46CX8GoYd0rIsoutF +Cgc4rcp/AU9tgLswliYh66Gk5gR6tA0h13FBVFuWeWz7PiMK5s8nLymMmiKDM0GNjshy4cdD VnQdREINJOD7yycmRDPT0Q828=",
    ),
    (
        "relaxed/simple",
        1_591_597_424,
        DkimSigner::CANON_RELAXED,
        DkimSigner::CANON_SIMPLE,
        "v=1; q=dns/txt; a=rsa-sha256; bh=JC6qmm3afMaxL3Rm1YHxrzIpqiUuB7aAarWMcZfuca4=; d=testdkim.symfony.net; h=From: To: Subject: Date: MIME-Version; i=@testdkim.symfony.net; s=sf; t=1591597424; c=simple/relaxed; b=F52zm1Pg6VKb0g6ySZ6KcFxC2jlnUVkXb2OjptChUXsJBM83n1Gk48D2ipbP2L+UkKXvKl6YI BdMxkde0Tpw0hTxDJdM5xekacqWZbyC0y8wE5Ks635aDagdV+WfJ3m6l3grb+Ng+qqetEWZpP 3vRRBd8qDn9IUgoPxDJ6MpIMs=",
    ),
    (
        "relaxed/relaxed",
        1_591_597_493,
        DkimSigner::CANON_RELAXED,
        DkimSigner::CANON_RELAXED,
        "v=1; q=dns/txt; a=rsa-sha256; bh=JC6qmm3afMaxL3Rm1YHxrzIpqiUuB7aAarWMcZfuca4=; d=testdkim.symfony.net; h=From: To: Subject: Date: MIME-Version; i=@testdkim.symfony.net; s=sf; t=1591597493; c=relaxed/relaxed; b=sINllavShGfnMXymubjBflrAlRlv3zGTP/ZbI2XlFqu5G7Bvb0jFReKkgUo/Swezt50w4WqxP 3zNv4W1uilomtgqjihf4WJRi/wMnVjCt8KZ8z3AXrDK+udcXln6OCLw63CrV4FpdOfYyQUQBq NaizUh+k7y1dvqxMJTaAp2POY=",
    ),
    (
        "simple/relaxed",
        1_591_597_612,
        DkimSigner::CANON_SIMPLE,
        DkimSigner::CANON_RELAXED,
        "v=1; q=dns/txt; a=rsa-sha256; bh=JC6qmm3afMaxL3Rm1YHxrzIpqiUuB7aAarWMcZfuca4=; d=testdkim.symfony.net; h=From: To: Subject: Date: MIME-Version; i=@testdkim.symfony.net; s=sf; t=1591597612; c=relaxed/simple; b=E+BszWWfYJfrWXk5uggwZJmLlh+4IeVScnJhqAj0G4h0dhqRZ0Qs1XNPSS0IZtPSTUgNxAeTi mc8jjVCnrROPnYnaomvgTdkxwRU5ZcA4felmGjcXODrdy9GUAokES6qjy4bVwBvaHxMgr00eP J3sJqBBwcg/HsO52ppJma/1HM=",
    ),
];

#[test]
fn testSign() {
    for (name, time, body_canon, header_canon, header) in SIGN_DATA {
        let _clock = php_value::clock::mock(time);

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

const CANONICALIZE_HEADER_DATA: [(&str, &str, &str, &str, i64); 12] = [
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

        let digest = hash(MessageDigest::sha256(), canon_body.as_bytes()).unwrap();
        assert_eq!(base64::encode(&digest), bh, "{name}");
        assert_eq!(canon_body.len().to_string(), l, "{name}");
    }
}
