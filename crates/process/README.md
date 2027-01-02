<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# Symfony Process

A port of `symfony/process` v8.2.3
(`3c4db0b3`). MIT; Symfony source and tests copyright Fabien Potencier.
No PHP source code is used. Unofficial, not affiliated with or endorsed
by Symfony or PHP.

`Process` is a handle: a clone shares the same process, as a PHP object
is shared; `clone_process()` is PHP's `clone`. Callbacks are Rust
closures `FnMut(type, data) -> Result<bool>`.

```rust
use php2rs_rustfony_process::Process;

let process = Process::new(["echo", "foo"]);
process.run()?;
assert_eq!("foo\n", process.get_output()?);
# Ok::<(), php2rs_rustfony_process::Error>(())
```

| Contract | Source | Evidence |
|---|---|---|
| `Process`: array and shell command lines (`"${:NAME}"` placeholders, escaping), `run()`, `mustRun()`, `start()`, `restart()`, `wait()`, `waitUntil()`, callbacks, incremental output, `getIterator()` with its flags, output disabled, `inheritStdio()`, timeouts and idle timeouts, `stop()` with a signal, `signal()`, ignored signals, exit codes and their texts, the status, `setEnv()` merged with the process environment (`$_ENV`, `$_SERVER`, `putenv()`, `SYMFONY_DOTENV_VARS`), the working directory, TTY and PTY modes, `setOptions()`, `serialize()`/`unserialize()` errors | `Process.php`, `Pipes/*.php` (`WindowsPipes.php` on Windows) | ProcessTest, ProcessWindowsEnvBlockTest |
| Inputs: strings, scalars, streams, `\Iterator`s and generators, another process's output, `InputStream` (`write()`, `onEmpty()`, `close()`) | `InputStream.php`, `ProcessUtils.php` | ProcessTest |
| `ExecutableFinder` (`PATH`, extra directories, suffixes, `command -v`) and `PhpExecutableFinder` (`PHP_BINARY`, `PHP_PATH`, `PHP_PEAR_PHP_BIN`, `HERD_HOME`) | `ExecutableFinder.php`, `PhpExecutableFinder.php` | ExecutableFinderTest, PhpExecutableFinderTest |
| `RunProcessMessage`, `RunProcessContext`, `RunProcessMessageHandler` | `Messenger/*.php` | RunProcessMessageHandlerTest |
| The exceptions as one error with a class (`ProcessFailedException`'s message, `ProcessTimedOutException`'s timeout type, `RunProcessFailedException`'s context) | `Exception/*.php` | ProcessFailedExceptionTest, the tests above |
| `create_new_console`: the process keeps running after the `Process` is dropped | `Process.php` | CreateNewConsoleTest |

Differences:

- On Windows the port follows upstream's Windows branches: the
  command line runs through `cmd.exe /V:ON /E:ON /D /C` with quoted
  arguments moved into `!uidN!` variables, Windows escaping,
  `PATHEXT` and cmd.exe's built-in commands in `ExecutableFinder`,
  `taskkill /F /T` for every signal, case-insensitive variable names,
  `CREATE_NEW_PROCESS_GROUP` and `CREATE_NEW_CONSOLE`. A variable named
  twice with different case is passed once (the later one), as the
  child of `proc_open()` sees it. No TTY or PTY there, as upstream.
  The outputs go to `sf_proc_XX.out`/`.err` files in the temporary
  directory, locked through their `.lock` files, as `WindowsPipes`
  does; the input goes through a pipe. The tests upstream skips on Windows are
  `cfg(unix)`.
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
