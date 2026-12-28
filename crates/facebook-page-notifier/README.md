# symfony-facebook-page-notifier

Port of [symfony/facebook-page-notifier](https://github.com/symfony/facebook-page-notifier)
(pin in `parity/packages.tsv`): the [Facebook Page](https://developers.facebook.com/docs/pages-api/posts/)
chat transport of `php2rs-rustfony-notifier`.

```text
facebook-page://PAGE_ACCESS_TOKEN@default?page_id=PAGE_ID&api_version=v26.0
```

- `FacebookPageTransport` posts a `ChatMessage` to the feed of a Page
  (`POST /{page_id}/feed` of the Graph API, with a Page access token). The
  Graph API does not publish to a personal profile.
- `FacebookPageOptions::link()` adds a URL preview.
- `api_version` is optional (`v26.0`).

Tests: `cargo test -p symfony-facebook-page-notifier` (a mock HTTP client; no
network).
