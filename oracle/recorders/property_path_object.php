<?php
// The methods of PropertyPath that PHP code calls by name, as typed JSON
// (scripts/record.sh property-path-object).
// crates/property-access/tests/property_path_object.rs makes the same calls.

require '/demo/vendor/autoload.php';
require __DIR__ . '/lib/typed.php';

use Symfony\Component\PropertyAccess\PropertyPath;

$recorded = [];
foreach (['page', 'filter[page]', 'a?.b[c?]'] as $path) {
    $calls = [['__toString', []], ['getLength', []], ['getParent', []], ['getElements', []]];
    foreach (['getElement', 'isProperty', 'isIndex', 'isNullSafe'] as $method) {
        foreach ([0, 1, 7] as $index) {
            $calls[] = [$method, [$index]];
        }
    }
    foreach ($calls as [$method, $arguments]) {
        $recorded[] = [
            'path' => $path,
            'method' => $method,
            'arguments' => $arguments,
            'outcome' => typed_call(static function () use ($path, $method, $arguments) {
                $gives = (new PropertyPath($path))->$method(...$arguments);

                return $gives instanceof PropertyPath ? 'path '.$gives : $gives;
            }),
        ];
    }
    $recorded[] = [
        'path' => $path,
        'method' => 'foreach',
        'arguments' => [],
        'outcome' => typed_call(static fn () => iterator_to_array(new PropertyPath($path))),
    ];
}

echo json_encode($recorded, \JSON_PRETTY_PRINT | \JSON_UNESCAPED_SLASHES | \JSON_THROW_ON_ERROR), "\n";
