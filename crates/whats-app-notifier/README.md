<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-whats-app-notifier

Port of [symfony/whats-app-notifier](https://github.com/symfony/whats-app-notifier)
(pin in `parity/packages.tsv`): the [WhatsApp Cloud API](https://developers.facebook.com/docs/whatsapp/cloud-api)
chat transport of `php2rs-rustfony-notifier`.

```text
whatsapp://TOKEN@default?phone_number_id=PHONE_NUMBER_ID&api_version=v26.0
```

- `WhatsAppTransport` sends a `ChatMessage` with Meta's Graph API (`POST
  /{phone_number_id}/messages`).
- `WhatsAppOptions::recipient_phone_number()` is required: the DSN has no
  default recipient, and the transport does not support a message without
  it.
- `WhatsAppOptions::template()` selects a pre-approved template, which a
  message outside the 24h customer service window needs. Without it, the
  subject is sent as free text.
- `api_version` is optional (`v26.0`).

Tests: `cargo test -p symfony-whats-app-notifier` (a mock HTTP client; no
network).
