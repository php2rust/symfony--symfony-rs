<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-slack-notifier

Port of [symfony/slack-notifier](https://github.com/symfony/slack-notifier)
(pin in `parity/packages.tsv`): the [Slack](https://slack.com) chat
transport of `php2rs-rustfony-notifier`.

```text
slack://TOKEN@default?channel=CHANNEL
```

- `SlackTransport` posts a `ChatMessage` as JSON to the Web API
  (`chat.postMessage`, `chat.update` for an update, or
  `chat.scheduleMessage` when the options have `post_at`), with the bot
  or user token as a bearer token. The token must start with `xoxb-`,
  `xoxp-` or `xoxa-2`.
- `SlackSentMessage` is the sent message with the channel id; get it
  from a `SentMessage` with `SlackSentMessage::from_sent` (PHP's
  `instanceof`). `get_update_message()` makes the `ChatMessage` that
  edits it.
- `SlackOptions` holds the message options and the layout blocks (at
  most 50). `UpdateMessageSlackOptions::new()` gives `SlackOptions` that
  update a sent message.
- `block` holds the blocks (`SlackActionsBlock`, `SlackContextBlock`,
  `SlackDividerBlock`, `SlackHeaderBlock`, `SlackImageBlock`,
  `SlackPlainTextInputBlock`, `SlackSectionBlock`) and the elements (`SlackButtonBlockElement`,
  `SlackImageBlockElement`).
- `SlackTransportFactory` creates the transport from a `slack` DSN.

A PHP array can hold a block object; here an array holds values only, so
the "blocks containing 1 divider block" case of `SlackOptionsTest` uses
the block's `toArray()`.

Tests: `cargo test -p symfony-slack-notifier` (a mock HTTP client; no
network).
