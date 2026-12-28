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
