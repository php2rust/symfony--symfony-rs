# symfony-webhook

Port of [symfony/webhook](https://github.com/symfony/webhook) v8.1.15
(`4dac5fb3`): receive webhooks (`Client\RequestParser`,
`Controller\WebhookController`) and send them (`Server\Transport`, the
request configurators, `Messenger\SendWebhookHandler`).

- `RequestParserInterface::parse()` gives `RemoteEvent|array|null` as
  `Option<Parsed>`.
- `AbstractRequestParser` is a trait: a type that implements it is a
  `RequestParserInterface`.
- `RejectWebhookException` is an `Exception` of class `RejectWebhook` with
  a status code; its `instanceof` answers include http-kernel's
  `HttpException` and `HttpExceptionInterface`.
- `Test\AbstractRequestParserTestCase` is the `test` module: the same
  request, and the `.json` fixtures of a directory. A PHP fixture with the
  expected event cannot be included: each test gives its expected value.

```rust
use symfony_webhook::Subscriber;

let subscriber = Subscriber::new("https://example.com/hook", "s3cr3t").unwrap();
assert_eq!("https://example.com/hook", subscriber.get_url());
assert!(Subscriber::new("https://example.com/hook", "").is_err());
```
