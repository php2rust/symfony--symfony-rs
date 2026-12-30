<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-webhook

Port of [symfony/webhook](https://github.com/symfony/webhook) v8.2.2
(`172eedc0`): receive webhooks (`Client\RequestParser`,
`Controller\WebhookController`) and send them (`Server\Transport`, the
request configurators, `Messenger\SendWebhookHandler`).

- `RequestParserInterface::parse()` gives `RemoteEvent|array|null` as
  `Option<Parsed>`.
- `AbstractRequestParser` is a trait: a type that implements it is a
  `RequestParserInterface`.
- `SignatureFormat` tells the signature scheme that a sender emits and a
  receiver requires: Symfony's own, the one of the Standard Webhooks
  specification, or both. The optional constructor arguments are `with_*()`
  methods (`with_format()`, `with_clock()`, `with_timestamp_tolerance()`).
- `Test\RequestFactory` is `test::RequestFactory`, and
  `Server\TraceableTransport` records the webhooks sent through a transport.
- `WebhookBundle`, its compiler pass and its services are behind the feature
  `dependency-injection` (`bundle`, `bundle::services`). An application's
  request parser is made a service with `services::parser_value()`, and
  `services::controller_of()` gives the controller of a container.
- `RejectWebhookException` is an `Exception` of class `RejectWebhook` with
  a status code; its `instanceof` answers include http-kernel's
  `HttpException` and `HttpExceptionInterface`.
- `Test\AbstractRequestParserTestCase` is the `test` module: the same
  request, and the `.json` fixtures of a directory. A PHP fixture with the
  expected event cannot be included. With the `fixtures` feature, a bridge's
  tests read the payloads and expected events that
  `scripts/record.sh webhook-fixtures` records from its fixtures
  (`test::recorded_fixtures()`) and compare them as `assertEquals()` does
  (`test::equals_recorded()`).
- `hash::hash_hmac()`, `hash_hmac_binary()` and `hash_equals()` are there
  for the bridges' parsers too. A bridge's own exception (a mailer
  `InvalidArgumentException`) is an `Error::Bridge`.

```rust
use php2rs_rustfony_webhook::Subscriber;

let subscriber = Subscriber::new("https://example.com/hook", "s3cr3t").unwrap();
assert_eq!("https://example.com/hook", subscriber.get_url());
assert!(Subscriber::new("https://example.com/hook", "").is_err());
```
