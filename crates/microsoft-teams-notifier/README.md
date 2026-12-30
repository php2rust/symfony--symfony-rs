<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-microsoft-teams-notifier

Port of [symfony/microsoft-teams-notifier](https://github.com/symfony/microsoft-teams-notifier)
(pin in `parity/packages.tsv`): the
[Microsoft Teams](https://www.microsoft.com/microsoft-teams) chat transport
of `php2rs-rustfony-notifier`, and its `MessageCard` builders.

```text
microsoftteams://HOST/PATH?QUERY
```

- `MicrosoftTeamsTransport` posts a `ChatMessage` as a JSON `MessageCard`
  to `https://<host><path>` (the options' recipient path, if set). The
  message subject is the card's `text` unless the options give one. A
  status other than 200 or 202 is a `TransportException` with the reply's
  body; the `x-ms-service-request-id` (or `request-id`) header is the sent
  message's id, and a reply without one is an error.
- `MicrosoftTeamsOptions` builds the card: title, text, summary, a hex
  theme color, sections, up to 4 actions and the expected actors.
- `action` holds the card actions (`ActionCard`, `HttpPostAction`,
  `InvokeAddInCommandAction`, `OpenUriAction`), their inputs
  (`DateInput`, `TextInput`, `MultiChoiceInput`) and headers; `section`
  holds `Section` and its activity, fact and image fields.
- `test::action::input::abstract_input_test_case` ports upstream's
  `AbstractInputTestCase` for tests of input types.
- `MicrosoftTeamsTransportFactory` creates the transport from a
  `microsoftteams` DSN; the path is required, and the DSN query is kept
  on the path.

Tests: `cargo test -p symfony-microsoft-teams-notifier` (a mock HTTP
client; no network).
