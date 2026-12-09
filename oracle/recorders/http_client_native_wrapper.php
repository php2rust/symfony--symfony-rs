<?php

// Records PHP's http:// stream wrapper as NativeHttpClient uses it:
// fopen($url, 'r', false, $context) with the context NativeHttpClient
// builds (follow_location off, ignore_errors on, auto_decode off). A small
// TCP server in a child process logs each raw request and answers with
// canned bytes chosen by the request path. For each case this keeps the
// raw request, `wrapper_data`, the body as read, the stream notifications,
// and the warning fopen() raised; the canned answers are kept too, so a
// test can serve them again.
//
// Run by `scripts/record.sh http-client-native-wrapper`.

$port = 8058;
$log = sys_get_temp_dir().'/wrapper-requests';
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
    if (preg_match('/^content-length: *(\d+)/mi', $request, $m) && $m[1] > 0) {
        $request .= fread($c, (int) $m[1]);
    }
    if ('' === $request) {
        // The readiness probe.
        fclose($c);
        continue;
    }
    preg_match('#^\S+ (?:http://[^/]+)?(/[^ ?]*)#', $request, $m);
    file_put_contents($argv[3].'/'.(++$n), $request);
    $answer = base64_decode($answers[$m[1] ?? '/'] ?? $answers['/']);
    foreach (explode("\0PAUSE\0", $answer) as $i => $piece) {
        if ($i) { usleep(200000); }
        fwrite($c, $piece);
    }
    fclose($c);
}
PHP;

$answers = [
    '/' => "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: 5\r\n\r\nhello",
    '/chunked' => "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n5\r\nhello\r\n0\r\n\r\n",
    '/103' => "HTTP/1.1 103 Early Hints\r\nLink: </a.css>\r\n\r\nHTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok",
    '/100' => "HTTP/1.1 100 Continue\r\n\r\nHTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok",
    '/404' => "HTTP/1.1 404 Not Found\r\nContent-Length: 3\r\n\r\nnop",
    '/301' => "HTTP/1.1 301 Moved Permanently\r\nLocation: /\r\nContent-Length: 0\r\n\r\n",
    '/no-reason' => "HTTP/1.1 200\r\nContent-Length: 2\r\n\r\nok",
    '/http10' => "HTTP/1.0 200 OK\r\n\r\nuntil close",
    '/close' => "HTTP/1.1 200 OK\r\nConnection: close\r\n\r\nuntil close",
    '/lf' => "HTTP/1.1 200 OK\nX-Lf: 1\nContent-Length: 2\n\nok",
    '/folded' => "HTTP/1.1 200 OK\r\nX-Folded: a\r\n b\r\nContent-Length: 2\r\n\r\nok",
    '/cookies' => "HTTP/1.1 200 OK\r\nSet-Cookie: a=1\r\nSet-Cookie: b=2\r\nContent-Length: 2\r\n\r\nok",
    '/spaces' => "HTTP/1.1 200 OK\r\nX-Spaces:   a b  \r\nX-Empty:\r\nContent-Length: 2\r\n\r\nok",
    '/garbage' => "garbage\r\n\r\n",
    '/http2' => "HTTP/2 200\r\nContent-Length: 2\r\n\r\nok",
    '/500' => "HTTP/1.1 500 Internal Server Error\r\nContent-Length: 0\r\n\r\n",
    '/slow-body' => "HTTP/1.1 200 OK\r\nContent-Length: 6\r\n\r\nabc\0PAUSE\0def",
    '/slow-head' => "HTTP/1.1 200 OK\r\n\0PAUSE\0Content-Length: 2\r\n\r\nok",
    '/empty' => '',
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

function context(array $http): array
{
    return $http + [
        'protocol_version' => '1.1',
        'method' => 'GET',
        'content' => '',
        'ignore_errors' => true,
        'auto_decode' => false,
        'timeout' => 5,
        'follow_location' => false,
        'header' => ['Host: 127.0.0.1:8058', 'Accept: */*', 'User-Agent: Symfony HttpClient (Native)', 'Accept-Encoding: gzip'],
    ];
}

$cases = [
    'get' => ['/', []],
    'get http 1.0' => ['/', ['protocol_version' => '1.0']],
    'get no headers' => ['/', ['header' => []]],
    'get header string' => ['/', ['header' => "Host: 127.0.0.1:8058\r\nX-A: 1"]],
    'get user agent option' => ['/', ['header' => ['Host: 127.0.0.1:8058'], 'user_agent' => 'UA']],
    'post body' => ['/', ['method' => 'POST', 'content' => 'a=b', 'header' => ['Host: 127.0.0.1:8058', 'Content-Type: application/x-www-form-urlencoded']]],
    'post body no type' => ['/', ['method' => 'POST', 'content' => 'a=b', 'header' => ['Host: 127.0.0.1:8058']]],
    'post body length given' => ['/', ['method' => 'POST', 'content' => 'a=b', 'header' => ['Host: 127.0.0.1:8058', 'Content-Length: 3', 'Content-Type: text/plain']]],
    'post empty' => ['/', ['method' => 'POST', 'content' => '', 'header' => ['Host: 127.0.0.1:8058', 'Content-Length: 0']]],
    'put body' => ['/', ['method' => 'PUT', 'content' => 'x', 'header' => ['Host: 127.0.0.1:8058', 'Content-Type: text/plain']]],
    'head' => ['/', ['method' => 'HEAD']],
    'host header absent' => ['/', ['header' => ['Accept: */*']]],
    'connection header' => ['/', ['header' => ['Host: 127.0.0.1:8058', 'Connection: keep-alive']]],
    'proxy full uri' => ['/', ['proxy' => 'tcp://127.0.0.1:8058', 'request_fulluri' => true]],
    'proxy' => ['/', ['proxy' => 'tcp://127.0.0.1:8058']],
    'query' => ['/?a=b&c', []],
    'chunked' => ['/chunked', []],
    '103' => ['/103', []],
    '100' => ['/100', []],
    '404' => ['/404', []],
    '404 no ignore errors' => ['/404', ['ignore_errors' => false]],
    '301' => ['/301', []],
    'no reason' => ['/no-reason', []],
    'http 1.0 answer' => ['/http10', []],
    'connection close answer' => ['/close', []],
    'lf answer' => ['/lf', []],
    'folded header' => ['/folded', []],
    'cookies' => ['/cookies', []],
    'spaces' => ['/spaces', []],
    'garbage' => ['/garbage', []],
    'http2 answer' => ['/http2', []],
    '500' => ['/500', []],
    'slow body' => ['/slow-body', []],
    'slow head' => ['/slow-head', []],
    'empty answer' => ['/empty', []],
    'gzip' => ['/gzip', []],
    'gzip auto decode' => ['/gzip', ['auto_decode' => true]],
    'timeout in head' => ['/slow-head', ['timeout' => 0.1]],
    'timeout in body' => ['/slow-body', ['timeout' => 0.1]],
    'protocol version 1' => ['/', ['protocol_version' => '1']],
    'protocol version float' => ['/', ['protocol_version' => 1.0]],
    'url user info' => ['@foo:bar%3Dbar', []],
    'url user only' => ['@foo', []],
    'url user info and authorization' => ['@foo:bar', ['header' => ['Host: 127.0.0.1:8058', 'Authorization: Bearer x']]],
    'refused' => ['http://127.0.0.1:8061/', []],
    'unknown host' => ['http://unknown.invalid/', []],
];

$out = [];
$n = 0;
foreach ($cases as $name => [$path, $http]) {
    $notifications = [];
    $context = stream_context_create(['http' => context($http)], ['notification' => static function (int $code, int $severity, ?string $msg, int $msgCode, int $dlNow, int $dlSize) use (&$notifications) {
        $notifications[] = [$code, $severity, $msg, $msgCode, $dlNow, $dlSize];
    }]);
    $warning = null;
    set_error_handler(static function ($type, $msg) use (&$warning) {
        $warning = [$type, $msg];

        return true;
    });
    $url = match (true) {
        str_starts_with($path, 'http') => $path,
        str_starts_with($path, '@') => 'http://'.substr($path, 1).'@127.0.0.1:'.$port.'/',
        default => 'http://127.0.0.1:'.$port.$path,
    };
    $h = fopen($url, 'r', false, $context);
    restore_error_handler();
    $meta = $h ? stream_get_meta_data($h) : null;
    $body = null;
    $reads = [];
    if ($h) {
        stream_set_blocking($h, false);
        $deadline = microtime(true) + 2;
        $body = '';
        while (!feof($h) && microtime(true) < $deadline) {
            $r = [$h];
            $w = $e = null;
            stream_select($r, $w, $e, 0, 50000);
            $data = (string) fread($h, 16372);
            if (stream_get_meta_data($h)['timed_out']) {
                $reads[] = 'TIMED OUT';
                break;
            }
            if ('' !== $data) {
                $reads[] = base64_encode($data);
                $body .= $data;
            }
        }
        fclose($h);
    }
    usleep(20000);
    $request = str_starts_with($path, 'http') ? false : @file_get_contents($log.'/'.(++$n));
    if (false === $request) {
        --$n;
        $request = null;
    }
    $out[] = [
        'name' => $name,
        'path' => $path,
        'context' => context($http),
        'request' => null === $request ? null : base64_encode($request),
        'opened' => (bool) $h,
        'warning' => $warning,
        'wrapper_data' => $meta['wrapper_data'] ?? null,
        'meta' => null === $meta ? null : array_diff_key($meta, ['wrapper_data' => 1, 'uri' => 1]),
        'reads' => $reads,
        'notifications' => $notifications,
    ];
}

proc_terminate($server);
echo json_encode(['php' => \PHP_VERSION, 'answers' => array_map('base64_encode', $answers), 'cases' => $out], \JSON_PRETTY_PRINT | \JSON_UNESCAPED_SLASHES | \JSON_INVALID_UTF8_SUBSTITUTE), "\n";
