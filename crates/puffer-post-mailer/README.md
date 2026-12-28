# symfony-puffer-post-mailer

Port of [symfony/puffer-post-mailer](https://github.com/symfony/puffer-post-mailer)
(pin in `parity/packages.tsv`): the PufferPost API transport of
`php2rs-rustfony-mailer`.

```text
pufferpost+api://API_KEY@default
pufferpost://API_KEY@default
```

- `PufferPostApiTransport` posts an email as one batch, one message for
  each envelope recipient; Cc and Bcc go with the first one only. A
  `RemoteTemplateEmail` names a template that PufferPost renders. The
  `X-PufferPost-Metadata`, `-Unsubscribe-Group`, `-Locale` and
  `-Timezone` headers become payload fields; only other `X-` headers are
  sent on. Inline attachments are refused.
- `PufferPostTransportFactory` creates it from `pufferpost` and
  `pufferpost+api` DSNs.

Tests: `cargo test -p symfony-puffer-post-mailer` (a mock HTTP client; no
network).
