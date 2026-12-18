<?php
// symfony/debug-bundle Command/ServerDumpPlaceholderCommand vectors
// (scripts/record.sh debug-bundle-server-dump-placeholder) for
// crates/debug-bundle/tests/data/server_dump_placeholder.json: the name,
// description, help and synopsis it copies from ServerDumpCommand, the
// description of its "format" option, and the status, display and error
// output of running it (once with the error output captured separately).

require __DIR__.'/lib/upstream_install.php';
upstream_install('symfony/debug-bundle', ['symfony/console', 'symfony/var-dumper']);

use Symfony\Bundle\DebugBundle\Command\ServerDumpPlaceholderCommand;
use Symfony\Component\Console\Tester\CommandTester;

$command = new ServerDumpPlaceholderCommand();

$tester = new CommandTester($command);
$status = $tester->execute([], ['decorated' => false]);
$display = $tester->getDisplay(true);

$separate = new CommandTester(new ServerDumpPlaceholderCommand());
$separateStatus = $separate->execute([], ['decorated' => false, 'capture_stderr_separately' => true]);

echo json_encode([
    'name' => $command->getName(),
    'description' => $command->getDescription(),
    'help' => $command->getHelp(),
    'synopsis' => $command->getSynopsis(),
    'format_description' => $command->getDefinition()->getOption('format')->getDescription(),
    'status' => $status,
    'display' => $display,
    'separate' => [
        'status' => $separateStatus,
        'display' => $separate->getDisplay(true),
        'error_output' => $separate->getErrorOutput(true),
    ],
], JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES), "\n";
