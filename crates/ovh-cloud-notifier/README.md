<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-ovh-cloud-notifier

Port of [symfony/ovh-cloud-notifier](https://github.com/symfony/ovh-cloud-notifier)
(pin in `parity/packages.tsv`): the [OVHcloud](https://www.ovhcloud.com)
SMS transport of `php2rs-rustfony-notifier`.

```text
ovhcloud://APPLICATION_KEY:APPLICATION_SECRET@default?consumer_key=CONSUMER_KEY&service_name=SERVICE_NAME&sender=SENDER&no_stop_clause=false
```

- `OvhCloudTransport` reads the server time from
  `https://eu.api.ovh.com/1.0/auth/time`, then posts an `SmsMessage` as
  JSON to `https://eu.api.ovh.com/1.0/sms/SERVICE_NAME/jobs` with the
  `X-Ovh-Signature` header (`$1$` and the SHA-1 of the secret, keys,
  request and time); the reply's first `ids` entry is the sent message's
  id, and `totalCreditsRemoved` is in the sent message's info.
- `OvhCloudTransportFactory` creates the transport from an `ovhcloud` DSN.

Tests: `cargo test -p symfony-ovh-cloud-notifier` (a mock HTTP client; no
network; the signature test fixes `time()`).
