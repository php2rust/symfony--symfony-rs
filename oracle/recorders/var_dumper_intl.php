<?php
// CliDumper dumps of intl objects (IntlCaster), for
// crates/var-dumper/tests/data/intl_dumps.json
// (scripts/record.sh var-dumper-intl), on the php-icu78 service (ICU
// 78.3). The objects are those of IntlCasterTest. The default time zone
// is UTC. The calendars' `time:` (the time they were made) is written as
// TIME, and whether that time is in daylight saving time as DST: the test
// compares the rest.

spl_autoload_register(static function (string $class): void {
    $prefix = 'Symfony\\Component\\VarDumper\\';
    if (str_starts_with($class, $prefix)) {
        $file = __DIR__.'/../../upstream/symfony/var-dumper/'.str_replace('\\', '/', substr($class, strlen($prefix))).'.php';
        if (is_file($file)) {
            require $file;
        }
    }
});

use Symfony\Component\VarDumper\Cloner\VarCloner;
use Symfony\Component\VarDumper\Dumper\CliDumper;

date_default_timezone_set('UTC');

function dump_of($value): string
{
    $dumper = new CliDumper();
    $dumper->setColors(false);
    $dump = $dumper->dump((new VarCloner())->cloneVar($value)->withRefHandles(false), true);

    return preg_replace(['/time: \d+\.0$/m', '/in_daylight_time: (true|false)$/m'], ['time: TIME', 'in_daylight_time: DST'], $dump);
}

$cases = [
    'message_formatter' => new MessageFormatter('en', 'Hello {name}'),
    'number_formatter' => new NumberFormatter('en', NumberFormatter::DECIMAL),
    'time_zone_dst' => IntlTimeZone::createTimeZone('America/Los_Angeles'),
    'time_zone' => IntlTimeZone::createTimeZone('Asia/Bangkok'),
    'calendar' => IntlCalendar::createInstance('America/Los_Angeles', 'en'),
    'date_formatter' => new IntlDateFormatter('en', IntlDateFormatter::TRADITIONAL, IntlDateFormatter::TRADITIONAL),
];
$out = [];
foreach ($cases as $name => $value) {
    $out[$name] = dump_of($value);
}
echo json_encode($out, JSON_PRETTY_PRINT | JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES), "\n";
