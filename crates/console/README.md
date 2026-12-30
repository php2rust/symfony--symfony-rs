<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# Symfony Console (subset)

A port of parts of `symfony/console` v8.2.2 (`a4d1531d`): first the parts
that the symfony-rs Yaml and Dotenv commands use, then what the Doctrine ORM
console commands need. MIT; Symfony source and tests copyright Fabien
Potencier. Unofficial, not affiliated with or endorsed by Symfony. "PLAN.md" and milestone names (M1-B, M7) below
refer to the symfony-rs plan, where this crate came from.

| Contract | Source | Evidence |
|---|---|---|
| Style tags (`<info>`, inline `fg`/`bg`/`href`/`options`, `</>`), escaping, nesting, decoration on and off, wrapping to a width by graphemes | `Formatter/OutputFormatter.php` | OutputFormatterTest (29 of 29) |
| Styles: colors, bright colors, hex colors by color mode, options, hyperlinks (not on JetBrains JediTerm, old Konsole or IDEA) | `Formatter/OutputFormatterStyle.php`, `Color.php`, `Output/AnsiColorMode.php` | OutputFormatterStyleTest (6 of 6), ColorTest (4 of 4), AnsiColorModeTest (5 of 5) |
| The null formatter and style (format nothing, keep no style) | `Formatter/NullOutputFormatter.php`, `Formatter/NullOutputFormatterStyle.php` | NullOutputFormatterTest (6 of 6), NullOutputFormatterStyleTest (4 of 4) |
| ConsoleLogger: PSR-3 levels to verbosities and formats, the error output of a `ConsoleOutput` for error levels, `hasErrored()`, context interpolation | `Logger/ConsoleLogger.php` | ConsoleLoggerTest (9 of 10, 1 `n/a`: psr-log's levels are a closed enum) |
| Completion outputs for bash, fish and zsh | `Completion/Output/*.php` | BashCompletionOutputTest, FishCompletionOutputTest, ZshCompletionOutputTest (2 of 2 each) |
| The `_complete` command: the API version check, the shell's completion output (bash, fish, zsh and added ones), the completion input bound to the application's and then the command's definition, command names (shortcut names expanded), option names, the command's own suggestions or the application's | `Command/CompleteCommand.php` | CompleteCommandTest (10 of 10), DumpCompletionCommandTest (1 of 1) |
| The `completion` command: upstream's bash, fish and zsh scripts with the program's name and the API version, the shell guessed from `SHELL`, the message for another shell, `--debug` (tails the completion log) | `Command/DumpCompletionCommand.php`, `Resources/completion.*` | DumpCompletionCommandTest (1 of 1); the scripts, the guessed shell and the messages: `tests/complete_command.rs` |
| Style stack: push, pop, pop to a matching style, nesting errors | `Formatter/OutputFormatterStyleStack.php` | OutputFormatterStyleStackTest (5 of 5) |
| Output: verbosity levels and per-message verbosity, `OUTPUT_NORMAL` / `RAW` / `PLAIN` (PHP's `strip_tags()` written from the manual), decoration, buffered and stream outputs, color support detection (`NO_COLOR`, `FORCE_COLOR`, TTY, `TERM`) | `Output/Output.php`, `Output/StreamOutput.php`, `Output/BufferedOutput.php` | OutputTest (11 of 11), StreamOutputTest (7 of 9, 2 `n/a`); `strip_tags()` on 6,137 calls recorded from PHP |
| `CombinedOutput`: one message to several outputs, each with its verbosity and formatter | `Output/CombinedOutput.php` | CombinedOutputTest (13 of 13) |
| Signals: the registry of handlers and their previous handlers, alarms during a handler | `SignalRegistry/SignalRegistry.php` | SignalRegistryTest (15 of 17, 2 `n/a`) |
| Input: arguments and options (modes, defaults, shortcuts, negation, suggested values, deprecations), definitions and synopsis, ArrayInput and ArgvInput parsing (tokens from a list or `$_SERVER['argv']`), `getFirstArgument()`, `hasParameterOption()` / `getParameterOption()`, `getRawTokens()`, `__toString()`, `unparse()`; CompletionInput: tokens from a list or a string, what is being completed | `Input/*.php`, `Completion/CompletionInput.php`, `Completion/CompletionSuggestions.php`, `Completion/Suggestion.php` | InputArgumentTest (15 of 15), InputOptionTest (24 of 24), InputDefinitionTest (33 of 33), InputTest (11 of 12), ArrayInputTest (8 of 8), ArgvInputTest (24 of 24), CompletionInputTest (5 of 5) |
| Color mode from `COLORTERM` / `TERM`; width and height from `COLUMNS` / `LINES`, else `stty -a` | `Terminal.php` | Formatter tests; `stty` parsing unit test |
| `Helper::width()`, `length()`, `substr()`, `removeDecoration()`, `formatTime()`, `formatMemory()` | `Helper/Helper.php` | HelperTest (3 of 3); the formatter and style tests; `formatMemory()` through FrameworkBundle's AboutCommandTest |
| Trees: `TreeNode` (string and callable children, `fromValues()` from nested arrays), `TreeStyle` (default, box, double box, compact, light, minimal, rounded, custom prefixes), `TreeHelper::createTree()` and `render()` with cycle detection | `Helper/TreeHelper.php`, `Helper/TreeNode.php`, `Helper/TreeStyle.php` | TreeHelperTest (18 of 18), TreeNodeTest (5 of 5), TreeStyleTest (8 of 8). PHP renders through `RecursiveTreeIterator`; `TreeStyle::prefix()` builds the same prefixes |
| Progress bars (formats and their `_nomax` variants, placeholders and custom formatters, `sprintf()` specs, redraw frequency and throttling, multi-line formats, narrow terminals, `iterate()`, the OSC 9;4 taskbar progress with `pauseAll()`/`resumeAll()`, which `QuestionHelper::ask()` calls) and progress indicators, on a shared output (`SharedOutput`); console sections (`ConsoleSectionOutput`: clear, overwrite, maximum height, several sections on one stream, a question asked in a section) | `Helper/ProgressBar.php`, `Helper/ProgressIndicator.php`, `Output/ConsoleSectionOutput.php` | ProgressBarTest (102 of 102), ProgressIndicatorTest (13 of 13), ConsoleSectionOutputTest (30 of 30), on a mocked clock as upstream's `time-sensitive` group. `memory_get_usage(true)` (the `%memory%` placeholder) reports 0 |
| Commands: name, aliases and hidden flag from the name or `#[AsCommand]` (as a value), description, help and `getProcessedHelp()`, usages, synopsis, definition and its merge with the application's, `run()` (bind, `initialize()`, `interact()` when interactive, validate, code or `execute()`), `complete()`, helpers, code from a closure or an object's method with the method- and class-level attribute rules | `Command/Command.php`, `Command/InvokableCommand.php` (plain callables), `Attribute/AsCommand.php` | CommandTest (40 of 43, 3 `n/a`) |
| Running programs: `ProcessHelper::run()`, `mustRun()`, `wrapCallback()` (the command, its output and its result shown by `DebugFormatterHelper` from the verbosity on; the caller's callback; a `Process` with an environment), on symfony-process | `Helper/ProcessHelper.php`, `Helper/DebugFormatterHelper.php` | ProcessHelperTest (2 of 2, 14 data sets), with a shell stand-in for `php` (`tests/Fixtures/process/php`, PLAN.md decision 29) |
| `InputAwareInterface` and `InputAwareHelper`: `doRunCommand()` gives the input to the input-aware helpers of the command's helper set (a copy, given again by `Command::run()` after binding and after `interact()`) | `Input/InputAwareInterface.php`, `Helper/InputAwareHelper.php`, `Application.php` | input_aware_helper (2; no upstream test) |
| Helper sets and the formatter helper (`formatSection()`, `formatBlock()`, `truncate()`) | `Helper/HelperSet.php`, `Helper/HelperInterface.php`, `Helper/FormatterHelper.php` | HelperSetTest (5 of 5), FormatterHelperTest (9 of 9) |
| StringInput's tokens; NullOutput | `Input/StringInput.php`, `Output/NullOutput.php` | StringInputTest (3 of 3), NullOutputTest (10 of 11, 1 `n/a`); 3,015 `stripcslashes()` calls and 4,000 tokenized strings recorded from PHP |
| Application's registry: `addCommand()`, `register()`, `get()`, `has()`, `all()`, `find()` with abbreviations, case fallback, ambiguity and alternatives, `getNamespaces()`, `findNamespace()`, a command loader, the default definition and helper set, the name and version, `setDefaultCommand()`, `complete()`; ContainerCommandLoader over a PSR-11 container | `Application.php`, `CommandLoader/CommandLoaderInterface.php`, `CommandLoader/FactoryCommandLoader.php`, `CommandLoader/ContainerCommandLoader.php` | ApplicationTest (143 of 153, 7 `n/a`; 7 of them, an application with a container, in symfony-console-dependency-injection), FactoryCommandLoaderTest (4 of 4), ContainerCommandLoaderTest (4 of 4, in symfony-console-dependency-injection: it uses a real `ServiceLocator`); 2,790 `find()` / `findNamespace()` calls and 8,000 `levenshtein()`, `strnatcasecmp()` and `<=>` calls recorded from PHP |
| Running: `run()` (catching exceptions and errors, exit codes, `SHELL_VERBOSITY` set and restored, auto exit), `doRun()` (`--version`, `--help`, the default command, running a single alternative after a question), `doRunCommand()` with the `console.command`, `console.error` and `console.terminate` events, `configureIO()`, `renderThrowable()` (wrapping by width, previous exceptions, the synopsis); ConsoleOutput and its error output; ApplicationTester (`capture_stderr_separately` too) | `Application.php`, `Event/ConsoleEvent.php`, `Event/ConsoleCommandEvent.php`, `Event/ConsoleErrorEvent.php`, `Event/ConsoleTerminateEvent.php`, `Output/ConsoleOutput.php`, `Output/ConsoleOutputInterface.php`, `Tester/ApplicationTester.php` | The ApplicationTest tests above, ApplicationTesterTest (8 of 8), ConsoleOutputTest (5 of 5) |
| Wrapping text to a width without cutting style tags or (by default) URLs | `Helper/OutputWrapper.php` | OutputWrapperTest (11 of 14, 3 `n/a`); 2,500 `wrap()` calls recorded from PHP |
| Tables: headers (one or several rows), rows, separators, TableCell colspan and rowspan, multi-line cells, cell styles and alignment, the seven styles and custom ones, column styles, minimum and maximum widths, header and footer titles, horizontal and vertical orientation, `appendRow()` on a console section | `Helper/Table.php`, `Helper/TableStyle.php`, `Helper/TableCell.php`, `Helper/TableCellStyle.php`, `Helper/TableSeparator.php`, `Helper/TableRows.php` | TableTest (70 of 70), TableStyleTest (3 of 3), TableCellStyleTest (1 of 1); 1,500 generated tables recorded from PHP |
| SymfonyStyle: blocks (success, error, warning, note, info, caution, comment, custom), outline blocks, title, section, listing, text, table, horizontal table, definition list, new lines and the blank lines it puts between them, trees, progress bars (`progressStart()`, `progressIterate()`, shade characters), questions in a console section; tables and trees on a new section of a `ConsoleOutput` (`ConsoleOutput::section()`) | `Style/SymfonyStyle.php`, `Style/OutputStyle.php`, `Output/TrimmedBufferOutput.php`, `Output/ConsoleOutput.php` | SymfonyStyleTest (27 of 29, 2 `n/a`) and all its output fixtures |
| GitHub Actions annotations | `CI/GithubActionReporter.php` | GithubActionReporterTest (2 of 2) |
| GitLab Code Quality reports; command invocations as shell text (`%command.invocation%` in help texts); path completion in `CompletionSuggestions` | `CI/GitlabCiReporter.php`, `Helper/CommandInvocation.php`, `Completion/CompletionSuggestions.php` | GitlabCiReporterTest, CommandInvocationTest |
| Command trees: `docker compose up` runs `docker:compose:up`, the options of the commands on the way, `CommandChain`, group commands, `Command::setIgnoreExtraArguments()` | `Application.php`, `CommandChain.php` | ApplicationCommandTreeTest (1 `n/a`), CommandChainTest |
| Deprecated and hidden options (`DEPRECATED`, `HIDDEN`), `InputInterface::getUnparsedTokens()` | `Input/*.php` | InputOptionTest, ArgvInputTest, ArrayInputTest |
| Input files of a list or variadic parameter; the item type of an array from the declared PHPDoc | `Input/File/InputFileType.php`, `Attribute/Reflection/DocBlockTypeResolver.php` | InputFileTypeTest, DocBlockTypeResolverTest |
| Event names and `ConsoleEvents::ALIASES`; `#[AsTargetedValueResolver]` (its name) | `ConsoleEvents.php`, `Attribute/AsTargetedValueResolver.php` | ConsoleEventsTest (1 of 1, in symfony-console-dependency-injection: aliased events reach a subscriber registered by event class) and its ConsoleBundle cases |
| CommandTester's `execute()` and display, `setInputs()` (an in-memory input stream), `capture_stderr_separately` (`set_capture_stderr_separately()`: a ConsoleOutput over memory streams, `getErrorOutput()`); `run()` with an ExecutionResult over a TestOutput (output, error output and display); a ConsoleOutput's questions go to its error output; CommandCompletionTester | `Tester/CommandTester.php`, `Tester/TesterTrait.php`, `Tester/ExecutionResult.php`, `Output/TestOutput.php`, `Output/CombinedOutput.php`, `Tester/CommandCompletionTester.php` | CommandTesterTest (44 of 44: `execute()`, `setInputs()`, `run()`, invokable commands, and lazy `write_iterable()` messages) and through CommandTest |
| The tester constraints `CommandIsSuccessful`, `CommandFailed`, `CommandIsInvalid` (with PHPUnit's `evaluate()` as a trait method) | `Tester/Constraint/*.php` | CommandIsSuccessfulTest, CommandFailedTest, CommandIsInvalidTest (2 of 2 each) |
| Questions: plain, choice (single and multiple, associative, the default validator and its errors) and confirmation questions, defaults, validators and attempts, normalizers, trimming, hidden answers, multi-line answers (up to Ctrl+D), timeouts on a terminal, autocompletion with `stty` (arrows, Tab, backspace, escape sequences, multi-byte characters); the Symfony style's prompts and error blocks; `SymfonyStyle::ask()`, `askHidden()`, `confirm()`, `choice()`, `askQuestion()` | `Helper/QuestionHelper.php`, `Helper/SymfonyQuestionHelper.php`, `Helper/TerminalInputHelper.php`, `Question/Question.php`, `Question/ChoiceQuestion.php`, `Question/ConfirmationQuestion.php`, `Input/StreamableInputInterface.php`, `Exception/MissingInputException.php` | QuestionHelperTest (47 of 51, 1 `n/a`), SymfonyQuestionHelperTest (15 of 15), QuestionTest (26 of 26), ChoiceQuestionTest (8 of 8), ConfirmationQuestionTest (1 of 1); the autocomplete tests need `stty` (a terminal), as upstream's do |
| File questions: `FileQuestion` (paste and path flags, not trimmable), `FileInputHelper` (bracketed paste mode, paste markers split across reads, the 16 MiB cap, kitty and iTerm2 pasted images, a typed path; the file shown as a link without terminal control bytes, with MIME type and size when very verbose, and a thumbnail), `QuestionHelper` asking one, `SymfonyStyle::askFile()`; the Kitty Graphics and iTerm2 inline image protocols (detect, chunked decode, encode); `Terminal::supportsKittyGraphics()`, `supportsITerm2Images()`, `supportsImageProtocol()` and their setters; the terminal size from `COLUMNS`/`LINES` and the color mode | `Question/FileQuestion.php`, `Helper/FileInputHelper.php`, `Terminal/Image/*.php`, `Terminal.php` | FileQuestionTest (7 of 7), FileInputHelperTest (15 of 15), KittyGraphicsProtocolTest (19 of 19), ITerm2ProtocolTest (18 of 18), TerminalTest (9 of 10, 1 n/a) |
| Question constraints: `Question::setConstraints()`/`getConstraints()` (opaque constraints, made by symfony-validator's `console` feature), `#[Ask(constraints: ...)]`, `QuestionHelper($dispatcher)` dispatching `QuestionAnsweredEvent` (its first violation is the error), and without a dispatcher the validator `register_constraint_validator()` installs | `Question/Question.php`, `Event/QuestionAnsweredEvent.php`, `Helper/QuestionHelper.php`, `Attribute/Ask.php` | QuestionHelperTest's 4 constraint tests, FileQuestionTest::testSupportsConstraints, InvokableCommandTest::testAskWithInputFileAndConstraints (symfony-validator `console_question` as dev-dependency) |
| `SingleCommandApplication`: a command that runs as an application of its own (`setVersion()`, `setAutoExit()`; the command name becomes `$_SERVER['argv'][0]` and the single default command); the subclass is a wrapped `CommandHandler`, and the running command moves into the application for the run and back | `SingleCommandApplication.php` | SingleCommandApplicationTest (1 of 1) |
| Input files: `InputFile::fromData()` (a 0600 temporary file `symfony_input_<16 hex>[.format]`) and `fromPath()` (quotes, `file://` URLs and backslash escapes removed), MIME type and extension (symfony/mime's `MimeTypes` when one is registered with `set_mime_types`, else finfo's libmagic rules and upstream's extension list), move and copy, cleanup of temporary files, contents, human-readable size, `InvalidFileException` messages without terminal control bytes; the input-file value resolver in the default resolvers | `Input/File/InputFile.php`, `Exception/InvalidFileException.php`, `ArgumentResolver/ValueResolver/InputFileValueResolver.php` | InputFileTest (29 of 30), InputFileValueResolverTest (11 of 11) |
| Invokable commands: a callable's parameters with `#[Argument]` and `#[Option]` become the definition (names from the parameter, kebab-case options, types, defaults, nullable and variadic parameters, backed enums, suggested values, all the definition errors); the input, output, `SymfonyStyle`, `Cursor`, Application and Command are injected; values pass PHP's weak-mode parameter coercion; a non-integer result is a TypeError. The ArgumentResolver with the backed enum, builtin type, date (`#[MapDateTime]`, an optional PSR-20 clock), default and variadic value resolvers, and the service value resolver (the command's service locator, or a service of the parameter's class, from any PSR-11 container); an Application can hold its own resolver; `#[MapInput]` (an input class's properties with `#[Argument]`, `#[Option]` or a nested `#[MapInput]` join the definition; the map-input value resolver builds the object, with an optional validator: `InputValidationFailedException` with the violations; symfony-validator's adapter is behind its `console` feature; the input class is declared with `register_input_class`); the interactive attributes when the input is interactive: `#[Ask]` (text, hidden, confirmation for `bool`, file for `InputFile`, repeated for `array`, backed-enum normalizer) and `#[AskChoice]` (explicit, callable or enum choices; multiselect for `array`) on an argument parameter or a `#[MapInput]` property, and `#[Interact]` methods of the command's or the input class's methods (declared as `ClassMethod`s), with their parameters resolved; the traceable argument and value resolvers (`command.get_arguments` and `<resolver>::resolve` stopwatch events) | `Command/InvokableCommand.php`, `Attribute/{Argument,Option,ValueResolver,MapDateTime,MapInput,Ask,AskChoice,Interact,InteractiveAttributeInterface}.php`, `Interaction/Interaction.php`, `Attribute/Reflection/ReflectionMember.php`, `ArgumentResolver/ArgumentResolver.php`, `ArgumentResolver/ValueResolver/{BackedEnum,BuiltinType,DateTime,Default,MapInput,Service,Variadic}ValueResolver.php`, `ArgumentResolver/TraceableArgumentResolver.php`, `ArgumentResolver/ValueResolver/TraceableValueResolver.php` | InvokableCommandTest (56 of 56), TraceableArgumentResolverTest (2 of 2), BackedEnumValueResolverTest (11 of 11), BuiltinTypeValueResolverTest (12 of 12), DateTimeValueResolverTest (22 of 22), ServiceValueResolverTest (9 of 9), MapInputValueResolverTest (11 of 11), DefaultValueResolverTest (4 of 4), VariadicValueResolverTest (7 of 7) |
| Cursor movements, clearing, saving and restoring, the current position | `Cursor.php` | CursorTest (17 of 17) |
| `Terminal::hasSttyAvailable()` | `Terminal.php` | Through QuestionHelperTest |
| Describing arguments, options, definitions, commands and applications in the `txt`, `xml` (as `DOMDocument::saveXML()` formats it), `json`, `md` and `rst` formats; ApplicationDescription (sorting, namespaces, aliases, hidden commands); DescriptorHelper; the `list` and `help` commands with their completions; `doRun()` listing a namespace's commands | `Descriptor/*.php`, `Helper/DescriptorHelper.php`, `Command/ListCommand.php`, `Command/HelpCommand.php` | TextDescriptorTest (8 of 8), JsonDescriptorTest, MarkdownDescriptorTest, ReStructuredTextDescriptorTest and XmlDescriptorTest (6 of 6, 6 of 6, 6 of 6, 7 of 7) with upstream's fixture files, ApplicationDescriptionTest (1 of 1), DescriptorHelperTest (1 of 1), ListCommandTest (8 of 8), HelpCommandTest (6 of 6), and the ApplicationTest tests that run `list` and `help` |
| `Helper\Dumper`: a value as `CliDumper` dumps it (light arrays, comma separators, colours when the output is decorated) with the `var-dumper` feature (`Dumper::with_cloner` for `new Dumper($output, null, $cloner)`), else the `print_r()` fallback | `Helper/Dumper.php` | DumperTest (1 of 1), DumperNativeFallbackTest (1 of 1) |
| symfony/var-dumper's `server:dump` command with the `var-dumper` feature (`var_dumper`): `ServerDumpCommand` (`--format` with its completion, the error style's title, success and comment, then each dump described as it arrives; a descriptor's error ends the server), `DumpDescriptorInterface`, `CliDescriptor` (a section per request, command line or client, the date, controller and source table with control characters removed and tags escaped, then the dump) and `HtmlDescriptor` (the styles and scripts once, an `<article>` per dump with `htmlspecialchars()`; its dumper is an `HtmlDescriptorDumper`, which `HtmlDumper` is). They live here because symfony-var-dumper cannot depend on console. A descriptor is given the `SymfonyStyle`; invalid UTF-8 becomes U+FFFD as Rust's lossy conversion splits it | `Command/ServerDumpCommand.php`, `Command/Descriptor/*` of symfony/var-dumper | var-dumper's CliDescriptorTest 4 of 4, HtmlDescriptorTest 5 of 5, ServerDumpCommandTest 1 of 1 |

## Rust shape

- A subclass of Command is a `CommandHandler`: the methods PHP code
  overrides, its class name and its `#[AsCommand]` attribute as a value.
  Its methods receive the `Command` as `$this`. What a subclass does
  before `parent::__construct()` is `before_construct()`.
- A command's code is a `Code`: a closure, or an object's method with the
  attributes found on the method and its class.
- An application's commands are `SharedCommand`s (`find()` returns the
  object it holds). A command keeps an `ApplicationHandle` to what it reads
  from its application: the definition, the helper set and whether it
  runs a single command. A `SharedCommand` also keeps the command's name,
  aliases, hidden flag and description beside its lock, refreshed when
  the lock is released, so the registry reads them while the command
  runs (`list` and `help` read the application they run in).
- A descriptor that describes a running command (`help help`, or `list`
  among the application's commands) is given that command, which the
  running code holds (`descriptor::descriptor::with_command`).

- PHP's environment is read through `env`: `getenv()` and `$_SERVER`, with
  `putenv()` and `$_SERVER` writes kept in a per-thread overlay (changing
  the process environment is `unsafe`). Terminal's static caches are per
  thread.
- Exceptions are `ConsoleError`, one variant per class, with upstream's
  messages. Any other exception or `\Error` (a command's own, a
  listener's) is `ConsoleError::Thrown`: the PHP object's class, message,
  code, previous exception and the file and line `renderThrowable()`
  prints. `run()` catches the `Err` of a command, never a panic.
- Console events are `'static` (the dispatcher takes `&mut dyn
  EventObject`): an event owns the input while it is dispatched and
  records what listeners write to its output; the application writes
  that to the real output after the dispatch (`event::event_output`).
  An event made with `EventOutput::shared()` holds a shared output
  (`SharedOutputRef`) instead: writes go to it at once, and a listener
  can keep it (`ConsoleEvent::shared_output()`), as monolog-bridge's
  `ConsoleHandler` keeps PHP's output object. `Application` still
  dispatches events that record.
- A subclass's `doRun()` is a closure given to `run_using()`. A subclass
  that overrides more (FrameworkBundle's `Application`) is an
  `ApplicationSubclass` set on the application: `doRun()`,
  `doRunCommand()`, `find()`, `get()`, `all()`, `addCommand()`,
  `getLongVersion()` and `getHelp()` go through it, also when the application calls them
  on itself; `parent_*()` are `Application`'s own.
- An application and its commands hold each other, which PHP's cycle
  collector frees. Here an application that is dropped gives its commands
  up, or, when one of them is still held outside (a container's service,
  a `CommandTester`'s command, which may ask for the others), once the
  last of those is dropped. An application that holds the container of
  its commands (FrameworkBundle's holds the kernel) is therefore freed
  with its kernel when that is shut down, not before; PHP's collector
  frees it without a shutdown too.
- A command is a PHP object (`SharedCommand::to_value()`), so a
  container can hold it and call the setters `AddConsoleCommandPass`
  adds (`setName()`, `setAliases()`, `setHidden()`, `setHelp()`,
  `addUsage()`, `setDescription()`). Its `setCode()` takes a callable
  value that a resolver registered with
  `command::command::register_code_resolver()` turns into a `Code`
  (FrameworkBundle's for an invokable kernel); another callable is
  refused with a `LogicException`.
- `LazyCommand` is `SharedCommand::lazy()`: the name, aliases,
  description and hidden flag are known; the command is made on first
  use (its definition, help, run), with the application and helper set
  copied to it.
- `EventListener\ErrorListener` logs `console.error` and a non-zero
  `console.terminate` (ErrorListenerTest, 6 of 6); the event dispatcher
  glue is in console-dependency-injection.
- Like symfony-demo-rs's console, this behaves as Symfony does on Linux on
  every system (`stty -a` for the terminal size).

## Differences

- Signals and alarms run on an emulation of PHP's `pcntl` and `posix`
  functions (`pcntl` module). A signal of the operating system (Ctrl+C,
  `SIGTERM`) reaches the handlers at the next `pcntl::tick()`,
  `pcntl::usleep()` or `pcntl_signal_dispatch()`, where PHP runs them
  before the next statement; a Messenger worker calls the last one after
  each message. A command that calls none of them ends at the signal, as
  without a handler. A due alarm runs its handler at the next `pcntl::tick()`
  (`pcntl::usleep()` calls it). A signal listener's writes to the event's
  output appear once the command returns, and are lost when the handler
  ends the process. The table of handlers is per thread. Lazy listeners
  are not built before the command runs (the contracts dispatcher has no
  `getListeners()`), so the seven tests of signals and PHP's
  autoloader are `n/a`.
- Not ported yet (M7): `TraceableValueResolverTest::testTimingsInResolve`
  (its resolver yields from a generator; `resolve()` returns a list
  here). The Uid value resolver is symfony-uid's, behind its
  `console` feature; `UidValueResolver::register()` adds it to the
  default resolvers.
- `TraceableCommand` has no `$invokableCommandInfo` (the class, file and
  line of the code, from PHP's reflection), so one test is `n/a`.
- `_complete`'s debug log (`SYMFONY_COMPLETION_DEBUG`) writes an
  exception as its class and message: this port has no PHP traces.
- `InputFile`: Rust has no safe hook that runs when the process ends, so
  the temporary files of `fromData()` are removed by `cleanup()`,
  `move()` or `InputFile::cleanup_all()`, not by a shutdown function.
  `fromData()` opens the file with mode 0600 instead of setting the umask
  to 0077 (a system call Rust does not wrap safely); the file gets the
  same mode. symfony-mime cannot be a dependency (a cargo cycle through
  its dependency-injection feature), so without `set_mime_types` the MIME
  type comes from finfo's rules, as upstream does when symfony/mime is not
  installed.
- Invokable commands: Rust has no reflection, so a `Function` declares
  its parameters (name, type, default, variadic) and their attributes, and
  a closure gets the resolved values in an `Invocation`. Enums are
  declared with `php::register_enum`.
- A command cannot run itself in its own run (one ApplicationCommandTreeTest
  test is `n/a`): the running code borrows the command.
- The PHPDoc and the imports of a parameter are declared on it
  (`Parameter::documented()`, `in_file()`); a subclass of `InputFile` is
  not seen as an input file. The callables that `#[AsCommand]` takes for
  its description and help are evaluated by the converter.
- Descriptors: `UnicodeString::ascii()` (rst option descriptions) needs
  ICU's transliterators, so a non-ASCII option description is refused in
  the `rst` format. `createElement('usage', $usage)` parses entity
  references in PHP; here a usage is text, escaped when written. A
  numeric namespace or command name is an int in PHP's JSON
  (`"id": 22`), as here, but stays a string in the other formats and in
  `ApplicationDescription`.
- `renderThrowable()` at verbose level prints only where the exception
  was thrown (Rust keeps no PHP trace), and does not rewrite the names of
  anonymous classes (Rust has none; two ApplicationTest tests are `n/a`).
  ConsoleOutput's error output has a copy of the formatter where PHP's
  ApplicationTester shares one object.
- Questions: the `pcntl` signal handlers that restore the terminal on
  SIGINT are not ported. The Windows paths (`hiddeninput.exe`, code pages, Ctrl+Z) are
  not taken. `STDIN` is read by one thread that owns it, so a question
  can wait with a timeout (`stream_select()`); php-value's streams do
  not open `php://stdin`. A question helper records whether its helper
  set has a `formatter` when it joins the set. A question that runs out
  of input turns the input's interaction off through a shared borrow
  (PHP's input object is shared).
- A `SymfonyStyle` borrows its output, but a progress bar keeps its
  output: the style's bars write to a buffer that the style copies to
  its output (the error output of a `ConsoleOutput`) after each progress
  call and before each write. On a section, the bar writes to a second
  handle on the same section. `ConsoleOutput`'s standard stream is
  shared, so its sections write to it.
- ProgressBar's and ProgressIndicator's static state (format and
  placeholder definitions, the active bars, the pause count) is per
  thread. A dropped bar is no longer active, as with PHP's `WeakMap`.
- Table's style registry (`setStyleDefinition()`) is per thread.
- PHP binds an unbound closure given as code to the command (`$this`); a
  Rust closure captures what it uses instead (CommandTest's three binding
  tests are `n/a`).
- `setProcessTitle()` keeps the title (`get_process_title()`), but the
  process is not renamed: `cli_set_process_title()` has no safe Rust
  equivalent.
- A numeric command name (`10`) is an integer key in PHP's command array,
  so `getAlternatives()` returns it as an int; here it is a string. The
  messages are the same.
- NullOutput's formatter is an undecorated `OutputFormatter`, not a
  `NullOutputFormatter`.
- `HelperSet::set()` calls a helper's `setHelperSet()`; only the question
  helper keeps something from it; `getHelperSet()` is not ported.
- `stripcslashes()` and the natural order are written from PHP's manual
  and recorded answers. Recording found two things the manual does not
  say: a final lone backslash is kept, and whitespace right after a run of
  digits is compared, not skipped.

- ArgvInput tokens are UTF-8 `String`s. A non-scalar token (upstream's
  "Argument values expected to be all scalars" row) cannot be written,
  and a process argument that is not UTF-8 is refused by
  `Input::argv_from_server()` where PHP would keep its bytes (PLAN.md,
  Decisions for the owner).

- The truecolor row of `testInlineStyleOptions` runs only when `COLORTERM`
  is `truecolor`, as upstream's does; it is skipped elsewhere.
- Graphemes, NFC and widths come from `php2rs-rustfony-string`; see its README.
