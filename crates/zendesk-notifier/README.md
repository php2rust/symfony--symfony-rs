<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-zendesk-notifier

Port of [symfony/zendesk-notifier](https://github.com/symfony/zendesk-notifier)
(pin in `parity/packages.tsv`): the [Zendesk](https://www.zendesk.com)
chat transport of `php2rs-rustfony-notifier`.

```text
zendesk://EMAIL:TOKEN@SUBDOMAIN.zendesk.com
```

- `ZendeskTransport` creates a ticket for a `ChatMessage`: it posts JSON
  (the subject, the notification's content as the comment, and the
  `ZendeskOptions` priority) to `https://<host>/api/v2/tickets.json`, with
  basic authentication as `<email>/token`. A status other than 201 is a
  `TransportException` with the reply's `error` text.
- `ZendeskTransportFactory` creates the transport from a `zendesk` DSN. The
  email, the token and a `*.zendesk.com` host are required.

Tests: `cargo test -p symfony-zendesk-notifier` (a mock HTTP client; no
network).
