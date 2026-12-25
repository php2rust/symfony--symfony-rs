<?php
// The `server:log` command (ServerLogCommand) on recorded payloads
// (scripts/record.sh monolog-server-log-command): for each case, the
// lines ServerLogHandler sends (base64 of serialize()), the command's
// options, and what it prints. The command runs in a child process on a
// free port; the parent sends the lines, closes the connection, waits,
// and stops the child. Undecorated cases do not show the client's
// background colour (a PHP resource id); decorated cases give every record
// a log_id, which picks the colour instead.
//
// Monolog comes from the demo's vendor/ (or MONOLOG_AUTOLOAD); the Symfony
// packages from their pinned checkouts in upstream/ (upstream_install()). ORACLE_PHP names the
// PHP command for the child when PHP_BINARY alone does not run.
//
// Output: crates/monolog-bridge/tests/data/server_log_command.json

ini_set('display_errors', 'stderr');
error_reporting(E_ALL & ~E_DEPRECATED & ~E_USER_DEPRECATED);

require getenv('MONOLOG_AUTOLOAD') ?: '/demo/vendor/autoload.php';
require __DIR__.'/lib/upstream_install.php';
upstream_install('symfony/monolog-bridge', ['symfony/console', 'symfony/var-dumper', 'symfony/expression-language']);

use Monolog\Level;
use Monolog\LogRecord;
use Symfony\Bridge\Monolog\Command\ServerLogCommand;
use Symfony\Bridge\Monolog\Formatter\VarDumperFormatter;
use Symfony\Component\Console\Input\ArrayInput;
use Symfony\Component\Console\Output\OutputInterface;
use Symfony\Component\Console\Output\StreamOutput;

if (($argv[1] ?? '') === 'serve') {
    $options = json_decode($argv[2], true, 512, \JSON_THROW_ON_ERROR);
    $output = new StreamOutput(\STDOUT, $options['verbosity'], $options['decorated']);
    $command = new ServerLogCommand();
    $command->run(new ArrayInput($options['input']), $output);
    exit(0);
}

/** The line ServerLogHandler sends for a record. */
function payload(Level $level, string $message, array $context = [], array $extra = [], string $channel = 'app'): string
{
    $record = new LogRecord(
        new \DateTimeImmutable('2026-12-18 14:15:16.123456', new \DateTimeZone('UTC')),
        $channel,
        $level,
        $message,
        $context,
        $extra,
    );
    $formatted = (new VarDumperFormatter())->format($record);
    foreach (['log_uuid', 'uuid', 'uid'] as $key) {
        if (isset($record->extra[$key])) {
            $formatted['log_id'] = $record->extra[$key];
            break;
        }
    }
    if (isset($formatted['datetime']) && $formatted['datetime'] instanceof \DateTimeInterface) {
        $formatted['datetime'] = $formatted['datetime']->format('Y-m-d\TH:i:s.uP');
    }

    return base64_encode(serialize($formatted))."\n";
}

$records = [
    payload(Level::Info, 'User {user} logged in', ['user' => 'alice']),
    payload(Level::Error, 'Payment failed', ['amount' => 12.5, 'tags' => ['a', 'b']], ['request' => 'r1'], 'payment'),
    payload(Level::Debug, 'Cache miss', [], [], 'cache'),
];
$withIds = [
    payload(Level::Warning, 'First', [], ['uid' => 'ab']),
    payload(Level::Notice, 'Second', ['k' => true], ['uuid' => 'zz']),
    payload(Level::Critical, 'Third', [], ['log_uuid' => '1']),
];

$cases = [
    'plain' => [$records, [], OutputInterface::VERBOSITY_NORMAL, false],
    'debug_verbosity' => [$records, [], OutputInterface::VERBOSITY_DEBUG, false],
    'filter' => [$records, ['--filter' => "level > 200 or channel in ['cache']"], OutputInterface::VERBOSITY_NORMAL, false],
    'format' => [$records, ['--format' => '%level_name% %channel%: %message%\n', '--date-format' => 'Y'], OutputInterface::VERBOSITY_NORMAL, false],
    'not_a_record' => [[base64_encode(serialize('text'))."\n", "%%%\n", $records[0]], [], OutputInterface::VERBOSITY_NORMAL, false],
    'decorated_log_ids' => [$withIds, [], OutputInterface::VERBOSITY_NORMAL, true],
];

$out = [];
foreach ($cases as $name => [$lines, $input, $verbosity, $decorated]) {
    $probe = stream_socket_server('tcp://127.0.0.1:0');
    $host = stream_socket_get_name($probe, false);
    fclose($probe);
    $options = ['input' => ['--host' => $host] + $input, 'verbosity' => $verbosity, 'decorated' => $decorated];
    $child = proc_open([getenv('ORACLE_PHP') ?: \PHP_BINARY, __FILE__, 'serve', json_encode($options)], [1 => ['pipe', 'w'], 2 => ['pipe', 'w']], $pipes);
    $client = false;
    for ($i = 0; $i < 100 && !$client; ++$i) {
        usleep(50000);
        $client = @stream_socket_client('tcp://'.$host);
    }
    if (!$client) {
        fwrite(\STDERR, "$name: the server did not start: ".stream_get_contents($pipes[2]));
        exit(1);
    }
    foreach ($lines as $line) {
        fwrite($client, $line);
    }
    fclose($client);
    usleep(700000);
    // SIGKILL: the child can ignore SIGTERM in a container.
    proc_terminate($child, 9);
    $printed = stream_get_contents($pipes[1]);
    $errors = stream_get_contents($pipes[2]);
    proc_close($child);
    $out[] = [
        'name' => $name,
        'input' => $input,
        'verbosity' => $verbosity,
        'decorated' => $decorated,
        'lines' => $lines,
        'output' => $printed,
        'errors' => $errors,
    ];
}

echo json_encode($out, \JSON_PRETTY_PRINT | \JSON_UNESCAPED_SLASHES | \JSON_UNESCAPED_UNICODE | \JSON_THROW_ON_ERROR), "\n";
