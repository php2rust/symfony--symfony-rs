<?php

// The maps of symfony/emoji's Resources/data/*.php as PHP loads them, one
// TSV block per file (scripts/record.sh emoji splits them into
// crates/emoji/data/<id>.tsv). Each block starts with "== <id>"; each row
// is key TAB value, with backslash, tab, CR and LF escaped as \\ \t \r \n.
//
//   docker compose -f oracle/compose.yaml run --rm -T php oracle/recorders/emoji_data.php

$dir = '/work/upstream/symfony/emoji/Resources/data';
$files = glob($dir.'/*.php');
sort($files, SORT_STRING);
$escape = static fn (string $s): string => strtr($s, ['\\' => '\\\\', "\t" => '\t', "\r" => '\r', "\n" => '\n']);
foreach ($files as $file) {
    $id = basename($file, '.php');
    $map = require $file;
    echo "== $id\n";
    printf("# symfony/emoji v8.1.0 Resources/data/%s.php (%d entries, PHP %s): key\tvalue\n", $id, count($map), PHP_VERSION);
    foreach ($map as $key => $value) {
        echo $escape((string) $key), "\t", $escape($value), "\n";
    }
}
