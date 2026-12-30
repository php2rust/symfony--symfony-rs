<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-azure-mailer

Port of [symfony/azure-mailer](https://github.com/symfony/azure-mailer)
(pin in `parity/packages.tsv`): the Azure Communication Services email
transport and webhook of `php2rs-rustfony-mailer`.

```text
azure+api://ACS_RESOURCE_NAME:KEY@default[?api_version=2023-03-31&disable_tracking=1]
```

- `AzureApiTransport` posts an `Email` as JSON to
  `https://RESOURCE.communication.azure.com/emails:send`, signed with the
  access key (HMAC-SHA256 over the method, path, date, host and content
  hash).
- `AzureTransportFactory` creates it from `azure` and `azure+api` DSNs.
- `AzureRequestParser` (a webhook `AbstractRequestParser`) reads the Event
  Grid events of Azure Communication Services Email, and
  `AzurePayloadConverter` turns them into mailer events.

Tests: `cargo test -p symfony-azure-mailer` (a mock HTTP client; no
network).
`tests/data/webhook_fixtures.json` holds upstream's webhook
fixtures, recorded with `scripts/record.sh webhook-fixtures`.
