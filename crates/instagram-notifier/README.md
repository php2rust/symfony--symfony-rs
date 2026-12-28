# symfony-instagram-notifier

Port of [symfony/instagram-notifier](https://github.com/symfony/instagram-notifier)
(pin in `parity/packages.tsv`): the [Instagram](https://developers.facebook.com/docs/instagram-platform/instagram-api-with-instagram-login/content-publishing)
chat transport of `php2rs-rustfony-notifier`.

```text
instagram://ACCESS_TOKEN@default?user_id=IG_USER_ID&api_version=v22.0
```

- `InstagramTransport` publishes a `ChatMessage` as an image feed post or a
  Reel: it creates a media container, waits until the container is ready,
  and publishes it.
- `InstagramOptions`: `image_url()` or `video_url()` (a public HTTPS URL is
  required), `share_to_feed()`, `media_type()`.
- `api_version` is optional (`v22.0`), and so are `poll_attempts` (`45`:
  how many times the container is checked) and `poll_delay` (`2`: the
  seconds between two checks). In Rust, `with_polling()` sets the last two.

Tests: `cargo test -p symfony-instagram-notifier` (a mock HTTP client; no
network).
