<?php
// symfony/error-handler HtmlErrorRenderer logs tab (views/logs.html.php)
// vectors (scripts/record.sh error-handler-logs-view) for
// crates/error-handler/tests/data/logs_view.json: for each case, the
// records a DebugLoggerInterface gives, its countErrors(), and the logs
// tab of the page renderException() writes, cut from the first
// '<div class="tab ' to the Stack Trace tab. Timestamps are shown in
// UTC.
//
// A context value {"silenced": severity} is a SilencedErrorContext with
// that severity, {"error_exception": severity} an \ErrorException.

require __DIR__.'/lib/upstream_install.php';
upstream_install('symfony/error-handler', ['symfony/http-kernel']);

use Symfony\Component\ErrorHandler\ErrorRenderer\HtmlErrorRenderer;
use Symfony\Component\ErrorHandler\Exception\FlattenException;
use Symfony\Component\ErrorHandler\Exception\SilencedErrorContext;
use Symfony\Component\HttpFoundation\Request;
use Symfony\Component\HttpKernel\Log\DebugLoggerInterface;
use Psr\Log\AbstractLogger;

date_default_timezone_set('UTC');

$record = fn (int $priority, string $name, string $message, array $context = [], ?string $channel = 'app', int $timestamp = 1734567890) => array_filter([
    'timestamp' => $timestamp,
    'message' => $message,
    'priority' => $priority,
    'priorityName' => $name,
    'context' => $context,
    'channel' => $channel,
], fn ($v, $k) => 'channel' !== $k || null !== $v, \ARRAY_FILTER_USE_BOTH);

$cases = [
    'no logs' => ['logs' => [], 'errors' => 0],
    'with channel' => [
        'logs' => [
            $record(400, 'ERROR', 'Uncaught PHP Exception RuntimeException: "Foo" at <file> & more', ['exception' => ['error_exception' => \E_WARNING]]),
            $record(300, 'WARNING', 'Disk {disk} is {percent}% full', ['disk' => '/dev/sda1', 'percent' => 93.5, 'ok' => false]),
            $record(200, 'INFO', 'User Deprecated: {what} is deprecated', ['what' => 'Foo::bar()', 'exception' => ['silenced' => \E_USER_DEPRECATED]], 'php', 1734570000),
            $record(200, 'INFO', 'Deprecated: old call', ['exception' => ['error_exception' => \E_DEPRECATED]], 'php'),
            $record(100, 'DEBUG', 'Notified event "{event}" to listener "{listener}" {0} {missing} {list}', ['event' => 'kernel.request', 'listener' => 'Foo::onKernelRequest', 0 => 7, 'list' => [1, 2], 'unicode' => 'él/é'], 'event'),
            $record(200, 'INFO', 'No context <b>here</b> {x}', [], 'request'),
            $record(250, 'NOTICE', 'Notice with "quotes"', ['flag' => true], 'request'),
        ],
        'errors' => 2,
    ],
    'without channel' => [
        'logs' => [
            $record(500, 'CRITICAL', 'Critical {code}', ['code' => 42], null),
            $record(200, 'INFO', 'Matched route "{route}".', ['route' => 'home', 'route_parameters' => ['_route' => 'home']], null, 86399),
        ],
        'errors' => 1,
    ],
];

function context_value(mixed $value): mixed
{
    if (\is_array($value) && 1 === \count($value) && isset($value['silenced'])) {
        return new SilencedErrorContext($value['silenced'], '/app/src/Foo.php', 12);
    }
    if (\is_array($value) && 1 === \count($value) && isset($value['error_exception'])) {
        return new \ErrorException('boom', 0, $value['error_exception'], '/app/src/Foo.php', 12);
    }
    if (\is_array($value)) {
        return array_map(context_value(...), $value);
    }

    return $value;
}

$out = [];
foreach ($cases as $name => $case) {
    $logs = array_map(fn ($log) => ['context' => context_value($log['context'])] + $log, $case['logs']);
    $logger = new class($logs, $case['errors']) extends AbstractLogger implements DebugLoggerInterface {
        public function __construct(private array $logs, private int $errors)
        {
        }

        public function log($level, \Stringable|string $message, array $context = []): void
        {
        }

        public function getLogs(?Request $request = null): array
        {
            return $this->logs;
        }

        public function countErrors(?Request $request = null): int
        {
            return $this->errors;
        }

        public function clear(): void
        {
        }
    };
    $renderer = new HtmlErrorRenderer(true, null, null, null, '', $logger);
    $render = new \ReflectionMethod($renderer, 'renderException');
    // No file and no trace: no file excerpt (of this recorder) on the page.
    $exception = FlattenException::createFromThrowable(new \RuntimeException('Foo'));
    $exception->setTrace([], '/app/src/Kernel.php', 10);
    $page = $render->invoke($renderer, $exception, 'views/exception.html.php');
    $start = strpos($page, '<div class="tab ');
    $end = strrpos(substr($page, 0, strpos($page, 'Stack Trace')), '<div class="tab">');
    $out[$name] = ['logs' => $case['logs'], 'errors' => $case['errors'], 'tab' => substr($page, $start, $end - $start)];
}

echo json_encode($out, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_PRESERVE_ZERO_FRACTION), "\n";
