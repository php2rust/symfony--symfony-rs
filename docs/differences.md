# Differences from PHP

The ports pass the tests of Symfony 8.2.2, but some behaviour is different
from PHP. This page lists each difference that a user of the ports can see.
Approved by the owner on 2026-12-28. Each row has an open issue. A new
difference needs a row, an issue and the owner's approval.

The README of each crate lists differences that are only a different form
of the Rust code. `PLAN.md` ("Decisions for the owner") has the earlier
decisions.

| Component | PHP | This port | Issue |
| --- | --- | --- | --- |
| All | Some error texts end with “, called in FILE on line N” | The text stops before this part | [795](https://github.com/php2rust/symfony--symfony-rs/issues/795) |
| All | PHP writes deprecations and warnings, for example “Array to string conversion” | Most of these warnings are not written. The result is the same | [796](https://github.com/php2rust/symfony--symfony-rs/issues/796) |
| BrowserKit | `insulate()` sends each request in a new PHP process | `insulate()` gives a `LogicException` | [797](https://github.com/php2rust/symfony--symfony-rs/issues/797) |
| Dotenv | `.env.local.php` is PHP code that runs | The file is read as a list of values. Other PHP code in it gives a `LogicException` | [798](https://github.com/php2rust/symfony--symfony-rs/issues/798) |
| AssetMapper | `importmap.php` is PHP code that runs | The file is read as data | [799](https://github.com/php2rust/symfony--symfony-rs/issues/799) |
| AssetMapper | Compilers are created when they are first necessary | Compilers are created together with the compiler service | [800](https://github.com/php2rust/symfony--symfony-rs/issues/800) |
| Clock | All PHP date texts are accepted. `date_parse()` also gives warnings and errors | Texts that the port cannot calculate are refused. The port never gives a wrong date | [801](https://github.com/php2rust/symfony--symfony-rs/issues/801) |
| Clock | A local time in the hour that summer time skips is kept | `setTime()` and `setDate()` refuse it | [802](https://github.com/php2rust/symfony--symfony-rs/issues/802) |
| Config | An import that cannot be read gives a warning, and PHP continues | The port gives an `XmlParsingException` | [803](https://github.com/php2rust/symfony--symfony-rs/issues/803) |
| Console | The process gets a new name with `setProcessTitle()` | The name is only stored | [804](https://github.com/php2rust/symfony--symfony-rs/issues/804) |
| Console | Temporary files of `InputFile` are deleted when the process stops | The program must call `cleanup()` or `cleanup_all()` | [805](https://github.com/php2rust/symfony--symfony-rs/issues/805) |
| Console | A name with letters that are not ASCII is changed in the `rst` descriptions | The `rst` format refuses it. Other formats operate | [806](https://github.com/php2rust/symfony--symfony-rs/issues/806) |
| DoctrineBridge | `resetManager()` gives an exception when a manager cannot be reset | The manager does not change. `try_reset_service()` gives the exception | [807](https://github.com/php2rust/symfony--symfony-rs/issues/807) |
| DoctrineBridge | The proxy cache warmer writes proxy files | No files are written, because the ORM port does not use proxy files | [808](https://github.com/php2rust/symfony--symfony-rs/issues/808) |
| ExpressionLanguage | `range()` stops at the memory limit | `range()` stops at 1,048,576 elements | [809](https://github.com/php2rust/symfony--symfony-rs/issues/809) |
| ExpressionLanguage | A pattern error has the text of PCRE | The error is the same, but its reason has a different text. This also applies to String | [810](https://github.com/php2rust/symfony--symfony-rs/issues/810) |
| Finder | A Finder that is appended can change later | The port keeps a copy | [811](https://github.com/php2rust/symfony--symfony-rs/issues/811) |
| HtmlSanitizer | An application can replace the HTML parser with its own service | This is not possible | [812](https://github.com/php2rust/symfony--symfony-rs/issues/812) |
| HtmlSanitizer | An error in a sanitizer service stops the page | The result is an empty text | [813](https://github.com/php2rust/symfony--symfony-rs/issues/813) |
| Intl | The tools that make new data files are in the package | The tools are not ported. The data files are ported | [814](https://github.com/php2rust/symfony--symfony-rs/issues/814) |
| Lock | A ZooKeeper error text contains the stack trace | The text contains the class and the message | [815](https://github.com/php2rust/symfony--symfony-rs/issues/815) |
| Lock | The ZooKeeper client can move to a different server and has authentication | The client connects again with a new session, without authentication | [816](https://github.com/php2rust/symfony--symfony-rs/issues/816) |
| Messenger | `SigningSerializer` accepts all hash algorithms of PHP | It accepts MD5, SHA-1 and the SHA-2 algorithms | [817](https://github.com/php2rust/symfony--symfony-rs/issues/817) |
| Messenger | Named handler arguments are given by name | They are given by position | [818](https://github.com/php2rust/symfony--symfony-rs/issues/818) |
| Monolog bridge | `ServerLogHandler` connects without a wait | It can wait 100 ms, and it connects only to `tcp://` hosts | [819](https://github.com/php2rust/symfony--symfony-rs/issues/819) |
| Notifier | A failed message keeps the exception object | It keeps the text “class: message” | [820](https://github.com/php2rust/symfony--symfony-rs/issues/820) |
| PasswordHasher | The old hashers accept 60 hash algorithms | They accept MD5, SHA-1 and the SHA-2 algorithms (8 in total) | [821](https://github.com/php2rust/symfony--symfony-rs/issues/821) |
| Profiler | The security panel shows all data of a passport badge | It shows the class and if the badge is resolved | [822](https://github.com/php2rust/symfony--symfony-rs/issues/822) |
| Security CSRF | A session value that is not an array gives an error | The value is replaced | [823](https://github.com/php2rust/symfony--symfony-rs/issues/823) |
| String | Letter groups follow Unicode 15.0 | They follow a newer Unicode version. 95 new characters and some Indic texts are counted differently | [824](https://github.com/php2rust/symfony--symfony-rs/issues/824) |
| VarDumper | `dd()` stops the process. The dump can go to a dump server from an environment variable | `dd()` is not ported. The program must set the dump server | [825](https://github.com/php2rust/symfony--symfony-rs/issues/825) |
| VarDumper | Properties are in the sequence of the class | Private properties come after the others | [826](https://github.com/php2rust/symfony--symfony-rs/issues/826) |
| Yaml | The nesting limit is 128 levels | The limit is the same. A debug build needs a larger thread stack near 256 levels | [827](https://github.com/php2rust/symfony--symfony-rs/issues/827) |
| Twig bridge | A form can contain bytes that are not UTF-8 | Such bytes are replaced with U+FFFD | [828](https://github.com/php2rust/symfony--symfony-rs/issues/828) |

## New with Symfony 8.2

| Component | PHP | This port | Issue |
| --- | --- | --- | --- |
| All bundles | PHP finds each class and its attributes in the class files | The application declares its classes in a class registry | [829](https://github.com/php2rust/symfony--symfony-rs/issues/829) |
| Kernel | The container is written to PHP files, and bundles can be lazy | The container stays in memory, and no bundle is lazy | [830](https://github.com/php2rust/symfony--symfony-rs/issues/830) |
| Kernel | A test can send a request in a new PHP process | This is refused | [797](https://github.com/php2rust/symfony--symfony-rs/issues/797) |
| ExpressionLanguage | Compiled expressions are written as PHP files at warm-up | The expressions are only checked at warm-up, and evaluated later | [831](https://github.com/php2rust/symfony--symfony-rs/issues/831) |
| Routing, JsonStreamer | Compiled routes and streamers are PHP files that run | They are kept in memory. A streamer file is written, but it does not run | [832](https://github.com/php2rust/symfony--symfony-rs/issues/832) |
| Cache | Cache files hold all PHP values | An enum case must be declared first | [833](https://github.com/php2rust/symfony--symfony-rs/issues/833) |
| Cache | APCu is put before the system cache | It is not used | [834](https://github.com/php2rust/symfony--symfony-rs/issues/834) |
| Cache | `prune()` of Redis tag pools and MongoDB pools gives an exception | It gives `false` | [835](https://github.com/php2rust/symfony--symfony-rs/issues/835) |
| HttpClient | The PSR-18 and HTTPlug clients accept each PSR-17 factory | They use only the factory of Nyholm | [836](https://github.com/php2rust/symfony--symfony-rs/issues/836) |
| HttpKernel | The parts of a streamed JSON answer are made while they are sent | All parts are made before the first one is sent | [837](https://github.com/php2rust/symfony--symfony-rs/issues/837) |
| Runtime, KernelBrowser | The garbage collector removes cycles of objects | Rust has no garbage collector | [838](https://github.com/php2rust/symfony--symfony-rs/issues/838) |
| Validator | A limit with a very large exponent uses all memory | The value stays as it is | [839](https://github.com/php2rust/symfony--symfony-rs/issues/839) |
| Form, Intl | Names can be sorted under the locale `en_US_POSIX` | Intl refuses it. Form uses the general sequence | [840](https://github.com/php2rust/symfony--symfony-rs/issues/840) |
| Workflow | The workflow of an object that has none gives an `\Error` | The program stops with a panic | [841](https://github.com/php2rust/symfony--symfony-rs/issues/841) |
| Messenger | `--concurrency` starts child processes | It uses threads. The console command in a container cannot do it | [842](https://github.com/php2rust/symfony--symfony-rs/issues/842) |
| Messenger | Signals of the operating system stop the worker | The port handles only its own signals, between two messages | [722](https://github.com/php2rust/symfony--symfony-rs/issues/722) |
| Messenger | `all()` of a transport reads one message after the other | It gives a list. `all_lazily()` reads one after the other | [843](https://github.com/php2rust/symfony--symfony-rs/issues/843) |
| Messenger, AMQP | Connections can be persistent | They are not persistent | [844](https://github.com/php2rust/symfony--symfony-rs/issues/844) |
| Messenger, MongoDB | The client has authentication, TLS and `mongodb+srv://` | These are not available. This is also issue 729 | [729](https://github.com/php2rust/symfony--symfony-rs/issues/729) |
| Scheduler | All old stamps with a trigger can be read again | Only two trigger types can be read again | [845](https://github.com/php2rust/symfony--symfony-rs/issues/845) |
| Translation | HtmlTranslator accepts East Asian character sets | It refuses them | [846](https://github.com/php2rust/symfony--symfony-rs/issues/846) |
| Translation | XLIFF files can use `xsi:type` with a type of the schema | Such a file is refused | [847](https://github.com/php2rust/symfony--symfony-rs/issues/847) |
| Security | Encrypted OIDC tokens can use RSA-OAEP keys | They are refused, because the Rust `rsa` library has an open security advisory (RUSTSEC-2023-0071) | [848](https://github.com/php2rust/symfony--symfony-rs/issues/848) |
| Security | A wrong RSASSA-PSS signature gives an exception | It is refused as a wrong signature | [849](https://github.com/php2rust/symfony--symfony-rs/issues/849) |
| SecurityBundle | An error in a success handler shows when the firewall is made | It shows when the handler is used | [850](https://github.com/php2rust/symfony--symfony-rs/issues/850) |
| SecurityBundle | `security:oidc:generate-token` is a command of the application | It is not in the container. This is a gap | [851](https://github.com/php2rust/symfony--symfony-rs/issues/851) |
| Mailer | An S/MIME or PGP service needs the `openssl` extension | The port always has it | [852](https://github.com/php2rust/symfony--symfony-rs/issues/852) |
| Mailer | Old API transports send a body that is a stream | They leave it out. The five new ones refuse it | [853](https://github.com/php2rust/symfony--symfony-rs/issues/853) |
| Mailer, Scaleway | The webhook accepts each certificate that OpenSSL accepts | It accepts only RSA certificates | [854](https://github.com/php2rust/symfony--symfony-rs/issues/854) |
| Notifier, Firebase | Each key that OpenSSL accepts can be used | Only RSA keys as PEM text can be used | [855](https://github.com/php2rust/symfony--symfony-rs/issues/855) |
| Notifier | The JoliNotif and Mercure bridges are available | They are not ported (issue 779) | [779](https://github.com/php2rust/symfony--symfony-rs/issues/779) |
| Twig bridge | NotificationEmail has compiled templates | The templates are absent (issue 793) | [793](https://github.com/php2rust/symfony--symfony-rs/issues/793) |
| TwigBundle | A lazy extension is made at its first use | It is made with the Twig environment | [856](https://github.com/php2rust/symfony--symfony-rs/issues/856) |
| Profiler | The voters and the decision log get their final form late | They get it when the data is collected | [857](https://github.com/php2rust/symfony--symfony-rs/issues/857) |
| DoctrineBridge | `EntityExists` checks that the repository method exists | It also accepts the magic `findBy…` methods | [858](https://github.com/php2rust/symfony--symfony-rs/issues/858) |
| KeyManagement, KMIP | TLS comes from OpenSSL | TLS comes from rustls. A server that has only CBC ciphers is refused | [859](https://github.com/php2rust/symfony--symfony-rs/issues/859) |
| KeyManagement, Google | Each key that OpenSSL accepts can be used | Only RSA keys as PEM text can be used | [860](https://github.com/php2rust/symfony--symfony-rs/issues/860) |
| Tui | A widget with a wrong default key gives an exception | The key never matches | [861](https://github.com/php2rust/symfony--symfony-rs/issues/861) |
| Yaml | A schema is read from the vendor directory | The schemas of the components are in the program | [862](https://github.com/php2rust/symfony--symfony-rs/issues/862) |
| Console | A command can start itself again in its own run | This is not possible | [863](https://github.com/php2rust/symfony--symfony-rs/issues/863) |

## Gaps

These gaps need no approval: the port can get them later.

| Issue | Gap |
| --- | --- |
| [864](https://github.com/php2rust/symfony--symfony-rs/issues/864) | DependencyInjection: the Twig caches, `NotifierHandler`, the browser services of the tests and `ErrorHandlerConfigurator` have no constructor in the container |
| [793](https://github.com/php2rust/symfony--symfony-rs/issues/793) | Twig bridge: the templates of NotificationEmail are absent |
| [779](https://github.com/php2rust/symfony--symfony-rs/issues/779) | Notifier: the JoliNotif and Mercure bridges are not ported |
| [747](https://github.com/php2rust/symfony--symfony-rs/issues/747) | Cache: the `ssl` options have no effect on Redis connections |
| [738](https://github.com/php2rust/symfony--symfony-rs/issues/738) | Cache: a Sentinel does not operate with the Predis client |
| [737](https://github.com/php2rust/symfony--symfony-rs/issues/737) | String: only some encodings can be converted |
| [736](https://github.com/php2rust/symfony--symfony-rs/issues/736) | HttpClient: certificate information and HTTP/2 push are missing |
| [735](https://github.com/php2rust/symfony--symfony-rs/issues/735) | Transliterator: filters and the reverse direction are refused |
| [734](https://github.com/php2rust/symfony--symfony-rs/issues/734) | Filesystem: only `file://` paths are accepted |
| [733](https://github.com/php2rust/symfony--symfony-rs/issues/733) | ErrorHandler: the error page shows no code |
| [729](https://github.com/php2rust/symfony--symfony-rs/issues/729) | Lock: MongoDB has no authentication and no TLS |
| [728](https://github.com/php2rust/symfony--symfony-rs/issues/728) | Lock: the semaphore store is not available |
| [727](https://github.com/php2rust/symfony--symfony-rs/issues/727) | Cache: Memcached, Couchbase and PDO connections cannot be services |
| [726](https://github.com/php2rust/symfony--symfony-rs/issues/726) | Cache: the PDO adapter operates only with SQLite |
| [725](https://github.com/php2rust/symfony--symfony-rs/issues/725) | Relay connections are not supported |
| [724](https://github.com/php2rust/symfony--symfony-rs/issues/724) | PasswordHasher: DES and `$2x$` hashes are not supported |
| [723](https://github.com/php2rust/symfony--symfony-rs/issues/723) | Mime: some files get a different MIME type |
| [722](https://github.com/php2rust/symfony--symfony-rs/issues/722) | Console: signals from other processes do not reach the handlers |
