<?php

// Records how PHP's stream layer reads a user stream wrapper, as it reads
// StreamWrapper::createResource() and toStream() streams: for each case a
// scripted wrapper serves `data` (each stream_read() call gives at most
// the next entry of `reads` bytes; 0 gives '' and -1 gives false; once the
// list is used up, all it is asked for). The case runs a list of stream
// functions on it. For each step this keeps the function's result and
// the wrapper methods PHP called, with their arguments and answers.
//
// Run by `scripts/record.sh http-client-user-stream`.

final class Scripted
{
    public static array $log = [];
    public $context;
    private string $data;
    private array $reads;
    private int $pos = 0;
    private bool $seekable;

    public function stream_open(string $path, string $mode, int $options): bool
    {
        $o = stream_context_get_options($this->context)['scripted'];
        $this->data = $o['data'];
        $this->reads = $o['reads'];
        $this->seekable = $o['seekable'];
        self::$log[] = ['stream_open', $mode];

        return true;
    }

    public function stream_read(int $count): string|false
    {
        $n = $this->reads ? array_shift($this->reads) : $count;
        if (-1 === $n) {
            self::$log[] = ['stream_read', $count, false];

            return false;
        }
        $data = substr($this->data, $this->pos, min($n, $count));
        $this->pos += strlen($data);
        self::$log[] = ['stream_read', $count, $data];

        return $data;
    }

    public function stream_eof(): bool
    {
        $eof = $this->pos >= strlen($this->data) && !$this->reads;
        self::$log[] = ['stream_eof', $eof];

        return $eof;
    }

    public function stream_tell(): int
    {
        self::$log[] = ['stream_tell', $this->pos];

        return $this->pos;
    }

    public function stream_seek(int $offset, int $whence): bool
    {
        $target = match ($whence) {
            \SEEK_SET => $offset,
            \SEEK_CUR => $this->pos + $offset,
            \SEEK_END => strlen($this->data) + $offset,
        };
        $ok = $this->seekable && 0 <= $target && $target <= strlen($this->data);
        if ($ok) {
            $this->pos = $target;
        }
        self::$log[] = ['stream_seek', $offset, $whence, $ok];

        return $ok;
    }

    public function stream_set_option(int $option, int $arg1, ?int $arg2): bool
    {
        $ok = \STREAM_OPTION_BLOCKING === $option || \STREAM_OPTION_READ_TIMEOUT === $option;
        self::$log[] = ['stream_set_option', $option, $arg1, $arg2, $ok];

        return $ok;
    }

    public function stream_stat(): array
    {
        self::$log[] = ['stream_stat'];

        return ['size' => strlen($this->data)];
    }
}

stream_wrapper_register('scripted', Scripted::class);

$body = str_repeat('0123456789', 1000); // 10000 bytes: more than one 8192 chunk

$cases = [
    'read small then rest' => ['abcdefghijklmnopqrstuvwxyz', [], true, [
        ['fread', 10], ['fread', 12], ['feof'], ['rewind'], ['fread', 1024], ['fread', 1], ['feof'],
    ]],
    'read in pieces' => ['abcdefghij', [3, 0, 3, 4], false, [
        ['fread', 8192], ['feof'], ['fread', 8192], ['fread', 8192], ['fread', 8192], ['fread', 8192], ['feof'],
    ]],
    'read past chunk' => [$body, [], true, [
        ['fread', 10], ['ftell'], ['fread', 9000], ['ftell'], ['feof'], ['stream_get_contents'], ['feof'],
    ]],
    'get contents twice with rewind' => ['Here the body', [], true, [
        ['stream_get_contents'], ['rewind'], ['stream_get_contents'],
    ]],
    'get contents twice with rewind, unseekable' => ['Here the body', [], false, [
        ['stream_get_contents'], ['rewind'], ['stream_get_contents'],
    ]],
    'get contents in pieces' => ['<1><2>', [3, 3], false, [
        ['stream_get_contents'], ['feof'],
    ]],
    'seek cur 0 first' => ['<1><2>', [3, 3], true, [
        ['fseek', 0, \SEEK_CUR], ['fread', 8192], ['feof'], ['stream_get_contents'],
    ]],
    'seek set within buffer' => ['abcdefghij', [], true, [
        ['fread', 2], ['fseek', 5, \SEEK_SET], ['fread', 2], ['ftell'], ['fseek', 1, \SEEK_CUR], ['fread', 2],
    ]],
    'seek end' => ['abcdefghij', [], true, [
        ['fseek', -3, \SEEK_END], ['fread', 10], ['fseek', 0, \SEEK_END], ['ftell'], ['feof'],
    ]],
    'seek fails' => ['abcdefghij', [], false, [
        ['fread', 2], ['fseek', 50, \SEEK_SET], ['ftell'], ['fread', 2],
    ]],
    'blocking toggles' => ['<1><2>', [3, 0, 3], false, [
        ['stream_set_blocking', false], ['fread', 8192], ['fread', 8192], ['feof'],
        ['stream_set_blocking', true], ['fread', 8192], ['fread', 8192], ['feof'],
    ]],
    'read error' => ['abc', [-1, 3], false, [
        ['fread', 8192], ['feof'], ['fread', 8192], ['fread', 8192], ['feof'],
    ]],
    'copy to stream' => ['{"a": 1, "b": "some text"}', [5], true, [
        ['copy'], ['feof'],
    ]],
    'copy large to stream' => [$body, [], true, [
        ['copy'], ['feof'],
    ]],
    'fgets lines' => ["one\ntwo\nthree", [5], false, [
        ['fgets'], ['fgets'], ['fgets'], ['fgets'], ['feof'],
    ]],
];

$out = [];
foreach ($cases as $name => [$data, $reads, $seekable, $steps]) {
    Scripted::$log = [];
    $context = stream_context_create(['scripted' => ['data' => $data, 'reads' => $reads, 'seekable' => $seekable]]);
    $h = fopen('scripted://x', 'r', false, $context);
    $results = [['open', Scripted::$log]];
    foreach ($steps as $step) {
        Scripted::$log = [];
        $error = null;
        set_error_handler(function ($type, $message) use (&$error) {
            $error = [$type, $message];

            return true;
        });
        $result = match ($step[0]) {
            'fread' => fread($h, $step[1]),
            'fgets' => fgets($h),
            'feof' => feof($h),
            'ftell' => ftell($h),
            'rewind' => rewind($h),
            'fseek' => fseek($h, $step[1], $step[2]),
            'stream_get_contents' => stream_get_contents($h),
            'stream_set_blocking' => stream_set_blocking($h, $step[1]),
            'copy' => (function () use ($h) {
                $t = fopen('php://temp', 'w+');
                $n = stream_copy_to_stream($h, $t);
                rewind($t);

                return [$n, stream_get_contents($t)];
            })(),
        };
        restore_error_handler();
        $results[] = ['step' => $step, 'result' => $result, 'calls' => Scripted::$log, 'error' => $error];
    }
    $out[] = ['name' => $name, 'data' => $data, 'reads' => $reads, 'seekable' => $seekable, 'steps' => $results];
}

echo json_encode(['php' => \PHP_VERSION, 'cases' => $out], \JSON_PRETTY_PRINT | \JSON_UNESCAPED_SLASHES | \JSON_INVALID_UTF8_SUBSTITUTE), "\n";
