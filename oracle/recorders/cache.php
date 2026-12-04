<?php
// What symfony/cache's CacheItem::expiresAfter() adds for a DateInterval,
// for crates/cache/tests/data/php.json (scripts/record.sh cache):
// DateTimeImmutable::createFromFormat('U', 0)->add($interval)->format('U.u')
// for intervals of every field, inverted ones, and ones that cross month
// and year ends and leap days.

ini_set('display_errors', 'stderr');

$specs = ['PT10S', 'PT1M', 'PT1H', 'P1D', 'P1W', 'P1M', 'P2M', 'P11M', 'P12M', 'P13M', 'P1Y', 'P4Y', 'P30Y',
    'P1Y2M3DT4H5M6S', 'P31D', 'P59D', 'P60D', 'P365D', 'P400Y', 'PT0S', 'PT86400S', 'P2Y14M40DT30H70M90S'];
$out = [];
foreach ($specs as $spec) {
    foreach ([0, 1] as $invert) {
        foreach ([0, 250000] as $f) {
            $i = new DateInterval($spec);
            $i->invert = $invert;
            $i->f = $f / 1e6;
            $out[] = [
                'spec' => $spec,
                'invert' => $invert,
                'microseconds' => $f,
                'seconds' => DateTimeImmutable::createFromFormat('U', 0)->add($i)->format('U.u'),
            ];
        }
    }
}

echo json_encode(['php' => PHP_VERSION, 'intervals' => $out], JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES), "\n";
