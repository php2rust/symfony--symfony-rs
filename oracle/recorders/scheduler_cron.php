<?php
// Records the next run dates dragonmantank/cron-expression gives, as
// symfony/scheduler's CronExpressionTrigger asks for them
// (`getNextRunDate($run, timeZone: $timezone)`), for
// crates/scheduler/tests/trigger/cron_expression_test.rs: the croner
// crate must give the same dates.
//
// Each case is [expression, run, zone or null, answer] with the run as
// [its 'U.u' timestamp, its zone name] (a wall-clock text would lose
// which of two equal local times it is when clocks go back); the answer
// is the next run as 'Y-m-d H:i:s.u P e', or ['error', class, message].
//
//   scripts/record.sh scheduler-cron

spl_autoload_register(static function (string $class): void {
    if (str_starts_with($class, 'Cron\\')) {
        require dirname(__DIR__, 2).'/upstream/dragonmantank/cron-expression/src/'.str_replace('\\', '/', $class).'.php';
    }
});

$expressions = [
    '* * * * *', '0 * * * *', '30 2 * * *', '0 3 * * *', '30 3 * * *',
    '*/5 * * * *', '*/7 * * * *', '5-10 * * * *', '0,15,30,45 * * * *',
    '0 9-17 * * 1-5', '0 0 1 * *', '0 0 31 * *', '0 0 29 2 *', '0 0 L * *',
    '0 0 15W * *', '0 0 LW * *', '0 9 * * 1#2', '0 9 * * 5L', '0 9 * * 0',
    '0 9 * * 7', '0 9 * JAN,JUL MON', '0 0 1 */3 *', '0 12 1-7 * 1',
    '0 12 13 * 5', '59 23 * * *', '0 0 * * *', '@hourly', '@daily',
    '@midnight', '@weekly', '@monthly', '@yearly', '@annually',
    '10-50/20 * * * *', '0 0 ? * MON-FRI',
];
$runs = [
    ['2024-01-01 10:00:00', 'UTC'],
    ['2024-02-28 23:59:30.5', 'UTC'],
    ['2024-12-31 23:59:00', 'UTC'],
    ['2026-03-29 01:50:00', 'Europe/Paris'],
    ['2026-10-25 02:20:00', 'Europe/Paris'],
    ['2026-11-01 01:10:00', 'America/New_York'],
    ['2026-03-08 01:59:59', 'America/New_York'],
    ['2026-07-15 12:34:56.789', 'Asia/Tokyo'],
];
$zones = [null, 'UTC', 'America/New_York'];

$cases = [];
foreach ($expressions as $expression) {
    foreach ($runs as [$time, $zoneName]) {
        foreach ($zones as $zone) {
            $run = new \DateTimeImmutable($time, new \DateTimeZone($zoneName));
            try {
                $next = (new Cron\CronExpression($expression))->getNextRunDate($run, timeZone: $zone);
                $answer = \DateTimeImmutable::createFromInterface($next)->format('Y-m-d H:i:s.u P e');
            } catch (\Throwable $e) {
                $answer = ['error', $e::class, $e->getMessage()];
            }
            $cases[] = [$expression, [$run->format('U.u'), $zoneName], $zone, $answer];
        }
    }
}

foreach (['* * *', '61 * * * *', '* * * * * *', 'foo'] as $invalid) {
    try {
        new Cron\CronExpression($invalid);
        $answer = 'valid';
    } catch (\Throwable $e) {
        $answer = ['error', $e::class, $e->getMessage()];
    }
    $cases[] = [$invalid, null, null, $answer];
}

echo json_encode($cases, \JSON_PRETTY_PRINT | \JSON_UNESCAPED_SLASHES), "\n";
