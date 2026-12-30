<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-mobyt-notifier

Port of [symfony/mobyt-notifier](https://github.com/symfony/mobyt-notifier)
(pin in `parity/packages.tsv`): the [Mobyt](https://www.mobyt.fr) SMS
transport of `php2rs-rustfony-notifier`.

```text
mobyt://USER_KEY:ACCESS_TOKEN@default?from=FROM&type_quality=LL
```

- `MobytTransport` posts an `SmsMessage` as JSON (headers `user_key` and
  `Access_token`) to `https://app.mobyt.fr/API/v1.0/REST/sms`; on `201` the
  reply's `order_id` is the sent message's id.
- `MobytOptions` holds the message type (`N`, `L` or `LL`) and makes it
  from a notification's importance.
- `MobytTransportFactory` creates the transport from a `mobyt` DSN.

Tests: `cargo test -p symfony-mobyt-notifier` (a mock HTTP client; no
network).
