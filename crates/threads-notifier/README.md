<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-threads-notifier

Port of [symfony/threads-notifier](https://github.com/symfony/threads-notifier)
(pin in `parity/packages.tsv`): the [Threads](https://developers.facebook.com/docs/threads/posts/)
chat transport of `php2rs-rustfony-notifier`.

```text
threads://ACCESS_TOKEN@default?user_id=THREADS_USER_ID&api_version=v1.0
```

- `ThreadsTransport` publishes a `ChatMessage` (500 characters at most) as a
  text, image or video post: it creates a media container, waits until the
  container of an image or a video is ready, and publishes it.
- `ThreadsOptions`: `image_url()` or `video_url()` (a public HTTPS URL is
  required), `media_type()`.
- `api_version` is optional (`v1.0`), and so are `poll_attempts` (`30`: how
  many times the container is checked) and `poll_delay` (`2`: the seconds
  between two checks). In Rust, `with_polling()` sets the last two.

Tests: `cargo test -p symfony-threads-notifier` (a mock HTTP client; no
network).
