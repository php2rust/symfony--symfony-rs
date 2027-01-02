<?php
// FlattenException as code of an application makes and changes it
// (scripts/record.sh http-kernel-flatten-exception). Each case makes one
// with createFromThrowable() and calls its methods; the record has the calls
// and what each of them gives, so
// crates/http-kernel/tests/flatten_exception_recorded.rs makes the same calls
// by name. The text, the file, the line and the trace of PHP are not recorded.
//
//   php http_kernel_flatten_exception.php

require '/demo/vendor/autoload.php';

use Symfony\Component\ErrorHandler\Exception\FlattenException;
use Symfony\Component\HttpKernel\Exception\NotFoundHttpException;

$read = [['getStatusCode'], ['getStatusText'], ['getHeaders'], ['getClass'], ['getMessage'], ['getCode'], ['getPrevious']];
$cases = [
    'an_exception' => [[new LogicException('first', 3)], $read],
    'an_http_exception' => [[new NotFoundHttpException('gone', null, 4, ['X-Name' => 'value'])], $read],
    'a_status_and_headers' => [[new LogicException('first'), 418, ['X-Name' => 'value']], $read],
    'a_previous_exception' => [[new LogicException('first', 0, new RuntimeException('second'))], $read],
    'changes' => [[new LogicException('first')], [
        ['setStatusCode', 503], ['setStatusText', 'Busy'], ['setHeaders', ['Retry-After' => 5]], ['setClass', 'App\Error'],
        ['setMessage', 'changed'], ['setCode', 'text'], ['setAsString', '<html>'], ...$read, ['getAsString'], ['setAsString', null], ['getAsString'],
        ['setFile', '/app/file.php'], ['getFile'], ['setLine', 12], ['getLine'],
    ]],
    'not_an_exception' => [['text'], []],
];

function shown(mixed $value): mixed
{
    if (is_string($value)) {
        return preg_replace('~'.preg_quote(__FILE__, '~').':\d+~', ':0', $value);
    }

    return $value instanceof FlattenException ? $value::class.' '.$value->getClass().' '.$value->getMessage() : $value;
}

$recorded = [];
foreach ($cases as $name => [$arguments, $calls]) {
    $results = [];
    try {
        $exception = FlattenException::createFromThrowable(...$arguments);
    } catch (TypeError $e) {
        $recorded[] = ['name' => $name, 'throws' => preg_replace('/, called in .*/', '', $e->getMessage()), 'calls' => []];
        continue;
    }
    foreach ($calls as $call) {
        $given = array_slice($call, 1);
        $results[] = ['method' => $call[0], 'arguments' => $given, 'gives' => shown($exception->{$call[0]}(...$given))];
    }
    $recorded[] = ['name' => $name, 'throws' => null, 'calls' => $results];
}
echo json_encode($recorded, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_THROW_ON_ERROR), "\n";
