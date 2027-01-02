//! A stand-in for the `php` program that the upstream tests start as a
//! child process: `php -r CODE [ARG...]` for the code those tests pass,
//! and `php SCRIPT [ARG...]` for their fixture scripts (by file name).
//! Each piece of PHP code the tests run is matched as written and does
//! what that code does, in Rust (or with `/bin/sh` for the scripts that
//! catch signals: the port uses no signal handlers). Other code is
//! refused with exit code 255. PHP itself never runs (AGENTS.md: no PHP
//! on the host), and the stand-in is not a PHP interpreter.
//!
//! PHP's CLI writes `echo` and `fwrite(STDOUT)` output at once; so does
//! this program.
//!
//! Upstream: none

use std::fmt::Write as _;
use std::io::{IsTerminal, Read, Write};
use std::process::ExitCode;
use std::time::Duration;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};

/// PHP's `$argv[0]` for `php -r`.
const STANDARD_INPUT_CODE: &str = "Standard input code";

fn echo(data: &[u8]) {
    let mut stdout = std::io::stdout().lock();
    let _ = stdout.write_all(data);
    let _ = stdout.flush();
}

fn echo_err(data: &[u8]) {
    let mut stderr = std::io::stderr().lock();
    let _ = stderr.write_all(data);
    let _ = stderr.flush();
}

fn sleep_seconds(seconds: f64) {
    std::thread::sleep(Duration::from_secs_f64(seconds));
}

fn usleep(microseconds: u64) {
    std::thread::sleep(Duration::from_micros(microseconds));
}

/// `fread(STDIN, $length)`: PHP's plain-file streams (`STDIN` is one)
/// read until they have `length` bytes or reach the end of the input.
fn fread_stdin(length: usize) -> Vec<u8> {
    let mut data = Vec::with_capacity(length);
    let mut stdin = std::io::stdin().lock();
    let mut buffer = vec![0; length];
    while data.len() < length {
        match stdin.read(&mut buffer[..length - data.len()]) {
            Ok(0) | Err(_) => break,
            Ok(n) => data.extend_from_slice(&buffer[..n]),
        }
    }
    data
}

/// `stream_copy_to_stream(STDIN, STDOUT)`.
fn copy_stdin_to_stdout() {
    let mut buffer = vec![0; 8192];
    let mut stdin = std::io::stdin().lock();
    loop {
        match stdin.read(&mut buffer) {
            Ok(0) | Err(_) => break,
            Ok(n) => echo(&buffer[..n]),
        }
    }
}

/// `file_get_contents('php://stdin')`.
fn read_all_stdin() -> Vec<u8> {
    let mut data = Vec::new();
    let _ = std::io::stdin().lock().read_to_end(&mut data);
    data
}

/// `touch($file)`.
fn touch(file: Option<std::ffi::OsString>) {
    if let Some(file) = file {
        let _ = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(file);
    }
}

/// `var_export($string, true)` for a string or `false`.
fn var_export(value: Option<&str>) -> String {
    match value {
        None => "false".to_owned(),
        Some(text) => format!("'{}'", text.replace('\\', "\\\\").replace('\'', "\\'")),
    }
}

/// `$_SERVER`: the environment (PHP's CLI also adds the script and
/// request entries, which no test reads).
fn server() -> PhpArray {
    let mut server = PhpArray::new();
    for (name, value) in std::env::vars_os() {
        let name = php2rs_compatibility_tools::value::path::from_os_string(name);
        let value = php2rs_compatibility_tools::value::path::from_os_string(value);
        server.insert(
            Key::from(php2rs_compatibility_tools::value::PhpString::from(name)),
            Value::string(value),
        );
    }
    server
}

/// `print_r()` of a list of strings.
fn print_r(values: &[String]) -> String {
    let mut out = String::from("Array\n(\n");
    for (i, value) in values.iter().enumerate() {
        let _ = writeln!(out, "    [{i}] => {value}");
    }
    out.push_str(")\n");
    out
}

/// An uncaught exception, as PHP's CLI reports it: exit code 255.
fn uncaught(class: &str, message: &str) -> ExitCode {
    echo_err(
        format!(
            "PHP Fatal error:  Uncaught {class}: {message} in {STANDARD_INPUT_CODE}:1\nStack trace:\n#0 {{main}}\n  thrown in {STANDARD_INPUT_CODE} on line 1\n"
        )
        .as_bytes(),
    );
    ExitCode::from(255)
}

/// Runs a shell script in place of this program (same process id), for
/// the fixtures that catch signals.
#[cfg(unix)]
fn exec_shell(script: &str) -> ExitCode {
    use std::os::unix::process::CommandExt;
    let error = std::process::Command::new("/bin/sh")
        .arg("-c")
        .arg(script)
        .exec();
    echo_err(format!("php stand-in: {error}\n").as_bytes());
    ExitCode::from(255)
}

/// No signal-catching scripts on Windows, where there are no signals
/// (the tests that send them are Unix only, as upstream's).
#[cfg(not(unix))]
fn exec_shell(_script: &str) -> ExitCode {
    echo_err(b"php stand-in: signal fixtures need /bin/sh\n");
    ExitCode::from(255)
}

/// `$n = 0; while ($n < 3) { file_put_contents($stream, $n, 1); $n++;
/// usleep(1000); }`.
fn count_to_stream(stream: &str) -> ExitCode {
    for n in 0..3 {
        let data = n.to_string();
        if stream == "php://stderr" {
            echo_err(data.as_bytes());
        } else {
            echo(data.as_bytes());
        }
        usleep(1000);
    }
    ExitCode::SUCCESS
}

/// The code of `php -r`.
#[expect(clippy::too_many_lines, reason = "one arm per piece of code")]
fn run_code(code: &str, args: &[String]) -> ExitCode {
    match code {
        // symfony-console's ProcessHelperTest: on Windows, this program in the
        // target folder comes before that test's php.bat.
        "echo 42;" => echo(b"42"),
        "echo 'output';" => echo(b"output"),
        "echo 'foo';" => echo(b"foo"),
        "echo \"OK\";" => echo(b"OK"),
        "echo 1;" => echo(b"1"),
        "echo 2;" => echo(b"2"),
        "echo stream_get_contents(STDIN);" => echo(&read_all_stdin()),
        "echo \"out: \".stream_get_contents(STDIN);" => {
            echo(&[b"out: ", read_all_stdin().as_slice()].concat());
        }
        "echo \"out: \".stream_get_contents(STDIN); fwrite(STDERR, \"err\"); exit(3);" => {
            echo(&[b"out: ", read_all_stdin().as_slice()].concat());
            echo_err(b"err");
            return ExitCode::from(3);
        }
        "echo stream_isatty(STDOUT) ? \"STDOUT is a TTY\" : \"STDOUT is not a TTY\";" => {
            echo(if std::io::stdout().is_terminal() {
                b"STDOUT is a TTY"
            } else {
                b"STDOUT is not a TTY"
            });
        }
        "exit(0);" | "stream_get_contents(STDIN);" => {
            if code != "exit(0);" {
                let _ = read_all_stdin();
            }
        }
        "echo \"ok\";" => echo(b"ok"),
        "echo \"done\";" => echo(b"done"),
        "echo \"result\"; fwrite(STDERR, \"warning\");" => {
            echo(b"result");
            echo_err(b"warning");
        }
        "echo strlen(stream_get_contents(STDIN, 2097153));" => {
            let mut input = Vec::new();
            let _ = std::io::stdin().take(2_097_153).read_to_end(&mut input);
            echo(input.len().to_string().as_bytes());
        }
        "echo \"ready\"; touch(getenv(\"MARKER\"));" => {
            echo(b"ready");
            touch(std::env::var_os("MARKER"));
        }
        "while (file_exists(getenv(\"MARKER\"))) { clearstatcache(); usleep(1000); } echo \"ready\"; touch(getenv(\"MARKER\"));" =>
        {
            let marker = std::env::var_os("MARKER").unwrap_or_default();
            while std::path::Path::new(&marker).exists() {
                usleep(1000);
            }
            echo(b"ready");
            touch(Some(marker));
        }
        "echo \"a\"; usleep(300000); echo \"b\"; usleep(300000); echo \"c\"; usleep(300000);" => {
            for data in [b"a", b"b", b"c"] {
                echo(data);
                usleep(300_000);
            }
        }
        "pcntl_sigprocmask(SIG_BLOCK, [SIGUSR2]); pcntl_signal(SIGUSR1, SIG_IGN); echo \"ready\"; fgets(STDIN); pcntl_sigprocmask(SIG_UNBLOCK, [SIGUSR2]); sleep(34);" =>
        {
            // a shell cannot block a signal: it notes it, then gives it to itself
            return exec_shell(
                "trap ':' USR2; trap '' USR1; printf ready; until read -r line; do :; done; trap - USR2; kill -USR2 $$; sleep 34",
            );
        }
        "stream_copy_to_stream(STDIN, STDOUT); fwrite(STDERR, str_repeat(\"e\", 131072));" => {
            copy_stdin_to_stdout();
            echo_err(&vec![b'e'; 131_072]);
        }
        "exit(123);" => return ExitCode::from(123),
        "echo getmypid();" => echo(std::process::id().to_string().as_bytes()),
        "throw new \\Exception('BOUM');" => return uncaught("Exception", "BOUM"),
        "echo \"ready\"; touch(getenv(\"MARKER\")); sleep(1);" => {
            echo(b"ready");
            touch(std::env::var_os("MARKER"));
            sleep_seconds(1.0);
        }
        "echo \"first\"; usleep(500000); echo \"second\"; sleep(1);" => {
            echo(b"first");
            usleep(500_000);
            echo(b"second");
            sleep_seconds(1.0);
        }
        "echo \"foo\"; touch(getenv(\"MARKER\")); usleep(500000); echo \"bar\";" => {
            echo(b"foo");
            touch(std::env::var_os("MARKER"));
            usleep(500_000);
            echo(b"bar");
        }
        "fwrite(STDOUT, $in = file_get_contents('php://stdin')); fwrite(STDERR, $in);" => {
            let input = read_all_stdin();
            echo(&input);
            echo_err(&input);
        }
        "stream_copy_to_stream(STDIN, STDOUT);" => copy_stdin_to_stdout(),
        "$n = 0; while ($n < 3) { file_put_contents('php://stderr', 'ERROR'); $n++; }" => {
            for _ in 0..3 {
                echo_err(b"ERROR");
            }
        }
        "$n = 0; while ($n < 3) { echo ' foo '; $n++; }"
        | "$n=0;while ($n<3) {echo ' foo ';$n++;}" => {
            for _ in 0..3 {
                echo(b" foo ");
            }
        }
        "while (true) {echo 'foo '; usleep(1000);}" => loop {
            echo(b"foo ");
            usleep(1000);
        },
        "$n = 0; while ($n < 3) { file_put_contents('php://stdout', $n, 1); $n++; usleep(1000); }" =>
        {
            return count_to_stream("php://stdout");
        }
        "$n = 0; while ($n < 3) { file_put_contents('php://stderr', $n, 1); $n++; usleep(1000); }" =>
        {
            return count_to_stream("php://stderr");
        }
        "while (!feof(STDIN)) { fread(STDIN, 1024); }" => {
            let _ = read_all_stdin();
        }
        "echo 'ping'; echo fread(STDIN, 4); echo fread(STDIN, 4);" => {
            echo(b"ping");
            echo(&fread_stdin(4));
            echo(&fread_stdin(4));
        }
        "echo fread(STDIN, 4); fread(STDIN, 1);" => {
            echo(&fread_stdin(4));
            fread_stdin(1);
        }
        "echo str_repeat(\"*\", 8 << 20);" => echo(&vec![b'*'; 8 << 20]),
        "echo fread(STDIN, 3);" | "fwrite(STDOUT, fread(STDIN, 3));" => echo(&fread_stdin(3)),
        "echo 123; echo fread(STDIN, 1); echo 456;" => {
            echo(b"123");
            echo(&fread_stdin(1));
            echo(b"456");
        }
        "fwrite(STDOUT, 123); fwrite(STDERR, 234); flush(); usleep(10000); fwrite(STDOUT, fread(STDIN, 3)); fwrite(STDERR, 456);" =>
        {
            echo(b"123");
            echo_err(b"234");
            usleep(10000);
            echo(&fread_stdin(3));
            echo_err(b"456");
        }
        "fwrite(STDERR, 123); fwrite(STDOUT, 456);" => {
            echo_err(b"123");
            echo(b"456");
        }
        "echo getenv('new_test_var');" => {
            if let Some(value) = std::env::var_os("new_test_var") {
                echo(&php2rs_compatibility_tools::value::path::from_os_string(
                    value,
                ));
            }
        }
        "echo serialize($_SERVER);" => {
            echo(
                php2rs_compatibility_tools::value::serialize::serialize(&Value::Array(server()))
                    .as_bytes(),
            );
        }
        "echo var_export(getenv(\"SYMFONY_DOTENV_VARS\"), true);" => {
            let value = std::env::var("SYMFONY_DOTENV_VARS").ok();
            echo(var_export(value.as_deref()).as_bytes());
        }
        "echo $argv[1];" => {
            if let Some(argument) = args.first() {
                echo(argument.as_bytes());
            }
        }
        "print_r($argv);" => {
            let mut arguments = vec![STANDARD_INPUT_CODE.to_owned()];
            arguments.extend(args.iter().cloned());
            echo(print_r(&arguments).as_bytes());
        }
        "print_r([$_SERVER['PATH'] ?? 1, $_SERVER['Path'] ?? 2]);" => {
            // `$_SERVER`'s keys keep their case (std::env::var() ignores
            // it on Windows).
            let server = |name: &str, default: &str| {
                std::env::vars_os()
                    .find(|(k, _)| k.as_os_str() == name)
                    .map_or_else(
                        || default.to_owned(),
                        |(_, v)| v.to_string_lossy().into_owned(),
                    )
            };
            let path = server("PATH", "1");
            let path_mixed = server("Path", "2");
            echo(print_r(&[path, path_mixed]).as_bytes());
        }
        "echo 'ready'; trigger_error('error', E_USER_ERROR);" => {
            echo(b"ready");
            echo_err(b"PHP Fatal error:  error in Standard input code on line 1\n");
            return ExitCode::from(255);
        }
        _ => return run_pattern(code),
    }
    ExitCode::SUCCESS
}

/// The code the tests build with numbers or paths in it.
fn run_pattern(code: &str) -> ExitCode {
    // sleep(30); usleep(100000); sleep(3) (without a semicolon)
    if let Some(seconds) = code
        .strip_prefix("sleep(")
        .and_then(|rest| rest.strip_suffix(");").or_else(|| rest.strip_suffix(')')))
        .and_then(|n| n.parse::<f64>().ok())
    {
        sleep_seconds(seconds);
        return ExitCode::SUCCESS;
    }
    if let Some(microseconds) = code
        .strip_prefix("usleep(")
        .and_then(|rest| rest.strip_suffix(");"))
        .and_then(|n| n.parse::<u64>().ok())
    {
        usleep(microseconds);
        return ExitCode::SUCCESS;
    }
    // echo 123; sleep(42);
    if let Some(seconds) = code
        .strip_prefix("echo 123; sleep(")
        .and_then(|rest| rest.strip_suffix(");"))
        .and_then(|n| n.parse::<f64>().ok())
    {
        echo(b"123");
        sleep_seconds(seconds);
        return ExitCode::SUCCESS;
    }
    // echo str_repeat('*', 32770);
    if let Some(count) = code
        .strip_prefix("echo str_repeat('*', ")
        .and_then(|rest| rest.strip_suffix(");"))
        .and_then(|n| n.parse::<usize>().ok())
    {
        echo(&vec![b'*'; count]);
        return ExitCode::SUCCESS;
    }
    // include '.../PipeStdinInStdoutStdErrStreamSelect.php';
    if code.starts_with("include '") && code.ends_with("/PipeStdinInStdoutStdErrStreamSelect.php';")
    {
        return pipe_stdin_to_stdout_and_stderr();
    }
    // file_put_contents($s = 'php://stdout', 'foo'); flock(fopen('/tmp/x', 'r'), LOCK_EX); file_put_contents($s, 'bar');
    if let Some(rest) = code.strip_prefix("file_put_contents($s = '")
        && let Some((uri, rest)) = rest.split_once("', 'foo'); flock(fopen('")
        && let Some(lock) = rest.strip_suffix("', 'r'), LOCK_EX); file_put_contents($s, 'bar');")
    {
        let write = |data: &[u8]| {
            if uri == "php://stderr" {
                echo_err(data);
            } else {
                echo(data);
            }
        };
        write(b"foo");
        if let Ok(file) = std::fs::File::open(lock) {
            let _ = file.lock();
        }
        write(b"bar");
        return ExitCode::SUCCESS;
    }
    echo_err(format!("php stand-in: no behaviour for the code {code:?}\n").as_bytes());
    ExitCode::from(255)
}

/// Tests/PipeStdinInStdoutStdErrStreamSelect.php: copies the input to
/// both outputs as it comes.
fn pipe_stdin_to_stdout_and_stderr() -> ExitCode {
    let mut buffer = vec![0; 32768];
    let mut stdin = std::io::stdin().lock();
    loop {
        match stdin.read(&mut buffer) {
            Ok(0) => break,
            Ok(n) => {
                let data = buffer[..n].to_vec();
                // Both outputs are written at once, as stream_select() lets
                // the script write to whichever is ready.
                let err = std::thread::spawn(move || echo_err(&data));
                echo(&buffer[..n]);
                let _ = err.join();
            }
            // ERR_READ_FAILED
            Err(_) => return ExitCode::from(3),
        }
    }
    ExitCode::SUCCESS
}

/// The fixture scripts, by file name.
fn run_script(script: &str, args: &[String]) -> ExitCode {
    let name = php2rs_compatibility_tools::value::path::basename_str(script);
    match name {
        "KillableProcessWithOutput.php" => {
            let mut iteration_time = 10000;
            for output in [
                "First iteration output",
                "Second iteration output",
                "One more iteration output",
                "This took more time",
            ] {
                usleep(iteration_time);
                iteration_time *= 10;
                echo(format!("{output}\n").as_bytes());
            }
            ExitCode::SUCCESS
        }
        "NonStopableProcess.php" => {
            // Catches SIGTERM and SIGINT, and runs for $argv[1] seconds.
            let duration: u64 = args.first().and_then(|d| d.parse().ok()).unwrap_or(3);
            exec_shell(&format!(
                "trap 'echo \"signal SIGTERM\"' TERM; trap 'echo \"signal SIGINT\"' INT; printf 'received '; n=0; while [ $n -lt {} ]; do sleep 0.01; n=$((n+1)); done",
                duration * 100
            ))
        }
        "SignalListener.php" => exec_shell(
            "trap 'printf SIGUSR1; exit 0' USR1; printf 'Caught '; n=0; while [ $n -lt 400 ]; do sleep 0.01; n=$((n+1)); done",
        ),
        "ThreeSecondProcess.php" => {
            echo(b"Worker started");
            sleep_seconds(3.0);
            echo(b"Worker done");
            ExitCode::SUCCESS
        }
        "ErrorProcessInitiator.php" => error_process_initiator(args),
        "InheritStdioProcess.php" => match inherit_stdio_process(args) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => uncaught("Exception", error.message()),
        },
        _ => {
            echo_err(format!("php stand-in: no behaviour for the script {script:?}\n").as_bytes());
            ExitCode::from(255)
        }
    }
}

/// Tests/ErrorProcessInitiator.php, on this crate's `Process`: starts a
/// child that fails after writing "ready", stops it with SIGSTOP, and
/// waits for it with a 0.5 second timeout. The script's `return` value is
/// not its exit code: it exits with 0.
fn error_process_initiator(args: &[String]) -> ExitCode {
    use php2rs_rustfony_process::Process;

    let php = match args {
        [flag, php, ..] if flag == "-e" => php.clone(),
        _ => "php".to_owned(),
    };
    let process = Process::new([
        php.as_str(),
        "-r",
        "echo 'ready'; trigger_error('error', E_USER_ERROR);",
    ]);
    let result = (|| -> php2rs_rustfony_process::Result<()> {
        process.start()?;
        process.set_timeout(Some(0.5))?;
        while !process.get_output()?.contains("ready") {
            usleep(1000);
        }
        if process.is_running() {
            process.signal(19)?;
        }
        process.wait()?;
        Ok(())
    })();
    if let Err(error) = result
        && error.class() == &php2rs_rustfony_process::exception::Class::ProcessTimedOut
    {
        echo(format!("{}\n", error.message()).as_bytes());
    }
    ExitCode::SUCCESS
}

/// Tests/InheritStdioProcess.php, on this crate's `Process`: runs each
/// `-c` code with the program of `-e`, with inherited standard streams and
/// the input of `-i`, if any.
fn inherit_stdio_process(args: &[String]) -> php2rs_rustfony_process::Result<()> {
    use php2rs_rustfony_process::Process;

    let values = |name: &str| -> Vec<&String> {
        args.as_chunks::<2>()
            .0
            .iter()
            .filter(|pair| pair[0] == name)
            .map(|pair| &pair[1])
            .collect()
    };
    let php = values("-e").last().map_or("php", |php| php.as_str());
    for code in values("-c") {
        let process = Process::new([php, "-r", code]);
        process.inherit_stdio()?;
        if let Some(input) = values("-i").last() {
            process.set_input(Some(input.as_str().into()))?;
        }
        process.run_with(
            Some(Box::new(|_, _| {
                echo(b"callback called");
                Ok(false)
            })),
            PhpArray::new(),
        )?;

        let output = process.get_output()? + &process.get_error_output()?;
        echo(
            format!(
                "{eol}exit code: {}{eol}captured output: {output:?}",
                process.get_exit_code().unwrap_or(-1),
                eol = if cfg!(windows) { "\r\n" } else { "\n" },
            )
            .as_bytes(),
        );
    }
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [flag, code, rest @ ..] if flag == "-r" => run_code(code, rest),
        [flag] if flag == "--version" => {
            echo(b"PHP stand-in (php2rust symfony-process tests)\n");
            ExitCode::SUCCESS
        }
        [script, rest @ ..] if !script.starts_with('-') => run_script(script, rest),
        _ => {
            echo_err(format!("php stand-in: unsupported arguments {args:?}\n").as_bytes());
            ExitCode::from(255)
        }
    }
}
