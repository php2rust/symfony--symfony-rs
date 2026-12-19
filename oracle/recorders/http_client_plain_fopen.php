<?php

// Records PHP's http:// stream wrapper as plain code opens it:
// fopen($url, 'r') with no context, then blocking reads, as a body part
// of HttpClientTrait::normalizeBody() is read. A small TCP server in a
// child process logs each raw request and answers with canned bytes
// chosen by the request path. For each case this keeps the raw request,
// the warning fopen() raised, stream_get_meta_data() (whole), fstat(),
// ftell(), fseek() and fflush() with their warnings, and the reads. It also records
// stream_get_meta_data() and fstat() of a stream opened through a user
// stream wrapper (stream_wrapper_register()).
//
// Run by `scripts/record.sh http-client-plain-fopen`.

$port = 8066;
$log = sys_get_temp_dir().'/plain-fopen-requests';
@mkdir($log);

$serverCode = <<<'PHP'
$answers = json_decode(base64_decode($argv[2]), true);
$server = stream_socket_server('tcp://127.0.0.1:'.$argv[1]);
$n = 0;
while ($c = stream_socket_accept($server, 30)) {
    $request = '';
    while (!str_contains($request, "\r\n\r\n") && '' !== ($l = (string) fgets($c))) {
        $request .= $l;
    }
    if ('' === $request) {
        fclose($c);
        continue;
    }
    preg_match('#^\S+ (/[^ ?]*)#', $request, $m);
    file_put_contents($argv[3].'/'.(++$n), $request);
    fwrite($c, base64_decode($answers[$m[1] ?? '/'] ?? $answers['/']));
    fclose($c);
}
PHP;

$answers = [
    '/' => "HTTP/1.1 200 OK\r\nContent-Type: image/png\r\nContent-Length: 5\r\n\r\nhello",
    '/a/b.png' => "HTTP/1.1 200 OK\r\nContent-Type: image/png\r\nContent-Length: 5\r\n\r\nhello",
    '/chunked' => "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n5\r\nhello\r\n0\r\n\r\n",
    '/404' => "HTTP/1.1 404 Not Found\r\nContent-Length: 3\r\n\r\nnop",
    '/500' => "HTTP/1.1 500 Internal Server Error\r\nContent-Length: 0\r\n\r\n",
    '/301' => "HTTP/1.1 301 Moved Permanently\r\nLocation: /\r\nContent-Length: 0\r\n\r\n",
    '/http10' => "HTTP/1.0 200 OK\r\n\r\nuntil close",
    '/gzip' => "HTTP/1.1 200 OK\r\nContent-Encoding: gzip\r\nContent-Length: ".strlen(gzencode('hello'))."\r\n\r\n".gzencode('hello'),
];
$server = proc_open(
    [\PHP_BINARY, '-r', $serverCode, (string) $port, base64_encode(json_encode(array_map('base64_encode', $answers))), $log],
    [0 => ['pipe', 'r'], 1 => ['file', '/dev/null', 'w'], 2 => ['file', '/dev/null', 'w']],
    $pipes,
);
do {
    usleep(50000);
} while (!@fsockopen('127.0.0.1', $port));

$warnings = [];
set_error_handler(static function ($type, $msg) use (&$warnings) {
    $warnings[] = [$type, $msg];

    return true;
});

$out = [];
$n = 0;
foreach (['/', '/a/b.png', '/a/b.png?x=1', '/chunked', '/404', '/500', '/301', '/http10', '/gzip'] as $path) {
    $warnings = [];
    $url = 'http://127.0.0.1:'.$port.$path;
    $h = fopen($url, 'r');
    $case = ['path' => $path, 'opened' => (bool) $h, 'open_warnings' => $warnings];
    if ($h) {
        $meta = stream_get_meta_data($h);
        $case['meta_keys'] = array_keys($meta);
        $case['meta'] = $meta;
        $case['fstat'] = fstat($h);
        $case['ftell'] = ftell($h);
        $case['feof'] = feof($h);
        $warnings = [];
        $case['fseek_end'] = fseek($h, 0, \SEEK_END);
        $case['fseek_end_warnings'] = $warnings;
        $warnings = [];
        $case['fseek_start'] = fseek($h, 0);
        $case['fseek_start_warnings'] = $warnings;
        $reads = [];
        while (!feof($h)) {
            $data = fread($h, 8192);
            $reads[] = false === $data ? false : base64_encode($data);
        }
        $case['reads'] = $reads;
        $case['ftell_after'] = ftell($h);
        $case['meta_after'] = array_diff_key(stream_get_meta_data($h), ['wrapper_data' => 1]);
        $warnings = [];
        $case['fflush'] = fflush($h);
        $case['fflush_warnings'] = $warnings;
        $warnings = [];
        $case['fwrite'] = fwrite($h, 'x');
        $case['fwrite_warnings'] = $warnings;
        fclose($h);
    }
    usleep(20000);
    $request = @file_get_contents($log.'/'.(++$n));
    $case['requests'] = [];
    while (false !== $request) {
        $case['requests'][] = base64_encode($request);
        $request = @file_get_contents($log.'/'.(++$n));
    }
    --$n;
    $out[] = $case;
}

proc_terminate($server);

final class RecorderWrapper
{
    public $context;
    private int $position = 0;

    public function stream_open(string $path, string $mode, int $options, ?string &$openedPath): bool
    {
        return true;
    }

    public function stream_read(int $count): string|false
    {
        $data = substr('hello', $this->position, $count);
        $this->position += strlen($data);

        return $data;
    }

    public function stream_eof(): bool
    {
        return 5 <= $this->position;
    }

    public function stream_stat(): array
    {
        return [];
    }
}

stream_wrapper_register('recorder', RecorderWrapper::class);
$warnings = [];
$h = fopen('recorder://x/y.txt', 'r');
$meta = stream_get_meta_data($h);
$user = [
    'meta_keys' => array_keys($meta),
    'meta' => array_diff_key($meta, ['wrapper_data' => 1]),
    'wrapper_data' => get_debug_type($meta['wrapper_data']),
    'fstat' => fstat($h),
    'fflush' => [fflush($h), $warnings],
];

echo json_encode(['php' => \PHP_VERSION, 'port' => $port, 'answers' => array_map('base64_encode', $answers), 'cases' => $out, 'user_space' => $user], \JSON_PRETTY_PRINT | \JSON_UNESCAPED_SLASHES | \JSON_INVALID_UTF8_SUBSTITUTE), "\n";
