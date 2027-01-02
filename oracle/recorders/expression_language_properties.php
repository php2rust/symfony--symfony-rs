<?php

/*
 * What ExpressionLanguage reads from objects with `__get()`:
 * crates/expression-language/tests/data/properties.json.
 */

use Symfony\Component\ExpressionLanguage\ExpressionLanguage;

require '/demo/vendor/autoload.php';

class Bag
{
    public string $own = 'own';
    public ?string $empty = null;
    protected string $hidden = 'hidden';

    public function __get(string $name): mixed
    {
        if ('wrong' === $name) {
            throw new LogicException('No such entry.');
        }

        return ['answer' => 42, 'hidden' => 'by __get()'][$name] ?? null;
    }
}

$language = new ExpressionLanguage();
$recorded = [];
foreach (['own', 'empty', 'hidden', 'answer', 'none', 'wrong'] as $name) {
    try {
        $recorded[$name] = ['value' => $language->evaluate("bag.$name", ['bag' => new Bag()])];
    } catch (Throwable $e) {
        $recorded[$name] = ['error' => $e->getMessage()];
    }
}
echo json_encode($recorded, \JSON_PRETTY_PRINT | \JSON_THROW_ON_ERROR), "\n";
