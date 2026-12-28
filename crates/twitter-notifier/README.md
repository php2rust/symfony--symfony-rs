# symfony-twitter-notifier

Port of [symfony/twitter-notifier](https://github.com/symfony/twitter-notifier)
(pin in `parity/packages.tsv`): the [Twitter](https://x.com) chat transport
of `php2rs-rustfony-notifier`.

```text
twitter://API_KEY:API_SECRET:ACCESS_TOKEN:ACCESS_SECRET@default
```

- `TwitterTransport` posts a `ChatMessage` as a tweet (`/2/tweets`), each
  request signed with OAuth 1.0a (HMAC-SHA1, an xxh128 nonce). The
  `TwitterOptions` attachments (images, GIFs, videos and their subtitles)
  are uploaded first to `upload.twitter.com` in 1 MiB segments (`INIT`,
  `APPEND`, `FINALIZE`, then `STATUS` until processed), with their alt
  texts and subtitles. Upstream streams the pending uploads together;
  here each round of pending responses is completed in order, so the
  requests go out in the same order.
- `TwitterTransportFactory` creates the transport from a `twitter` DSN;
  the four keys are required.

Tests: `cargo test -p symfony-twitter-notifier` (a mock HTTP client; no
network).
