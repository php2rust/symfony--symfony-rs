<?php
// VarExporter::export() of values with objects (stdClass, and a class with
// __serialize()/__unserialize()), as vectors for
// crates/var-exporter/tests/data/objects.json (scripts/record.sh
// var-exporter-objects): each case is its name and the code. The Rust test
// builds the same value by its name.

require __DIR__.'/lib/upstream_install.php';
upstream_install('symfony/var-exporter');

use Symfony\Component\VarExporter\VarExporter;

final class Pair
{
    public function __construct(
        private string $first,
        private array $second = [],
    ) {
    }

    public function __serialize(): array
    {
        return [$this->first, $this->second];
    }

    public function __unserialize(array $data): void
    {
        [$this->first, $this->second] = $data;
    }
}

$shared = (object) ['v' => 1];
$inner = new Pair('inner');
$cases = [
    'std' => (object) ['a' => 1, 'b' => 'x'],
    'std-empty' => new stdClass(),
    'std-nested' => (object) ['child' => (object) ['v' => 1], 'n' => null, 'list' => [1, [2]]],
    'shared' => [$shared, $shared, 'k' => [$shared]],
    'pair' => new Pair('<path d="M0 0"/>', ['viewBox' => '0 0 24 24']),
    'pair-with-objects' => new Pair('x', ['o' => (object) ['v' => 1], 'p' => $inner]),
    'pairs-in-std' => (object) ['p1' => new Pair('a'), 'p2' => new Pair('b'), 'list' => [new Pair('c'), $inner]],
    'mixed-list' => [1, 'a', new stdClass(), [2, (object) ['z' => [3]]], "multi\nline"],
    'std-int-names' => (object) ['0' => 'zero', 'x' => [true]],
    'pair-shared-std' => [new Pair('s', [$shared]), $shared],
];

$out = [];
foreach ($cases as $name => $value) {
    $code = VarExporter::export($value, $isStatic);
    $out[$name] = ['code' => $code, 'static' => $isStatic];
}
echo json_encode($out, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_THROW_ON_ERROR), "\n";
