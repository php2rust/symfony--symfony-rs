//! Upstream: symfony/bluesky-notifier Tests/BlueskyTransportTest.php

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_bluesky_notifier::{BlueskyOptions, BlueskyTransport};
use psr_log::NullLogger;
use rstest::rstest;
use symfony_clock::{MockClock, SharedClock, TimeZoneInput};
use symfony_mime::part::File;
use symfony_notifier::message::{ChatMessage, SharedMessage};
use symfony_notifier::test::http::{
    Requests, Returned, assert_transport_exception, callback_client, json_response, mock_client,
    mock_response, recording_client, responses_client,
};
use symfony_notifier::test::messages::{chat, chat_with, dummy, options, sms};
use symfony_notifier::test::{TestOptions, transport_test_case as test_case};
use symfony_notifier::transport::http_support::{at, get, text};
use symfony_notifier::transport::{ConfigurableTransport, SharedHttpClient, TransportInterface};

/// `Tests/fixtures.gif` (a 12x12 GIF), in base64: the repository keeps no
/// binary files, so the test writes it to a temporary file.
const FIXTURE_GIF: &str = "R0lGODlhDAAMAIQAAP//9/X17unp5WZmZgAAAOfn515eXvPz7Y6OjuDg4J+fn5OTk6enp56enmlpaWNjY6Ojo4SEhP/++f/++f/++f/++f/++f/++f/++f/++f/++f/++f/++f/++f/++f/++SH+Dk1hZGUgd2l0aCBHSU1QACwAAAAADAAMAAAFLCAgjoEwnuNAFOhpEMTRiggcz4BNJHrv/zCFcLiwMWYNG84BwwEeECcgggoBADs=";

/// `self::$clock`, as `setUp()` makes it.
fn mock_clock() -> SharedClock {
    Arc::new(MockClock::new("@1714293617", None).unwrap())
}

fn create_transport(client: Option<SharedHttpClient>) -> BlueskyTransport {
    let transport = BlueskyTransport::new(
        "username",
        "password",
        Arc::new(NullLogger),
        Some(client.unwrap_or_else(mock_client)),
        None,
        Some(mock_clock()),
    )
    .unwrap();
    transport.set_host(Some("bsky.social"));
    transport
}

/// `$this->assertArrayHasKey('authorization', $options['normalized_headers'])`.
fn assert_authorization(options: &PhpArray) {
    assert!(!get(at(options, "normalized_headers"), "authorization").is_null());
}

/// `new JsonMockResponse($body)`, the body given as JSON.
fn json(body: &str) -> Returned {
    Returned::Response(json_response(&decode(body), 200))
}

/// `json_decode($json, true)`.
fn decode(json: &str) -> Value {
    php2rs_compatibility_tools::value::json::decode_assoc(json.as_bytes(), 512, false).unwrap()
}

/// `$this->parseFacets($input, $httpClient)`: the private method, called
/// on a transport made as upstream's helper makes it.
fn parse_facets(input: &str, http_client: Option<SharedHttpClient>) -> Value {
    let transport = BlueskyTransport::new(
        "user",
        "pass",
        Arc::new(NullLogger),
        Some(http_client.unwrap_or_else(|| responses_client(Vec::new()))),
        None,
        None,
    )
    .unwrap();

    Value::Array(transport.parse_facets(input).unwrap())
}

/// `$this->assertEquals($expected, $output)`, the expected facets given as
/// JSON.
fn assert_facets(expected: &str, output: &Value) {
    let expected = decode(expected);
    assert!(expected.identical(output), "{expected:?} != {output:?}");
}

/// A client that answers every request with `new JsonMockResponse($body)`.
fn static_client(body: &'static str) -> SharedHttpClient {
    callback_client(move |_, _, _| json(body))
}

/// A client that answers with these `JsonMockResponse`s in turn.
fn json_client(bodies: &[&str]) -> SharedHttpClient {
    responses_client(
        bodies
            .iter()
            .map(|body| json_response(&decode(body), 200))
            .collect(),
    )
}

#[rstest]
#[case::d0("bluesky://bsky.social", create_transport(None))]
fn testToString(#[case] expected: &str, #[case] transport: BlueskyTransport) {
    test_case::to_string(expected, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None))]
#[case::d1(
    chat_with("Hello!", options(BlueskyOptions::default())),
    create_transport(None)
)]
fn testSupportedMessages(#[case] message: SharedMessage, #[case] transport: BlueskyTransport) {
    test_case::supported_messages(&message, &transport);
}

#[rstest]
#[case::d0(sms("+33612345678", "Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessages(#[case] message: SharedMessage, #[case] transport: BlueskyTransport) {
    test_case::unsupported_messages(&message, &transport);
}

#[rstest]
#[case::d0(sms("+33612345678", "Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessagesTrowUnsupportedMessageTypeExceptionWhenSend(
    #[case] message: SharedMessage,
    #[case] transport: BlueskyTransport,
) {
    test_case::unsupported_messages_throw(&message, &transport);
}

#[test]
fn testCanSetCustomHost() {
    test_case::can_set_custom_host(&create_transport(None));
}

#[test]
fn testCanSetCustomPort() {
    test_case::can_set_custom_port(&create_transport(None));
}

#[test]
fn testCanSetCustomHostAndPort() {
    test_case::can_set_custom_host_and_port(&create_transport(None));
}

#[test]
fn testExceptionIsThrownWhenNoMessageIsSent() {
    let transport = create_transport(None);

    let error = transport.send(&dummy()).unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\LogicException"));
}

/// Example from
/// - <https://atproto.com/blog/create-post>
/// - <https://github.com/bluesky-social/atproto-website/blob/main/examples/create_bsky_post.py>.
#[test]
fn testParseFacets() {
    let input = "✨ example mentioning @atproto.com the URL 👨‍❤️‍👨 https://en.wikipedia.org/wiki/CBOR.";
    let output = parse_facets(
        input,
        Some(json_client(&[
            r#"{"did":"did=>plc=>ewvi7nxzyoun6zhxrhs64oiz"}"#,
        ])),
    );
    assert_facets(
        r#"[
            {"index":{"byteStart":23,"byteEnd":35},"features":[{"$type":"app.bsky.richtext.facet#mention","did":"did=>plc=>ewvi7nxzyoun6zhxrhs64oiz"}]},
            {"index":{"byteStart":65,"byteEnd":99},"features":[{"$type":"app.bsky.richtext.facet#link","uri":"https://en.wikipedia.org/wiki/CBOR"}]}
        ]"#,
        &output,
    );
}

#[test]
fn testParseFacetsMultipleHandles() {
    let input = "prefix @handle.example.com @handle.com suffix";
    let output = parse_facets(
        input,
        Some(json_client(&[r#"{"did":"did1"}"#, r#"{"did":"did2"}"#])),
    );
    assert_facets(
        r#"[
            {"index":{"byteStart":7,"byteEnd":26},"features":[{"$type":"app.bsky.richtext.facet#mention","did":"did1"}]},
            {"index":{"byteStart":27,"byteEnd":38},"features":[{"$type":"app.bsky.richtext.facet#mention","did":"did2"}]}
        ]"#,
        &output,
    );
}

#[test]
fn testParseFacetsHandlesSharingAPrefixDoNotOverlap() {
    let input = "hi @bob.test and @bob.test.example.org";
    let output = parse_facets(input, Some(static_client(r#"{"did":"did0"}"#)));
    assert_facets(
        r#"[
            {"index":{"byteStart":3,"byteEnd":12},"features":[{"$type":"app.bsky.richtext.facet#mention","did":"did0"}]},
            {"index":{"byteStart":17,"byteEnd":38},"features":[{"$type":"app.bsky.richtext.facet#mention","did":"did0"}]}
        ]"#,
        &output,
    );
}

#[test]
fn testParseFacetsHandleInsideEmailIsNotAMention() {
    let input = "write to me@foo.com or @foo.com";
    let output = parse_facets(input, Some(static_client(r#"{"did":"did0"}"#)));
    assert_facets(
        r#"[
            {"index":{"byteStart":23,"byteEnd":31},"features":[{"$type":"app.bsky.richtext.facet#mention","did":"did0"}]}
        ]"#,
        &output,
    );
}

#[test]
fn testParseFacetsNoHandles() {
    let output = parse_facets(
        "handle.example.com",
        Some(json_client(&[r#"{"did":"no_value"}"#])),
    );
    assert_facets("[]", &output);
}

#[test]
fn testParseFacetsInvalidHandle() {
    let output = parse_facets("@bare", Some(json_client(&[r#"{"did":"no_value"}"#])));
    assert_facets("[]", &output);

    let output = parse_facets(
        "email@example.com",
        Some(json_client(&[r#"{"did":"no_value"}"#])),
    );
    assert_facets("[]", &output);
}

#[test]
fn testParseFacetsMentionWithEmoji() {
    let input = "💩💩💩 @handle.example.com";
    let output = parse_facets(input, Some(json_client(&[r#"{"did":"did0"}"#])));
    assert_facets(
        r#"[
            {"index":{"byteStart":13,"byteEnd":32},"features":[{"$type":"app.bsky.richtext.facet#mention","did":"did0"}]}
        ]"#,
        &output,
    );
}

#[test]
fn testParseFacetsWithEmail() {
    let input = "cc:@example.com";
    let output = parse_facets(input, Some(json_client(&[r#"{"did":"did0"}"#])));
    assert_facets(
        r#"[
            {"index":{"byteStart":3,"byteEnd":15},"features":[{"$type":"app.bsky.richtext.facet#mention","did":"did0"}]}
        ]"#,
        &output,
    );
}

#[test]
fn testParseFacetsMentionAtTheStartOfTheText() {
    let input = "@atproto.com thanks for the review";
    let output = parse_facets(input, Some(json_client(&[r#"{"did":"did0"}"#])));
    assert_facets(
        r#"[
            {"index":{"byteStart":0,"byteEnd":12},"features":[{"$type":"app.bsky.richtext.facet#mention","did":"did0"}]}
        ]"#,
        &output,
    );
}

#[test]
fn testParseFacetsUrlAtTheStartOfTheText() {
    let output = parse_facets("https://symfony.com/blog is live", None);
    assert_facets(
        r#"[
            {"index":{"byteStart":0,"byteEnd":24},"features":[{"$type":"app.bsky.richtext.facet#link","uri":"https://symfony.com/blog"}]}
        ]"#,
        &output,
    );
}

#[test]
fn testParseFacetsUrl() {
    let output = parse_facets(
        "prefix https://example.com/index.html http://bsky.app suffix",
        None,
    );
    assert_facets(
        r#"[
            {"index":{"byteStart":7,"byteEnd":37},"features":[{"$type":"app.bsky.richtext.facet#link","uri":"https://example.com/index.html"}]},
            {"index":{"byteStart":38,"byteEnd":53},"features":[{"$type":"app.bsky.richtext.facet#link","uri":"http://bsky.app"}]}
        ]"#,
        &output,
    );
}

#[test]
fn testParseFacetsNoUrls() {
    assert_facets("[]", &parse_facets("example.com", None));

    assert_facets(
        "[]",
        &parse_facets("runonhttp://blah.comcontinuesafter", None),
    );
}

#[test]
fn testParseFacetsUrlWithEmoji() {
    let output = parse_facets("💩💩💩 http://bsky.app", None);
    assert_facets(
        r#"[
            {"index":{"byteStart":13,"byteEnd":28},"features":[{"$type":"app.bsky.richtext.facet#link","uri":"http://bsky.app"}]}
        ]"#,
        &output,
    );
}

#[test]
fn testParseFacetsHashTags() {
    // "#123" gets no facet: a tag needs at least one character that is
    // neither a digit nor punctuation
    let output = parse_facets("Salut #test #123 #テスト http://bsky.app", None);
    assert_facets(
        r#"[
            {"index":{"byteStart":6,"byteEnd":11},"features":[{"$type":"app.bsky.richtext.facet#tag","tag":"test"}]},
            {"index":{"byteStart":17,"byteEnd":27},"features":[{"$type":"app.bsky.richtext.facet#tag","tag":"テスト"}]},
            {"index":{"byteStart":28,"byteEnd":43},"features":[{"$type":"app.bsky.richtext.facet#link","uri":"http://bsky.app"}]}
        ]"#,
        &output,
    );
}

#[test]
fn testParseFacetsHashTagWithEmoji() {
    let output = parse_facets("💩💩💩 #tag", None);
    assert_facets(
        r#"[
            {"index":{"byteStart":13,"byteEnd":17},"features":[{"$type":"app.bsky.richtext.facet#tag","tag":"tag"}]}
        ]"#,
        &output,
    );
}

#[test]
fn testParseFacetsHashTagsSharingAPrefixDoNotOverlap() {
    let output = parse_facets("#php #php8 #php84", None);
    assert_facets(
        r#"[
            {"index":{"byteStart":0,"byteEnd":4},"features":[{"$type":"app.bsky.richtext.facet#tag","tag":"php"}]},
            {"index":{"byteStart":5,"byteEnd":10},"features":[{"$type":"app.bsky.richtext.facet#tag","tag":"php8"}]},
            {"index":{"byteStart":11,"byteEnd":17},"features":[{"$type":"app.bsky.richtext.facet#tag","tag":"php84"}]}
        ]"#,
        &output,
    );
}

#[test]
fn testParseFacetsHashTagInsideUrlIsNotATag() {
    let output = parse_facets("go http://bsky.app#fragment #fragment", None);
    assert_facets(
        r#"[
            {"index":{"byteStart":3,"byteEnd":27},"features":[{"$type":"app.bsky.richtext.facet#link","uri":"http://bsky.app#fragment"}]},
            {"index":{"byteStart":28,"byteEnd":37},"features":[{"$type":"app.bsky.richtext.facet#tag","tag":"fragment"}]}
        ]"#,
        &output,
    );
}

#[test]
fn testParseFacetsHashTagBoundaries() {
    let output = parse_facets("#foo_bar #foo-bar ＃fullwidth #tag. #ab😀cd", None);
    let Value::Array(output) = output else {
        panic!("a list of facets");
    };
    let tags: Vec<String> = output
        .iter()
        .map(|(_, facet)| text(get(get(get(facet, "features"), 0), "tag")))
        .collect();

    assert_eq!(
        vec!["foo_bar", "foo-bar", "fullwidth", "tag", "ab😀cd"],
        tags
    );
}

#[test]
fn testParseFacetsHashTagTooLongIsSkipped() {
    assert_facets(
        "[]",
        &parse_facets(&format!("ok #{}", "a".repeat(641)), None),
    );
    assert_facets(
        "[]",
        &parse_facets(&format!("ok #{}", "é".repeat(65)), None),
    );
    assert!(parse_facets(&format!("ok #{}", "a".repeat(64)), None).is_truthy());
}

#[test]
fn testParseFacetsUrlsSharingAPrefixDoNotOverlap() {
    let output = parse_facets("a https://ex.com b https://ex.com/x", None);
    assert_facets(
        r#"[
            {"index":{"byteStart":2,"byteEnd":16},"features":[{"$type":"app.bsky.richtext.facet#link","uri":"https://ex.com"}]},
            {"index":{"byteStart":19,"byteEnd":35},"features":[{"$type":"app.bsky.richtext.facet#link","uri":"https://ex.com/x"}]}
        ]"#,
        &output,
    );
}

#[test]
fn testParseFacetsUrlWithTrickyRegex() {
    assert_facets(
        r#"[
            {"index":{"byteStart":5,"byteEnd":21},"features":[{"$type":"app.bsky.richtext.facet#link","uri":"https://bsky.app"}]}
        ]"#,
        &parse_facets("ref [https://bsky.app]", None),
    );

    assert_facets(
        r#"[
            {"index":{"byteStart":5,"byteEnd":22},"features":[{"$type":"app.bsky.richtext.facet#link","uri":"https://bsky.app/"}]}
        ]"#,
        &parse_facets("ref (https://bsky.app/)", None),
    );

    assert_facets(
        r#"[
            {"index":{"byteStart":5,"byteEnd":21},"features":[{"$type":"app.bsky.richtext.facet#link","uri":"https://bsky.app"}]}
        ]"#,
        &parse_facets("ends https://bsky.app. what else?", None),
    );
}

/// The fixture GIF in a temporary directory of this test (and process),
/// removed when the guard is dropped.
struct FixtureGif(PathBuf);

impl FixtureGif {
    fn new(test: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("bluesky-notifier-{test}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("fixtures.gif");
        std::fs::write(
            &path,
            php2rs_compatibility_tools::value::base64::decode(FIXTURE_GIF.as_bytes()),
        )
        .unwrap();
        Self(path)
    }

    fn file(&self) -> File {
        File::new(self.0.to_string_lossy().as_bytes(), None)
    }
}

impl Drop for FixtureGif {
    fn drop(&mut self) {
        if let Some(dir) = self.0.parent() {
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}

/// The `blueskyOptions` of `sendMessageWithEmbedDataProvider()`.
#[derive(Debug, Clone, Copy)]
enum Embed {
    Media,
    FullCard,
    MinimalCard,
}

impl Embed {
    fn options(self, fixture: &FixtureGif) -> BlueskyOptions {
        match self {
            Self::Media => BlueskyOptions::default().attach_media(fixture.file(), "A fixture"),
            Self::FullCard => BlueskyOptions::default().attach_card(
                "https://example.com",
                fixture.file(),
                "Fork me im famous",
                "Click here to go to website!",
            ),
            Self::MinimalCard => {
                BlueskyOptions::default().attach_card("https://example.com", fixture.file(), "", "")
            }
        }
    }
}

#[rstest]
#[case::with_media(
    Embed::Media,
    r#"{"repo":null,"collection":"app.bsky.feed.post","record":{"$type":"app.bsky.feed.post","text":"Hello World!","createdAt":"2024-04-28T08:40:17.000000Z","embed":{"$type":"app.bsky.embed.images","images":[{"alt":"A fixture","image":{"$type":"blob","ref":{"$link":"bafkreibabalobzn6cd366ukcsjycp4yymjymgfxcv6xczmlgpemzkz3cfa"},"mimeType":"image\/png","size":760898}}]}}}"#
)]
#[case::with_website_preview_card_and_all_optional_informations(
    Embed::FullCard,
    r#"{"repo":null,"collection":"app.bsky.feed.post","record":{"$type":"app.bsky.feed.post","text":"Hello World!","createdAt":"2024-04-28T08:40:17.000000Z","embed":{"$type":"app.bsky.embed.external","external":{"uri":"https:\/\/example.com","title":"Fork me im famous","description":"Click here to go to website!","thumb":{"$type":"blob","ref":{"$link":"bafkreibabalobzn6cd366ukcsjycp4yymjymgfxcv6xczmlgpemzkz3cfa"},"mimeType":"image\/png","size":760898}}}}}"#
)]
#[case::with_website_preview_card_and_minimal_information(
    Embed::MinimalCard,
    r#"{"repo":null,"collection":"app.bsky.feed.post","record":{"$type":"app.bsky.feed.post","text":"Hello World!","createdAt":"2024-04-28T08:40:17.000000Z","embed":{"$type":"app.bsky.embed.external","external":{"uri":"https:\/\/example.com","title":"","description":"","thumb":{"$type":"blob","ref":{"$link":"bafkreibabalobzn6cd366ukcsjycp4yymjymgfxcv6xczmlgpemzkz3cfa"},"mimeType":"image\/png","size":760898}}}}}"#
)]
fn testWithEmbed(#[case] bluesky_options: Embed, #[case] expected_json_response: &'static str) {
    // realistic sample values taken from https://docs.bsky.app/docs/advanced-guides/posts#post-record-structure
    let record_uri = "at://did:plc:u5cwb2mwiv2bfq53cjufe6yn/app.bsky.feed.post/3k4duaz5vfs2b";
    let record_cid = "bafyreibjifzpqj6o6wcq3hejh7y4z4z2vmiklkvykc57tw3pcbx3kxifpm";

    let step = AtomicUsize::new(0);
    let transport = create_transport(Some(callback_client(move |method, url, options| {
        assert_eq!("POST", method);
        match step.fetch_add(1, Ordering::SeqCst) {
            0 => {
                assert_eq!(
                    "https://bsky.social/xrpc/com.atproto.server.createSession",
                    url
                );

                json(r#"{"accessJwt":"foo"}"#)
            }
            1 => {
                assert_eq!("https://bsky.social/xrpc/com.atproto.repo.uploadBlob", url);
                assert_authorization(options);

                json(
                    r#"{"blob":{"$type":"blob","ref":{"$link":"bafkreibabalobzn6cd366ukcsjycp4yymjymgfxcv6xczmlgpemzkz3cfa"},"mimeType":"image/png","size":760898}}"#,
                )
            }
            _ => {
                assert_eq!(
                    "https://bsky.social/xrpc/com.atproto.repo.createRecord",
                    url
                );
                assert_authorization(options);
                assert_eq!(expected_json_response, text(at(options, "body")));

                json(&format!(r#"{{"uri":"{record_uri}","cid":"{record_cid}"}}"#))
            }
        }
    })));

    let fixture = FixtureGif::new(&format!("testWithEmbed-{bluesky_options:?}"));
    let message: SharedMessage = Arc::new(ChatMessage::new(
        "Hello World!",
        Some(Arc::new(bluesky_options.options(&fixture))),
    ));
    let result = transport.send(&message).unwrap().unwrap();

    assert_eq!(Some(record_uri.to_owned()), result.get_message_id());
}

#[test]
fn testReturnedMessageId() {
    // realistic sample values taken from https://docs.bsky.app/docs/advanced-guides/posts#post-record-structure
    let record_uri = "at://did:plc:u5cwb2mwiv2bfq53cjufe6yn/app.bsky.feed.post/3k4duaz5vfs2b";
    let record_cid = "bafyreibjifzpqj6o6wcq3hejh7y4z4z2vmiklkvykc57tw3pcbx3kxifpm";

    let client = static_client(
        r#"{"uri":"at://did:plc:u5cwb2mwiv2bfq53cjufe6yn/app.bsky.feed.post/3k4duaz5vfs2b","cid":"bafyreibjifzpqj6o6wcq3hejh7y4z4z2vmiklkvykc57tw3pcbx3kxifpm"}"#,
    );

    let transport = create_transport(Some(client));
    let message = transport.send(&chat("Hello!")).unwrap().unwrap();

    assert_eq!(Some(record_uri.to_owned()), message.get_message_id());
    assert_eq!(Value::from(record_cid), message.get_info_key("cid"));
}

#[test]
fn testCreatedAtIsSentInUtc() {
    let step = AtomicUsize::new(0);
    let client = callback_client(move |_, url, options| {
        if 0 == step.fetch_add(1, Ordering::SeqCst) {
            return json(r#"{"accessJwt":"foo"}"#);
        }
        assert_eq!(
            "https://bsky.social/xrpc/com.atproto.repo.createRecord",
            url
        );
        let body = decode(&text(at(options, "body")));
        let Value::Array(body) = body else {
            panic!("a JSON object");
        };
        let Value::Array(record) = at(&body, "record") else {
            panic!("a record");
        };
        assert_eq!(
            Value::from("2024-01-01T11:00:00.000000Z"),
            at(record, "createdAt").clone()
        );

        json(r#"{"uri":"at://foo","cid":"bar"}"#)
    });

    let clock: SharedClock = Arc::new(
        MockClock::new(
            "2024-01-01 12:00:00",
            Some(TimeZoneInput::Name("Europe/Paris")),
        )
        .unwrap(),
    );
    let transport = BlueskyTransport::new(
        "username",
        "password",
        Arc::new(NullLogger),
        Some(client),
        None,
        Some(clock),
    )
    .unwrap();
    transport.set_host(Some("bsky.social"));

    assert_eq!(
        Some("at://foo".to_owned()),
        transport
            .send(&chat("Hello!"))
            .unwrap()
            .unwrap()
            .get_message_id()
    );
}

#[test]
fn testMessageWithForeignOptionsIsNotSupported() {
    let message = chat_with("Hello!", options(TestOptions::default()));

    assert!(!create_transport(None).supports(&*message));
}

#[test]
fn testParseFacetsUrlWithALongTopLevelDomain() {
    let output = parse_facets("read https://example.technology/blog?page=2.", None);
    assert_facets(
        r#"[
            {"index":{"byteStart":5,"byteEnd":43},"features":[{"$type":"app.bsky.richtext.facet#link","uri":"https://example.technology/blog?page=2"}]}
        ]"#,
        &output,
    );
}

/// The last part of each request's method name.
fn endpoints(requests: &Requests) -> Vec<String> {
    requests
        .lines()
        .iter()
        .filter_map(|line| line.rsplit('.').next().map(str::to_owned))
        .collect()
}

const EXPIRED_TOKEN: &str = r#"{"error":"ExpiredToken","message":"Token has expired"}"#;

/// A client whose session is not valid after the first post.
fn expiring_client() -> (SharedHttpClient, Arc<Requests>) {
    let sessions = AtomicUsize::new(0);
    let posts = AtomicUsize::new(0);
    recording_client(move |_, url, options| {
        if url.ends_with("createSession") {
            let session = sessions.fetch_add(1, Ordering::SeqCst) + 1;
            return mock_response(
                &format!(r#"{{"accessJwt":"token{session}","did":"did:plc:foo"}}"#),
                200,
            );
        }
        // The first token is valid for one request.
        let valid = if 0 == posts.fetch_add(1, Ordering::SeqCst) {
            1
        } else {
            2
        };
        let authorization = text(get(
            get(at(options, "normalized_headers"), "authorization"),
            0,
        ));
        if authorization != format!("Authorization: Bearer token{valid}") {
            return mock_response(EXPIRED_TOKEN, 400);
        }
        if url.ends_with("uploadBlob") {
            mock_response(r#"{"blob":{"$type":"blob"}}"#, 200)
        } else {
            mock_response(r#"{"cid":"cid","uri":"at://post"}"#, 200)
        }
    })
}

#[rstest]
#[case::text(0, &["createRecord", "createSession", "createRecord"])]
#[case::media(1, &["uploadBlob", "createSession", "uploadBlob", "createRecord"])]
#[case::card(2, &["uploadBlob", "createSession", "uploadBlob", "createRecord"])]
fn testExpiredSessionIsRenewed(#[case] kind: usize, #[case] expected_requests: &[&str]) {
    let fixture = FixtureGif::new(&format!("testExpiredSessionIsRenewed-{kind}"));
    let message = match kind {
        0 => chat("Second post"),
        1 => chat_with(
            "Second post",
            options(BlueskyOptions::default().attach_media(fixture.file(), "A fixture")),
        ),
        _ => chat_with(
            "Second post",
            options(BlueskyOptions::default().attach_card(
                "https://example.com",
                fixture.file(),
                "",
                "",
            )),
        ),
    };
    let (client, requests) = expiring_client();
    let transport = create_transport(Some(client));

    transport.send(&chat("First post")).unwrap();
    let before = requests.count();

    let sent = transport.send(&message).unwrap().unwrap();
    assert_eq!(Some("at://post".to_owned()), sent.get_message_id());
    assert_eq!(expected_requests, &endpoints(&requests)[before..]);
}

#[test]
fn testExpiredSessionIsRenewedOnlyOnce() {
    let calls = AtomicUsize::new(0);
    let (client, requests) = recording_client(move |_, url, _| {
        let call = calls.fetch_add(1, Ordering::SeqCst) + 1;
        if url.ends_with("createSession") {
            mock_response(r#"{"accessJwt":"foo"}"#, 200)
        } else if 2 == call {
            mock_response(r#"{"cid":"cid","uri":"at://post"}"#, 200)
        } else {
            mock_response(EXPIRED_TOKEN, 400)
        }
    });
    let transport = create_transport(Some(client));
    transport.send(&chat("First post")).unwrap();

    assert_transport_exception("ExpiredToken", &transport, &chat("Second post"));

    assert_eq!(5, requests.count());
}

#[test]
fn testSessionIsNotRenewedOnOtherErrors() {
    let calls = AtomicUsize::new(0);
    let (client, requests) =
        recording_client(move |_, _, _| match calls.fetch_add(1, Ordering::SeqCst) {
            0 => mock_response(r#"{"accessJwt":"foo"}"#, 200),
            1 => mock_response(r#"{"cid":"cid","uri":"at://post"}"#, 200),
            _ => mock_response(
                r#"{"error":"InvalidRequest","message":"Invalid record"}"#,
                400,
            ),
        });
    let transport = create_transport(Some(client));
    transport.send(&chat("First post")).unwrap();

    assert_transport_exception("InvalidRequest", &transport, &chat("Second post"));

    assert_eq!(3, requests.count());
}
