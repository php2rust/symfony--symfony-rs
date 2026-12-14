<?php

// What symfony-console's pcntl emulation and SignalMap need from PHP's
// pcntl extension (scripts/record.sh console-pcntl, a plain PHP image
// with pcntl built in):
//
// - the SIG* constants as ReflectionExtension('pcntl') lists them;
// - SignalMap::getSignalName() for every signal number and a few
//   numbers that are not signals;
// - which signals pcntl_signal() accepts a handler for (or what it
//   throws), and what
//   pcntl_signal_get_handler() gives before any is set;
// - what pcntl_alarm() returns for a pending alarm.
//
//   php console_pcntl.php

require __DIR__.'/../../upstream/symfony/console/SignalRegistry/SignalMap.php';

use Symfony\Component\Console\SignalRegistry\SignalMap;

$out = ['constants' => [], 'names' => [], 'handlers' => [], 'alarm' => []];

foreach ((new \ReflectionExtension('pcntl'))->getConstants() as $name => $value) {
    if (str_starts_with($name, 'SIG')) {
        $out['constants'][] = [$name, $value];
    }
}

foreach (array_merge(range(-1, 70), [999999]) as $signal) {
    $out['names'][] = [$signal, SignalMap::getSignalName($signal)];
}

// pcntl_signal() ends PHP with a fatal error for a signal it cannot
// catch: each signal is tried in its own process.
foreach (array_merge([-1], range(0, 65)) as $signal) {
    $code = \sprintf('try { $d = pcntl_signal_get_handler(%d); } catch (\Throwable $e) { $d = [$e::class, $e->getMessage()]; } try { $s = pcntl_signal(%1$d, static function () {}); } catch (\Throwable $e) { $s = [$e::class, $e->getMessage()]; } echo json_encode([$d, $s]);', $signal);
    $answer = shell_exec(escapeshellarg(\PHP_BINARY).' -d display_errors=stderr -r '.escapeshellarg($code).' 2>&1');
    $out['handlers'][] = [$signal, json_decode($answer ?? '', true) ?? trim($answer ?? '')];
}

$out['alarm'][] = pcntl_alarm(5);
$out['alarm'][] = pcntl_alarm(3);
$out['alarm'][] = pcntl_alarm(0);
$out['alarm'][] = pcntl_alarm(0);

echo json_encode($out, \JSON_PRETTY_PRINT), "\n";
