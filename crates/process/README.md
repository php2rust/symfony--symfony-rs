# Symfony Process

Private workspace crate: a port of `symfony/process` v8.1.10
(`08aa69fa`). MIT; Symfony source and tests copyright Fabien Potencier.
No PHP source code is used. Unofficial, not affiliated with or endorsed
by Symfony or PHP.

`Process` is a handle: a clone shares the same process, as a PHP object
is shared; `clone_process()` is PHP's `clone`. Callbacks are Rust
closures `FnMut(type, data) -> Result<bool>`.

```rust
use symfony_process::Process;

let process = Process::new(["echo", "foo"]);
process.run()?;
assert_eq!("foo\n", process.get_output()?);
# Ok::<(), symfony_process::Error>(())
```

| Contract | Source | Evidence |
|---|---|---|
| `Process`: array and shell command lines (`"${:NAME}"` placeholders, escaping), `run()`, `mustRun()`, `start()`, `restart()`, `wait()`, `waitUntil()`, callbacks, incremental output, `getIterator()` with its flags, output disabled, timeouts and idle timeouts, `stop()` with a signal, `signal()`, ignored signals, exit codes and their texts, the status, `setEnv()` merged with the process environment (`$_ENV`, `$_SERVER`, `putenv()`, `SYMFONY_DOTENV_VARS`), the working directory, TTY and PTY modes, `setOptions()`, `serialize()`/`unserialize()` errors | `Process.php`, `Pipes/*.php` | ProcessTest, ProcessWindowsEnvBlockTest |
| Inputs: strings, scalars, streams, `\Iterator`s and generators, another process's output, `InputStream` (`write()`, `onEmpty()`, `close()`) | `InputStream.php`, `ProcessUtils.php` | ProcessTest |
| `ExecutableFinder` (`PATH`, extra directories, suffixes, `command -v`) and `PhpExecutableFinder` (`PHP_BINARY`, `PHP_PATH`, `PHP_PEAR_PHP_BIN`, `HERD_HOME`) | `ExecutableFinder.php`, `PhpExecutableFinder.php` | ExecutableFinderTest, PhpExecutableFinderTest |
| `RunProcessMessage`, `RunProcessContext`, `RunProcessMessageHandler` | `Messenger/*.php` | RunProcessMessageHandlerTest |
| The exceptions as one error with a class (`ProcessFailedException`'s message, `ProcessTimedOutException`'s timeout type, `RunProcessFailedException`'s context) | `Exception/*.php` | ProcessFailedExceptionTest, the tests above |
| `create_new_console`: the process keeps running after the `Process` is dropped | `Process.php` | CreateNewConsoleTest |

Differences:

- The port runs on Unix rules. Windows' command line escaping, its
  environment block (only the size check is ported) and `PATHEXT` are
  not ported; their tests are Windows only upstream too.
- The tests start a Rust stand-in for `php` (`src/bin/php.rs`, PLAN.md
  decision 29): it knows the PHP code of each test and the fixture
  scripts by name. PHP itself never runs.
- Ignored signals (`setIgnoredSignals()`): the command runs through
  `sh -c "trap '' <signals>; exec ..."`, where PHP sets the signal mask
  in `proc_open()`. `start()` waits until the child ignores them.
- A command that cannot be started (an unknown program in an array
  command) runs through `sh`, which gives exit code 127, as PHP's
  `proc_open()` does.
- Status methods (`isRunning()`, `getExitCode()`...) give plain values:
  an error that a callback gives while they read output is kept and
  returned by the next method that returns a `Result`.
- `PhpExecutableFinder` has no `\PHP_BINARY`, `\PHP_BINDIR` and
  `\PHP_SAPI` (a Rust program is not a PHP SAPI). `PhpProcess` and
  `PhpSubprocess` are not ported: they run PHP code in a PHP binary.
