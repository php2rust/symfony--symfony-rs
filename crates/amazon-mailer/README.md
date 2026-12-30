<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-amazon-mailer

Port of [symfony/amazon-mailer](https://github.com/symfony/amazon-mailer)
(pin in `parity/packages.tsv`; its v8.1.14 tree is the same as the
monorepo's `Mailer/Bridge/Amazon` at v8.1.15): the Amazon SES transports
of `php2rs-rustfony-mailer`. The SES client is the Rust port of async-aws/ses
([php2rust/async-aws--aws-rs](https://github.com/php2rust/async-aws--aws-rs)).

```text
ses+api://ACCESS_KEY:SECRET_KEY@default[?region=REGION&session_token=TOKEN]
ses+https://ACCESS_KEY:SECRET_KEY@default[?region=REGION&session_token=TOKEN]
ses://ACCESS_KEY:SECRET_KEY@default
ses+smtp://USERNAME:PASSWORD@default[?region=REGION&require_tls=1&ping_threshold=10]
ses+smtps://USERNAME:PASSWORD@default
```

| PHP | Rust |
| --- | --- |
| `SesHttpAsyncAwsTransport` | the same: the raw message through `SesClient::send_email()`; `X-SES-CONFIGURATION-SET`, `X-SES-SOURCE-ARN`, `X-SES-LIST-MANAGEMENT-OPTIONS` and `MetadataHeader`s become request fields, and metadata headers leave the raw message |
| `SesApiAsyncAwsTransport` | the same (`Deref` to `SesHttpAsyncAwsTransport`): the simple message of an `Email` without attachments, else the raw message |
| `SesSmtpTransport` | the same (`Deref` to `EsmtpTransport`); `with_credentials()` is the constructor with its defaults; `add_ses_headers()` is public for upstream's `ReflectionMethod` test |
| `SesTransportFactory` | the same |
| `HttpTransportException` of an SES error or a network failure | symfony-mailer's `Error` of class `HttpTransportException`, with upstream's messages; another async-aws exception keeps its class |
| `assertEquals()` on two API or HTTP transports | `PartialEq`: the same client configuration and HTTP client |

What differs from PHP:

- `getRecipients()` of the API transport leaves out the envelope's
  `Address` objects that are the email's `Cc` and `Bcc` objects. Rust
  addresses have no identity, so these are the `Cc` and `Bcc` entries of
  an envelope that takes its recipients from the message
  (`Envelope::recipients_from_message()`).
- SES takes strings: a subject, body or header value that is not UTF-8 is
  sent with U+FFFD in place of the bad bytes (PHP's `json_encode()` fails
  on it).
- A `RemoteTemplateEmail` is sent with the template of the provider.
- `X-SES-TENANT` is supported, also with the `tenant` DSN option.

## Tests

`tests/` holds the 32 upstream tests (no n/a, none pending). They run the
SES client over a `MockHttpClient`; no network.
