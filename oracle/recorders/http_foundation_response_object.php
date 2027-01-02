<?php
// Responses, their headers and cookies as PHP code makes and uses them
// (scripts/record.sh http-foundation-response). Each case makes one object
// and calls methods of it or of its headers; the record has the calls and
// what each of them gives, so crates/http-foundation/tests/
// response_object_recorded.rs makes the same calls by name.
//
//   php http_foundation_response_object.php

require '/demo/vendor/autoload.php';

use Symfony\Component\HttpFoundation\BinaryFileResponse;
use Symfony\Component\HttpFoundation\Cookie;
use Symfony\Component\HttpFoundation\File\File;
use Symfony\Component\HttpFoundation\JsonResponse;
use Symfony\Component\HttpFoundation\RedirectResponse;
use Symfony\Component\HttpFoundation\Request;
use Symfony\Component\HttpFoundation\Response;
use Symfony\Component\HttpFoundation\StreamedResponse;

const FILES = '/tmp/response_files';
const DATE = ['Date' => 'Fri, 01 Jan 2027 10:00:00 GMT'];

// An argument that is an object: ['@new', class, arguments].
$cookie = static fn (mixed ...$arguments) => ['@new', Cookie::class, $arguments];
$date = static fn (string $class, string $text) => ['@new', $class, [$text]];
$request = static fn (string $uri, array $headers = []) => ['@request', $uri, $headers];

// a file of 2020-01-01 in the directory FILES, a closure that writes a text
$file = static fn (string $name) => ['@file', $name, 'the content'];
$writes = static fn (string $text) => ['@closure', 'writes', $text];
$throws = static fn (string $text) => ['@closure', 'throws', $text];

$cases = [
    'an_empty_response' => [Response::class, [], [
        ['', 'getContent'], ['', 'getStatusCode'], ['', 'getProtocolVersion'], ['', 'getCharset'], ['', 'isOk'],
        ['', 'isEmpty'], ['', 'isRedirect'], ['headers', 'get', 'cache-control'], ['', 'getEtag'], ['', 'getMaxAge'],
    ]],
    'a_response_with_its_setters' => [Response::class, ['Hello', 404, DATE + ['X-One' => 'a', 'x-two' => ['b', 'c']]], [
        ['', 'isNotFound'], ['', 'isClientError'], ['', 'setContent', 'New'], ['', 'getContent'], ['', 'setContent', null],
        ['', 'getContent'], ['', 'setStatusCode', 503, 'Later'], ['', 'isServerError'], ['', 'setProtocolVersion', '1.1'],
        ['', 'setCharset', 'UTF-8'], ['', 'getCharset'], ['', '__toString'], ['', 'setStatusCode', 200], ['', 'isSuccessful'],
        ['', 'isInvalid'], ['', 'isInformational'], ['', 'isRedirection'], ['', 'isForbidden'],
    ]],
    'the_cache_of_a_response' => [Response::class, ['', 200, DATE + ['Age' => '10']], [
        ['', 'setPublic'], ['', 'setMaxAge', 600], ['', 'getMaxAge'], ['', 'setSharedMaxAge', 300], ['', 'getMaxAge'], ['', 'getAge'],
        ['', 'getTtl'], ['', 'isCacheable'], ['', 'isFresh'], ['', 'isValidateable'], ['', 'setTtl', 50], ['', 'setClientTtl', 20],
        ['', 'setStaleIfError', 5], ['', 'setStaleWhileRevalidate', 6], ['', 'setImmutable'], ['', 'isImmutable'],
        ['', 'setImmutable', false], ['headers', 'get', 'Cache-Control'], ['', 'mustRevalidate'], ['', 'expire'],
        ['headers', 'get', 'Age'], ['', 'setPrivate'], ['headers', 'get', 'Cache-Control'],
    ]],
    'the_dates_of_a_response' => [Response::class, ['', 200, DATE], [
        ['', 'getDate'], ['', 'setDate', $date(DateTime::class, '2026-02-03 04:05:06 +0200')], ['', 'getDate'],
        ['', 'getExpires'], ['', 'setExpires', $date(DateTimeImmutable::class, '2026-02-04 00:00:00 UTC')], ['', 'getExpires'],
        ['', 'getMaxAge'], ['', 'setExpires', null], ['', 'getExpires'], ['', 'setLastModified', $date(DateTime::class, '2020-01-01 00:00:00 UTC')],
        ['', 'getLastModified'], ['headers', 'get', 'last-modified'], ['', 'setLastModified', null], ['', 'getLastModified'],
        ['', 'setCache', ['last_modified' => $date(DateTime::class, '2021-01-01 00:00:00 UTC'), 'max_age' => 9, 'public' => true]],
        ['', 'getLastModified'], ['headers', 'get', 'cache-control'], ['headers', 'getDate', 'Date'],
    ]],
    'the_validators_of_a_response' => [Response::class, ['text', 200, DATE], [
        ['', 'setEtag', 'abc'], ['', 'getEtag'], ['', 'isNotModified', $request('/', ['If-None-Match' => '"other"'])], ['', 'getStatusCode'],
        ['', 'isNotModified', $request('/', ['If-None-Match' => '"abc"'])], ['', 'getStatusCode'], ['', 'getContent'],
        ['', 'setEtag', 'abc', true], ['', 'getEtag'], ['', 'setEtag', null], ['', 'getEtag'], ['', 'hasVary'], ['', 'setVary', ['Accept', 'Cookie']],
        ['', 'setVary', 'X-One, X-Two', false], ['', 'getVary'], ['', 'hasVary'], ['', 'setNotModified'], ['', 'getStatusCode'],
    ]],
    'wrong_options_of_the_cache' => [Response::class, ['', 200, DATE], [
        ['', 'setCache', ['none' => 1]], ['', 'setStatusCode', 99], ['', 'getStatusCode'],
    ]],
    'a_prepared_response' => [Response::class, ['text', 200, DATE], [
        ['', 'setContentSafe'], ['', 'prepare', $request('/a.html')], ['headers', 'get', 'content-type'], ['', 'getProtocolVersion'],
        ['headers', 'get', 'preference-applied'],
    ]],
    'a_status_that_does_not_exist' => [Response::class, ['', 1000], []],
    'the_headers_of_a_response' => [Response::class, ['', 200, DATE], [
        ['headers', 'set', 'X-One', 'a'], ['headers', 'set', 'X-One', 'b', false], ['headers', 'all', 'x-one'], ['headers', 'all'],
        ['headers', 'allPreserveCase'], ['headers', 'keys'], ['headers', 'count'], ['headers', 'has', 'X-ONE'],
        ['headers', 'contains', 'x-one', 'b'], ['headers', 'remove', 'x-one'], ['headers', 'get', 'x-one', 'none'],
        ['headers', 'add', ['X-Two' => '2', 'X-Three' => null]], ['headers', 'addCacheControlDirective', 'max-age', 60],
        ['headers', 'hasCacheControlDirective', 'max-age'], ['headers', 'getCacheControlDirective', 'max-age'],
        ['headers', 'removeCacheControlDirective', 'max-age'], ['headers', 'get', 'cache-control'], ['headers', '__toString'],
        ['headers', 'replace', DATE], ['headers', 'allPreserveCaseWithoutCookies'],
        ['headers', 'makeDisposition', 'attachment', 'größe.pdf', 'size.pdf'], ['headers', 'makeDisposition', 'none', 'a'],
    ]],
    'the_cookies_of_a_response' => [Response::class, ['', 200, DATE], [
        ['headers', 'setCookie', $cookie('a', '1', 0)], ['headers', 'setCookie', $cookie('b', null, 1, '/x', 'example.org', true, false, true, null, false)],
        ['headers', 'getCookies'], ['headers', 'getCookies', 'array'], ['headers', 'getCookies', 'other'], ['headers', 'count'],
        ['headers', 'all', 'set-cookie'], ['headers', 'removeCookie', 'a'], ['headers', 'getCookies'],
        ['headers', 'clearCookie', 'c'], ['headers', 'clearCookie', 'd', '/y', 'example.org', true, false, 'strict', true],
        ['headers', 'getCookies'], ['headers', 'allPreserveCaseWithoutCookies'],
    ]],
    'a_redirect' => [RedirectResponse::class, ['/cart?a=1&b=2', 302, DATE], [
        ['', 'getTargetUrl'], ['', 'isRedirect'], ['', 'isRedirect', '/cart?a=1&b=2'], ['', 'isRedirect', '/other'], ['headers', 'get', 'location'],
        ['', 'getContent'], ['', 'setTargetUrl', 'https://example.org/"x"'], ['', 'getTargetUrl'], ['headers', 'get', 'Location'], ['', 'getContent'],
        ['', 'setTargetUrl', ''], ['', 'getTargetUrl'], ['', 'getStatusCode'],
    ]],
    'a_permanent_redirect' => [RedirectResponse::class, ['/', 301, DATE], [['headers', 'has', 'cache-control'], ['', 'getStatusCode']]],
    'a_redirect_to_nothing' => [RedirectResponse::class, [''], []],
    'a_redirect_with_another_status' => [RedirectResponse::class, ['/', 200], []],
    'a_json_response' => [JsonResponse::class, [['a' => '<b>', 'c' => [1, 2]], 201, DATE], [
        ['', 'getContent'], ['', 'getStatusCode'], ['headers', 'get', 'content-type'], ['', 'getEncodingOptions'], ['', 'setEncodingOptions', 128],
        ['', 'getContent'], ['', 'setCallback', 'my.call'], ['', 'getContent'], ['headers', 'get', 'content-type'], ['', 'setCallback', 'not valid'],
        ['', 'setCallback', null], ['', 'setData', ['x' => null]], ['', 'getContent'], ['', 'setData'], ['', 'getContent'], ['', 'setJson', '{"y":1}'],
        ['', 'getContent'], ['', 'setContent', 'text'], ['', 'getContent'], ['', 'setStatusCode', 422], ['', 'getEncodingOptions'],
    ]],
    'an_empty_json_response' => [JsonResponse::class, [], [['', 'getContent'], ['headers', 'get', 'content-type']]],
    'a_json_response_of_json' => [JsonResponse::class, ['[1]', 200, [], true], [['', 'getContent']]],
    'a_json_response_of_no_json' => [JsonResponse::class, [[], 200, [], true], []],
    'a_response_of_a_callback' => [StreamedResponse::class, [$writes('one'), 201, DATE + ['X-One' => 'a']], [
        ['', 'getStatusCode'], ['headers', 'get', 'x-one'], ['', 'getContent'], ['', 'getCallback'], ['', 'setCallback', $writes('two')],
        ['', 'getCallback'], ['', 'setChunks', ['a', 2, true]], ['', 'getCallback'], ['', 'setCallback', $throws('stop')], ['', 'getCallback'],
        ['', 'setContent', 'text'], ['', 'isOk'],
    ]],
    'a_response_of_chunks' => [StreamedResponse::class, [['a', 'b', '']], [['', 'getCallback'], ['', 'getStatusCode']]],
    'a_response_of_no_chunks' => [StreamedResponse::class, [[]], [['', 'getCallback']]],
    'an_empty_streamed_response' => [StreamedResponse::class, [], [['', 'getCallback'], ['', 'getContent']]],
    'a_streamed_response_with_a_wrong_status' => [StreamedResponse::class, [null, 99], []],
    'a_response_of_a_file' => [BinaryFileResponse::class, [$file('größe 5%.txt'), 200, DATE], [
        ['', 'getFile'], ['', 'getLastModified'], ['', 'getEtag'], ['headers', 'get', 'cache-control'], ['headers', 'has', 'content-disposition'],
        ['', 'getContent'], ['', 'setContentDisposition', 'attachment'], ['headers', 'get', 'content-disposition'],
        ['', 'setContentDisposition', 'inline', 'name.txt'], ['headers', 'get', 'content-disposition'],
        ['', 'setContentDisposition', 'inline', 'ä.txt', 'a.txt'], ['headers', 'get', 'content-disposition'],
        ['', 'setContentDisposition', 'other'], ['', 'setAutoEtag'], ['', 'getEtag'], ['', 'setAutoLastModified'],
        ['', 'deleteFileAfterSend'], ['', 'deleteFileAfterSend', false], ['', 'setChunkSize', 10], ['', 'setChunkSize', 0], ['', 'setContent', 'text'],
        ['', 'setFile', $file('b.txt'), 'attachment', true, false], ['', 'getFile'], ['headers', 'get', 'content-disposition'],
        ['', 'setFile', 'FILES/none'], ['', 'prepare', $request('/')], ['headers', 'get', 'content-length'], ['headers', 'get', 'content-type'],
    ]],
    'a_response_of_a_file_object' => [BinaryFileResponse::class,
        [['@new', File::class, [$file('c.txt')]], 404, DATE, false, 'inline', true, false],
        [['', 'getFile'], ['', 'getStatusCode'], ['', 'getLastModified'], ['', 'getEtag'], ['headers', 'get', 'cache-control'],
            ['headers', 'get', 'content-disposition']],
    ],
    'a_response_of_no_file' => [BinaryFileResponse::class, ['FILES/none'], []],
    'a_cookie' => [Cookie::class, ['name', 'v w', 1900000000, '/p', 'example.org', true, true, false, 'Strict'], [
        ['', 'getName'], ['', 'getValue'], ['', 'getExpiresTime'], ['', 'getPath'], ['', 'getDomain'], ['', 'isSecure'], ['', 'isHttpOnly'],
        ['', 'isRaw'], ['', 'getSameSite'], ['', 'isPartitioned'], ['', 'isCleared'], ['', 'withValue', 'x'], ['', 'withValue', null],
        ['', 'withDomain', null], ['', 'withPath', ''], ['', 'withSecure', false], ['', 'withHttpOnly', false], ['', 'withRaw'],
        ['', 'withSameSite', null], ['', 'withPartitioned'], ['', 'withExpires', 0], ['', 'withExpires', $date(DateTime::class, '2035-01-01 00:00:00 UTC')],
        ['', 'withSameSite', 'other'], ['', 'getValue'],
    ]],
    'a_cookie_with_defaults' => [Cookie::class, ['name'], [
        ['', 'getValue'], ['', 'getPath'], ['', 'getDomain'], ['', 'getSameSite'], ['', 'isSecure'], ['', 'isHttpOnly'], ['', 'getMaxAge'],
    ]],
    'a_cookie_without_a_name' => [Cookie::class, [''], []],
];

/** An argument as PHP needs it. */
function made(mixed $argument): mixed
{
    if (!is_array($argument)) {
        return is_string($argument) ? str_replace('FILES', FILES, $argument) : $argument;
    }
    if ('@new' === ($argument[0] ?? null)) {
        return new $argument[1](...array_map(made(...), $argument[2]));
    }
    if ('@file' === ($argument[0] ?? null)) {
        @mkdir(FILES);
        file_put_contents($path = FILES.'/'.$argument[1], $argument[2]);
        touch($path, 1577836800);

        return $path;
    }
    if ('@closure' === ($argument[0] ?? null)) {
        return static function () use ($argument) {
            'writes' === $argument[1] ? print $argument[2] : throw new LogicException($argument[2]);
        };
    }
    if ('@request' === ($argument[0] ?? null)) {
        $request = Request::create($argument[1]);
        $request->headers->add($argument[2]);

        return $request;
    }

    return array_map(made(...), $argument);
}

/** What a call gave, as JSON. */
function shown(mixed $value, object $object): mixed
{
    return match (true) {
        $value === $object => '$this',
        $value instanceof File => 'file '.str_replace(FILES, 'FILES', $value),
        $value instanceof Closure => written($value),
        $value instanceof Cookie => shown('cookie '.$value, $object),
        // the time that is left, and the date of a deleted cookie, depend on the clock
        is_string($value) => preg_replace(['/Max-Age=[1-9]\d*/', '/(=deleted; expires=)[^;]+/'], ['Max-Age=N', '$1N'], $value),
        $value instanceof DateTimeInterface => $value::class.' '.$value->format('c'),
        is_array($value) => array_map(static fn ($item) => shown($item, $object), $value),
        default => $value,
    };
}

/** What a closure writes. */
function written(Closure $callback): string
{
    $written = '';
    ob_start(static function (string $text) use (&$written) {
        $written .= $text;

        return '';
    });
    try {
        $callback();
    } finally {
        ob_end_flush();
    }

    return 'writes '.$written;
}

function outcome(callable $call): array
{
    try {
        return ['gives' => $call()];
    } catch (Throwable $e) {
        return ['throws' => $e::class, 'message' => str_replace(FILES, 'FILES', $e->getMessage())];
    }
}

$recorded = [];
foreach ($cases as $name => [$class, $arguments, $calls]) {
    $object = null;
    $made = outcome(static function () use ($class, $arguments, &$object) {
        $object = new $class(...array_map(made(...), $arguments));

        return $object::class;
    });
    $results = [];
    foreach ($calls as $call) {
        [$property, $method] = $call;
        $target = '' === $property ? $object : $object->$property;
        $given = array_map(made(...), array_slice($call, 2));
        $results[] = ['on' => $property, 'method' => $method, 'arguments' => array_slice($call, 2)]
            + outcome(static fn () => shown($target->$method(...$given), $object));
    }
    $recorded[] = ['name' => $name, 'class' => $class, 'arguments' => $arguments, 'made' => $made, 'calls' => $results];
}
echo json_encode($recorded, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_THROW_ON_ERROR), "\n";
