<?php

// Records the raw answers of symfony/http-client-contracts' test server
// (`php -S` on Test/Fixtures/web/index.php, as TestHttpServer::start()
// runs it) to raw HTTP requests, for the Rust port of that server.
//
// Each answer is kept as pieces: bytes that arrive within 100 ms of each
// other are one piece, and a piece records the time (in tenths of a second)
// since the request was sent. Routes that never end are read for 1.5 s,
// and only the first 300 bytes are kept.
//
// Run by `scripts/record.sh http-client-test-server`.

$web = '/work/upstream/symfony/http-client-contracts/Test/Fixtures/web';
$port = 8057;
$server = proc_open(
    [\PHP_BINARY, '-dopcache.enable=0', '-dvariables_order=EGPCS', '-S', '127.0.0.1:'.$port],
    [0 => ['pipe', 'r'], 1 => ['file', '/dev/null', 'w'], 2 => ['file', '/dev/null', 'w']],
    $pipes,
    $web,
);
do {
    usleep(50000);
} while (!@fsockopen('127.0.0.1', $port));

function form(string $body): string
{
    return "Content-Type: application/x-www-form-urlencoded\r\nContent-Length: ".strlen($body)."\r\n\r\n".$body;
}

function json(string $body): string
{
    return "Content-Type: application/json\r\nContent-Length: ".strlen($body)."\r\n\r\n".$body;
}

$h = "Host: localhost:8057\r\n";
$multipart = "--b0und\r\nContent-Disposition: form-data; name=\"foo\"\r\n\r\nbar\r\n--b0und\r\nContent-Disposition: form-data; name=\"ccc\"\r\n\r\nddd\r\n--b0und--\r\n";
$requests = [
    'get' => "GET / HTTP/1.1\r\n{$h}Accept: */*\r\n\r\n",
    'get gzip' => "GET / HTTP/1.1\r\n{$h}Accept: */*\r\nAccept-Encoding: gzip\r\n\r\n",
    'get deflate' => "GET / HTTP/1.1\r\n{$h}Accept-Encoding: deflate\r\n\r\n",
    'get query' => "GET /?a=a&b=b HTTP/1.1\r\n{$h}\r\n",
    'get foo header' => "GET / HTTP/1.1\r\n{$h}Foo: baR\r\nFoo: Bar2\r\nX-Empty:\r\n\r\n",
    'get http 1.0' => "GET / HTTP/1.0\r\n{$h}\r\n",
    'get keep-alive' => "GET / HTTP/1.1\r\n{$h}Connection: keep-alive\r\n\r\n",
    'get proxy form' => "GET http://localhost:8057/ HTTP/1.1\r\n{$h}\r\n",
    'get proxy form 127' => "GET http://127.0.0.1:8057/ HTTP/1.1\r\nHost: 127.0.0.1:8057\r\n\r\n",
    'get basic auth' => "GET / HTTP/1.1\r\n{$h}Authorization: Basic Zm9vOmJhcg==\r\n\r\n",
    'get basic auth no password' => "GET / HTTP/1.1\r\n{$h}Authorization: Basic Zm9v\r\n\r\n",
    'get bearer' => "GET / HTTP/1.1\r\n{$h}Authorization: Bearer foobar\r\n\r\n",
    'get no host' => "GET / HTTP/1.1\r\n\r\n",
    'get utf8 header' => "GET / HTTP/1.1\r\n{$h}X-Utf: \xC3\xA9t\xC3\xA9\r\n\r\n",
    'get unknown' => "GET /unknown HTTP/1.1\r\n{$h}\r\n",
    'head head' => "HEAD /head HTTP/1.1\r\n{$h}\r\n",
    'get head' => "GET /head HTTP/1.1\r\n{$h}\r\n",
    'head root' => "HEAD / HTTP/1.1\r\n{$h}\r\n",
    'get 103' => "GET /103 HTTP/1.1\r\n{$h}\r\n",
    'get 404' => "GET /404 HTTP/1.1\r\n{$h}\r\n",
    'get 404 gzipped' => "GET /404-gzipped HTTP/1.1\r\n{$h}Accept-Encoding: gzip\r\n\r\n",
    'get 404 gzipped plain' => "GET /404-gzipped HTTP/1.1\r\n{$h}\r\n",
    'get 301 auth' => "GET /301 HTTP/1.1\r\n{$h}Authorization: Basic Zm9vOmJhcg==\r\n\r\n",
    'get 301 no auth' => "GET /301 HTTP/1.1\r\n{$h}\r\n",
    'get 301 bad tld' => "GET /301/bad-tld HTTP/1.1\r\n{$h}\r\n",
    'get 301 invalid' => "GET /301/invalid HTTP/1.1\r\n{$h}\r\n",
    'get 301 proxy' => "GET /301/proxy HTTP/1.1\r\n{$h}\r\n",
    'get 301 proxy form' => "GET http://localhost:8057/301/proxy HTTP/1.1\r\n{$h}\r\n",
    'get 302' => "GET /302 HTTP/1.1\r\n{$h}\r\n",
    'get 302 location' => "GET /302?location=http%3A%2F%2Flocalhost%3A8057%2Fhead HTTP/1.1\r\n{$h}\r\n",
    'get 302 auth' => "GET /302 HTTP/1.1\r\n{$h}Authorization: Basic Zm9vOmJhcg==\r\n\r\n",
    'get 302 relative' => "GET /302/relative HTTP/1.1\r\n{$h}\r\n",
    'get 304' => "GET /304 HTTP/1.1\r\n{$h}\r\n",
    'get 304 etag' => "GET /304/etag HTTP/1.1\r\n{$h}\r\n",
    'get 304 etag match' => "GET /304/etag HTTP/1.1\r\n{$h}If-None-Match: \"abc123\"\r\n\r\n",
    'post 307' => "POST /307 HTTP/1.1\r\n{$h}".form('foo=bar'),
    'get length broken' => "GET /length-broken HTTP/1.1\r\n{$h}\r\n",
    'post form' => "POST /post HTTP/1.1\r\n{$h}".form('foo=0123456789&bar%5B%5D=a&bar%5B%5D=b&x+y=1+2'),
    'post json' => "POST /post HTTP/1.1\r\n{$h}".json('{"foo":"bar","n":1}'),
    'post json list' => "POST /post HTTP/1.1\r\n{$h}".json('[1,2]'),
    'post text' => "POST /post HTTP/1.1\r\n{$h}Content-Type: text/plain\r\nContent-Length: 3\r\n\r\nfoo",
    'post empty' => "POST /post HTTP/1.1\r\n{$h}Content-Length: 0\r\n\r\n",
    'post no content type' => "POST /post HTTP/1.1\r\n{$h}Content-Length: 7\r\n\r\nfoo=bar",
    'put form' => "PUT /post HTTP/1.1\r\n{$h}".form('foo=bar'),
    'patch json' => "PATCH /post HTTP/1.1\r\n{$h}".json('{"foo":"bar"}'),
    'delete post' => "DELETE /post HTTP/1.1\r\n{$h}\r\n",
    'get post' => "GET /post HTTP/1.1\r\n{$h}\r\n",
    'post chunked' => "POST /post HTTP/1.1\r\n{$h}Content-Type: application/x-www-form-urlencoded\r\nTransfer-Encoding: chunked\r\n\r\n3\r\nfoo\r\n4\r\n=bar\r\n0\r\n\r\n",
    'post multipart' => "POST /post HTTP/1.1\r\n{$h}Content-Type: multipart/form-data; boundary=b0und\r\nContent-Length: ".strlen($multipart)."\r\n\r\n".$multipart,
    'get timeout header' => "GET /timeout-header HTTP/1.1\r\n{$h}\r\n",
    'get timeout body' => "GET /timeout-body HTTP/1.1\r\n{$h}\r\n",
    'get timeout long' => "GET /timeout-long HTTP/1.1\r\n{$h}\r\n",
    'get max duration' => "GET /max-duration HTTP/1.1\r\n{$h}\r\n",
    'get chunked' => "GET /chunked HTTP/1.1\r\n{$h}\r\n",
    'get chunked broken' => "GET /chunked-broken HTTP/1.1\r\n{$h}\r\n",
    'get gzip broken' => "GET /gzip-broken HTTP/1.1\r\n{$h}Accept-Encoding: gzip\r\n\r\n",
    'get json' => "GET /json HTTP/1.1\r\n{$h}\r\n",
    'get json 1' => "GET /json/1 HTTP/1.1\r\n{$h}\r\n",
    'get json 3 query' => "GET /json/3?x=y HTTP/1.1\r\n{$h}\r\n",
    'get custom' => "GET /custom HTTP/1.1\r\n{$h}\r\n",
    'get custom status' => "GET /custom?status=418 HTTP/1.1\r\n{$h}\r\n",
    'get custom 500' => "GET /custom?status=500 HTTP/1.1\r\n{$h}\r\n",
    'get custom headers' => "GET /custom?status=200&headers%5B%5D=X-Foo%3A%20bar&headers%5B%5D=Set-Cookie%3A%20a%3Db HTTP/1.1\r\n{$h}\r\n",
    'get custom location' => "GET /custom?status=302&headers%5B%5D=Location%3A%20%2Fjson HTTP/1.1\r\n{$h}\r\n",
    'options star' => "OPTIONS * HTTP/1.1\r\n{$h}\r\n",
    'get encoded path' => "GET /%2F%3F?q=%C3%A9 HTTP/1.1\r\n{$h}\r\n",
];

$out = [];
foreach ($requests as $name => $request) {
    $socket = stream_socket_client('tcp://127.0.0.1:'.$port, $errno, $errstr, 5);
    $start = microtime(true);
    fwrite($socket, $request);
    stream_set_blocking($socket, false);
    $pieces = [];
    $last = null;
    $complete = true;
    while (true) {
        $now = microtime(true);
        if ($now - $start > 1.5) {
            $complete = false;
            break;
        }
        $r = [$socket];
        $w = $e = null;
        if (!stream_select($r, $w, $e, 0, 20000)) {
            continue;
        }
        $data = fread($socket, 65536);
        if ('' === $data || false === $data) {
            if (feof($socket)) {
                break;
            }
            continue;
        }
        $now = microtime(true);
        if (null !== $last && $now - $last < 0.1) {
            $pieces[\count($pieces) - 1][1] .= $data;
        } else {
            $pieces[] = [(int) round(($now - $start) * 10), $data];
        }
        $last = $now;
    }
    fclose($socket);
    if (!$complete) {
        // An endless answer: its start is enough.
        $pieces = [[$pieces[0][0], substr($pieces[0][1], 0, 300)]];
    }
    $out[] = [
        'name' => $name,
        'request' => base64_encode($request),
        'pieces' => array_map(static fn ($p) => [$p[0], base64_encode($p[1])], $pieces),
        'complete' => $complete,
    ];
}

// The status line `php -S` writes for each code `http_response_code()`
// can set.
$reasons = [];
foreach (range(100, 599) as $code) {
    $socket = stream_socket_client('tcp://127.0.0.1:'.$port, $errno, $errstr, 5);
    fwrite($socket, "HEAD /custom?status={$code} HTTP/1.1\r\n{$h}\r\n");
    stream_set_timeout($socket, 2);
    $reasons[$code] = rtrim((string) fgets($socket), "\r\n");
    fclose($socket);
}

proc_terminate($server);
echo json_encode(['php' => \PHP_VERSION, 'answers' => $out, 'status_lines' => $reasons], \JSON_PRETTY_PRINT | \JSON_UNESCAPED_SLASHES), "\n";
