<?php
// The payloads and expected remote events of the request parser tests of the
// mailer and notifier bridges (AbstractRequestParserTestCase::getPayloads()):
// every file under a bridge's Tests/Webhook/Fixtures that has a PHP file of
// the same name next to it, by its path from Fixtures, with its contents
// ("payload") and that PHP file included as the test case includes it
// ("expected", typed JSON: lib/typed.php), for
// crates/<bridge>/tests/data/webhook_fixtures.json (scripts/record.sh
// webhook-fixtures). An event is recorded as its (array) cast, so its
// private properties keep their mangled names; an uninitialized property
// (a date that was never set) is left out, as the cast leaves it out.
//
// Usage: php webhook_fixtures.php <fixtures dir>
// The fixtures load symfony/remote-event from upstream/ (pinned in
// parity/packages.tsv).

require __DIR__.'/lib/typed.php';

spl_autoload_register(function (string $class): void {
    $prefix = 'Symfony\\Component\\RemoteEvent\\';
    if (str_starts_with($class, $prefix)) {
        require dirname(__DIR__, 2).'/upstream/symfony/remote-event/'.str_replace('\\', '/', substr($class, strlen($prefix))).'.php';
    }
});

function typed_event(mixed $v): array
{
    return match (true) {
        \is_array($v) => ['array', array_map(fn ($k) => [typed_value($k), typed_event($v[$k])], array_keys($v))],
        $v instanceof \Symfony\Component\RemoteEvent\RemoteEvent => ['object', $v::class, typed_pairs((array) $v)],
        default => typed_value($v),
    };
}

$dir = $argv[1] ?? throw new \InvalidArgumentException('Usage: webhook_fixtures.php <fixtures dir>');
$files = [];
foreach (new \RecursiveIteratorIterator(new \RecursiveDirectoryIterator($dir, \RecursiveDirectoryIterator::SKIP_DOTS)) as $file) {
    $php = substr($file->getPathname(), 0, -strlen($file->getExtension())).'php';
    if ('php' !== $file->getExtension() && is_file($php)) {
        $files[$file->getPathname()] = $php;
    }
}
ksort($files);

$out = [];
foreach ($files as $file => $php) {
    $out[substr($file, strlen(rtrim($dir, '/')) + 1)] = [
        'payload' => file_get_contents($file),
        'expected' => typed_event(include $php),
    ];
}
echo json_encode($out, \JSON_PRETTY_PRINT | \JSON_UNESCAPED_SLASHES | \JSON_THROW_ON_ERROR), "\n";
