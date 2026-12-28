# symfony-microsoft-graph-mailer

Port of [symfony/microsoft-graph-mailer](https://github.com/symfony/microsoft-graph-mailer)
(pin in `parity/packages.tsv`): the Microsoft Graph API transport of
`php2rs-rustfony-mailer`.

```text
microsoftgraph+api://CLIENT_APP_ID:CLIENT_APP_SECRET@default?tenantId=TENANT_ID[&authEndpoint=HOST][&noSave=true]
```

- `TokenManager` gets an OAuth2 client credentials token from
  `https://AUTH/TENANT/oauth2/v2.0/token` and keeps it until it expires
  (`php2rs-rustfony-clock`).
- `MicrosoftGraphApiTransport` posts the `Email` as JSON (bearer token) to
  `https://GRAPH/v1.0/users/SENDER/sendMail`. Only `X-` headers are sent,
  and inline parts are attachments with a content id.
- `MicrosoftGraphTransportFactory` creates it from a
  `microsoftgraph+api` DSN; the Graph host is the DSN's host
  (`default` is `graph.microsoft.com`).
- `TokenManagerInterface` lets the tests give their own token manager.

Tests: `cargo test -p symfony-microsoft-graph-mailer` (a mock HTTP client
and a mock clock; no network).
