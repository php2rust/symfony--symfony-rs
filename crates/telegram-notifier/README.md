<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-telegram-notifier

Port of [symfony/telegram-notifier](https://github.com/symfony/telegram-notifier)
(pin in `parity/packages.tsv`): the [Telegram](https://telegram.org) chat
transport of `php2rs-rustfony-notifier`, through the Bot API.

```text
telegram://TOKEN@default?channel=CHAT_ID&ssl=false
```

- `TelegramTransport` posts a `ChatMessage` to
  `https://api.telegram.org/bot<TOKEN>/<method>`. The method comes from the
  options: `sendMessage` by default, `editMessageText`,
  `editMessageMedia`, `editMessageCaption`, `answerCallbackQuery`, `sendPhoto`, `sendLocation`, `sendAudio`,
  `sendDocument`, `sendVideo`, `sendAnimation`, `sendVenue`,
  `sendContact` or `sendSticker`. More than one of these options is a
  `MultipleExclusiveOptionsUsedException`. In `MarkdownV2` mode (the
  default) the reserved characters outside the markup are escaped.
  Uploaded files (`upload_photo()` and the other `upload_*()` setters) go
  as a `multipart/form-data` body; all other requests are JSON.
  `ssl=false` (or the older `sslmode=disable`) sends over plain HTTP. Errors never show the token.
- `TelegramOptions` and the `reply::markup` builders (`InlineKeyboardMarkup`,
  `ReplyKeyboardMarkup`, `ReplyKeyboardRemove`, `ForceReply` and their
  buttons) make the request options.
- `TelegramTransportFactory` creates the transport from a `telegram` DSN.
  The token is the DSN's `user:password`.

Tests: `cargo test -p symfony-telegram-notifier` (a mock HTTP client; no
network). The upload tests write the 70-byte PNG fixture to a temporary
file.
