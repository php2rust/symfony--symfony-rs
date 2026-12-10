<?php
// ImportMapVersionChecker::convertNpmConstraint() results
// (scripts/record.sh asset-mapper-npm-constraints), past the cases of
// ImportMapVersionCheckerTest: odd tilde, hyphen and whitespace forms.
// A PHP warning or error is recorded with the result.
//
//   php asset_mapper_npm_constraints.php

// The method uses no other class: the file is loaded without autoloading.
require '/work/upstream/symfony/asset-mapper/ImportMap/ImportMapVersionChecker.php';

use Symfony\Component\AssetMapper\ImportMap\ImportMapVersionChecker;

$constraints = [
    '', ' ', 'latest', 'Latest', 'next', 'git:x', 'http:x', 'https:x', 'file:x', 'a/b',
    '~1.2', '~1.23', '~9.9', '~10.2', '~1.2.3', '~1', "~1.2\n", '~v1.2',
    '1-2', '1-2-3', '-', ' - ', '1 -2', '1- 2', "1\t-\t2", "1\n-\n2", '1  -  2',
    '1.0  2.0', '1.2.3-rc.1', '1.2.3-RC.1', '1.2.3-rc.1-2', '1.2.3-beta.0 - 2',
    '1.2.3-alpha', '1.x - 2.x', 'v1.x', 'vv1', '^1.0', '>=1.0 <2.0 || 3.x',
];

$out = [];
foreach ($constraints as $constraint) {
    $warnings = [];
    set_error_handler(static function (int $level, string $message) use (&$warnings): bool {
        $warnings[] = $message;

        return true;
    });
    try {
        $row = ['constraint' => $constraint, 'result' => ImportMapVersionChecker::convertNpmConstraint($constraint)];
    } catch (\Throwable $e) {
        $row = ['constraint' => $constraint, 'error' => [get_class($e), $e->getMessage()]];
    } finally {
        restore_error_handler();
    }
    $row['warnings'] = $warnings;
    $out[] = $row;
}

echo json_encode($out, JSON_UNESCAPED_SLASHES | JSON_PRETTY_PRINT | JSON_THROW_ON_ERROR), "\n";
