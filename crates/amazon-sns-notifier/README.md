<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-amazon-sns-notifier

Port of [symfony/amazon-sns-notifier](https://github.com/symfony/amazon-sns-notifier)
(pin in `parity/packages.tsv`): the Amazon SNS transport of
`php2rs-rustfony-notifier`. The SNS client is the Rust port of async-aws/sns
([php2rust/async-aws--aws-rs](https://github.com/php2rust/async-aws--aws-rs)).

```text
sns://ACCESS_KEY:SECRET_KEY@default?region=REGION[&profile=PROFILE]
sns://ACCESS_KEY:SECRET_KEY@HOST:PORT?region=REGION[&ssl=false]
```

| PHP | Rust |
| --- | --- |
| `AmazonSnsTransport` | the same: an `SmsMessage` (without `from`) is published to its phone number, a `ChatMessage` with `AmazonSnsOptions` to the options' topic |
| the `SnsClient` that the transport takes | `SnsApi` (`publish()` with the input array, `getConfiguration()`; `SnsClient` implements it, and upstream's tests mock it) |
| `AmazonSnsOptions` | the same (by-value builder) |
| `AmazonSnsTransportFactory` | the same: a host other than `default` is the client's endpoint |
| `TransportException('Unable to send the message.')` of an async-aws exception | symfony-notifier's `Error` of class `TransportException`, with the response and status when the request was sent |

What differs from PHP: upstream's tests also check that the transport
calls `getMessageId()` of the mocked `PublishResponse` once. The Rust
tests return a real `PublishResponse` from `ResultMockFactory`, which
counts no calls; they check its message id on the sent message.

## Tests

`tests/` holds the 15 upstream tests (no n/a, none pending). No network.
