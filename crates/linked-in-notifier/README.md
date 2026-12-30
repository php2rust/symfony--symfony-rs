<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-linked-in-notifier

Port of [symfony/linked-in-notifier](https://github.com/symfony/linked-in-notifier)
(pin in `parity/packages.tsv`): the [LinkedIn](https://learn.microsoft.com/en-us/linkedin/marketing/community-management/shares/ugc-post-api)
chat transport of `php2rs-rustfony-notifier`.

```text
linkedin://ACCESS_TOKEN:USER_ID@default?author=organization
```

- `LinkedInTransport` posts a `ChatMessage` as a UGC post (JSON, bearer
  token, `X-Restli-Protocol-Version: 2.0.0`) to
  `https://api.linkedin.com/v2/ugcPosts`; the reply's `id` is the sent
  message's id.
- `LinkedInOptions` is the post body; `share::{AuthorShare,
  LifecycleStateShare, ShareContentShare, ShareMediaShare,
  VisibilityShare}` build its parts and check their values (a
  `LogicException` for a value upstream does not allow).
- `LinkedInAuthorType`: the post is by a person (the default) or by an
  organization (`author=organization` in the DSN).
- `LinkedInTransportFactory` creates the transport from a `linkedin` DSN.

Tests: `cargo test -p symfony-linked-in-notifier` (a mock HTTP client; no
network).
