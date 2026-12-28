# symfony-pager-duty-notifier

Port of [symfony/pager-duty-notifier](https://github.com/symfony/pager-duty-notifier)
(pin in `parity/packages.tsv`): the [PagerDuty](https://www.pagerduty.com)
push transport of `php2rs-rustfony-notifier`.

```text
pagerduty://TOKEN@SUBDOMAIN.pagerduty.com
```

- `PagerDutyTransport` posts a `PushMessage` as a JSON event (header
  `Authorization: TOKEN`) to `https://SUBDOMAIN.pagerduty.com/v2/enqueue`;
  the subject is the event's source and the content its summary. The
  reply's `dedup_key` is the sent message's id.
- `PagerDutyOptions` holds the routing key, event action, severity,
  timestamp (`RFC3339_EXTENDED`), images, links and custom details.
  `with_clock()` gives it a clock for the default timestamp.
- `PagerDutyTransportFactory` creates the transport from a `pagerduty`
  DSN; the host must end with `.pagerduty.com`.

Tests: `cargo test -p symfony-pager-duty-notifier` (a mock HTTP client; no
network).
