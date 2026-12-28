# symfony-google-chat-notifier

Port of [symfony/google-chat-notifier](https://github.com/symfony/google-chat-notifier)
(pin in `parity/packages.tsv`): the [Google Chat](https://chat.google.com)
transport of `php2rs-rustfony-notifier`.

```text
googlechat://ACCESS_KEY:ACCESS_TOKEN@default/SPACE[?thread_key=THREAD_KEY]
```

- `GoogleChatTransport` posts a `ChatMessage` as JSON to
  `https://chat.googleapis.com/v1/spaces/SPACE/messages` (key and token in
  the query; a thread key replies in that thread). The message id is the
  API's `name`. Its errors do not keep the HTTP client's exception, whose
  message has the URL with the credentials.
- `GoogleChatOptions` sets the text, the cards (v2) and the thread key, or
  is made from a notification or a message.
- `GoogleChatTransportFactory` creates the transport from a `googlechat`
  DSN.

Tests: `cargo test -p symfony-google-chat-notifier` (a mock HTTP client; no
network).
