<?php
// How var-dumper dumps backtraces (TraceStub, FrameStub, ArgsStub through
// ExceptionCaster), for crates/var-dumper/tests/data/traces.json
// (scripts/record.sh var-dumper-traces).
//
// The frames point at upstream/symfony/var-dumper/Tests/Fixtures/GeneratorDemo.php,
// whose class and function are loaded (so their signatures are reflected).
// Each case is the dump VarDumperTestTrait::getDump() gives, with the
// repository root written as {ROOT}. $_SERVER['PWD'] is removed, so
// CliDumper does not shorten the paths under the working directory to
// "./". The cases run in this order in one process: the frames' source
// excerpts are cached, and a trace that keeps arguments adds them to a
// cached excerpt, which later cases show.
//
// Only the official php:8.4.27-cli-bookworm image is needed: the classes
// are loaded from upstream/symfony/var-dumper.

spl_autoload_register(static function (string $class): void {
    $prefix = 'Symfony\\Component\\VarDumper\\';
    if (str_starts_with($class, $prefix)) {
        $file = __DIR__.'/../../upstream/symfony/var-dumper/'.str_replace('\\', '/', substr($class, strlen($prefix))).'.php';
        if (is_file($file)) {
            require $file;
        }
    }
});

use Symfony\Component\VarDumper\Caster\ArgsStub;
use Symfony\Component\VarDumper\Caster\ExceptionCaster;
use Symfony\Component\VarDumper\Caster\FrameStub;
use Symfony\Component\VarDumper\Caster\TraceStub;
use Symfony\Component\VarDumper\Cloner\VarCloner;
use Symfony\Component\VarDumper\Dumper\CliDumper;

unset($_SERVER['PWD']);

$root = realpath(__DIR__.'/../..');
$file = $root.'/upstream/symfony/var-dumper/Tests/Fixtures/GeneratorDemo.php';
require_once $file;

function dump_of(mixed $data): string
{
    $cloner = new VarCloner();
    $cloner->setMaxItems(-1);
    $dumper = new CliDumper(null, null, 0);
    $dumper->setColors(false);
    $data = $cloner->cloneVar($data)->withRefHandles(false);

    return rtrim($dumper->dump($data, true));
}

$demo = 'Symfony\Component\VarDumper\Tests\Fixtures\GeneratorDemo';
$trace = [
    ['class' => '', 'type' => '', 'function' => '', 'file' => $file, 'line' => 9, 'args' => []],
    ['class' => $demo, 'type' => '::', 'function' => 'foo', 'file' => $file, 'line' => 20, 'args' => [1, 'a', [1, 2]]],
    ['function' => 'Symfony\Component\VarDumper\Tests\Fixtures\bar', 'file' => $file, 'line' => 14, 'args' => []],
    ['class' => 'App\Unknown', 'type' => '->', 'function' => 'run', 'file' => $file, 'line' => 13, 'args' => [true, null, new \stdClass()]],
    ['class' => 'App\Unknown', 'type' => '->', 'function' => 'noFile', 'args' => []],
    ['function' => 'main', 'file' => $root.'/no/such/file.php', 'line' => 3],
];

$cases = [];
$cases['trace'] = dump_of([new TraceStub($trace)]);
$cases['trace_without_args_sliced'] = dump_of([new TraceStub($trace, false, 1, 2, 3)]);
$cases['trace_negative_slice'] = dump_of([new TraceStub($trace, true, -3, -1)]);
$cases['trace_offset_out_of_range'] = dump_of([new TraceStub($trace, true, 10)]);
$cases['trace_not_nested'] = dump_of(new TraceStub($trace));
$cases['frame'] = dump_of([new FrameStub(['class' => 'App\Unknown', 'type' => '::', 'function' => 'go', 'file' => $file, 'line' => 7, 'args' => [true, null]])]);
$cases['frame_in_trace'] = dump_of([new FrameStub(['class' => $demo, 'type' => '->', 'function' => 'baz', 'file' => $file, 'line' => 1, 'args' => [1]], false, true)]);
$cases['args_unknown_function'] = dump_of([new ArgsStub([1, [2], 'x'], 'nope', null)]);
$cases['args_function'] = dump_of([new ArgsStub([1, 2], 'Symfony\Component\VarDumper\Tests\Fixtures\bar', null)]);
ExceptionCaster::$srcContext = 0;
$cases['trace_src_context_0'] = dump_of([new TraceStub(array_slice($trace, 0, 3))]);
ExceptionCaster::$srcContext = 3;
$cases['trace_src_context_3'] = dump_of([new TraceStub(array_slice($trace, 0, 3))]);
ExceptionCaster::$srcContext = -1;
$cases['trace_src_context_minus_1'] = dump_of([new TraceStub(array_slice($trace, 0, 3))]);

echo json_encode(array_map(static fn ($d) => str_replace($root, '{ROOT}', $d), $cases), \JSON_PRETTY_PRINT | \JSON_UNESCAPED_SLASHES | \JSON_UNESCAPED_UNICODE), "\n";
