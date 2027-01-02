<?php
// The methods of FormErrorIterator that code calls by name
// (crates/form/tests/data/error_iterator.json): each entry has the calls on
// a new iterator (an error, then the errors of the child form) and the result
// of the last call, or what it throws.
// Output: crates/form/tests/data/error_iterator.json
// (scripts/record.sh form-error-iterator).

require getenv('ORACLE_AUTOLOAD') ?: '/demo/vendor/autoload.php';

use Symfony\Component\Form\FormError;
use Symfony\Component\Form\FormErrorIterator;
use Symfony\Component\Form\FormInterface;
use Symfony\Component\Form\Forms;
use Symfony\Component\Validator\ConstraintViolation;

function iterator(): FormErrorIterator
{
    $violation = static fn (string $code) => new ConstraintViolation('m', null, [], null, '', null, null, $code);
    $form = Forms::createFormFactory()->createNamedBuilder('form')->add('child')->getForm();
    $form->addError(new FormError('One', null, [], null, $violation('code1')));
    $form->get('child')->addError(new FormError('Two', null, [], null, $violation('code2')));

    return $form->getErrors(true, false);
}

function shown(mixed $value): mixed
{
    return match (true) {
        $value instanceof FormError => ['error' => $value->getMessage()],
        $value instanceof FormErrorIterator => ['iterator' => (string) $value],
        $value instanceof FormInterface => ['form' => $value->getName()],
        default => $value,
    };
}

$next = ['next'];
$cases = [
    [['count']],
    [['getForm']],
    [['__toString']],
    [['current']],
    [['key']],
    [['valid']],
    [$next, ['current']],
    [$next, ['hasChildren']],
    [$next, ['getChildren']],
    [['hasChildren']],
    [['getChildren']],
    [$next, $next, ['valid']],
    [$next, $next, ['current']],
    [$next, $next, ['key']],
    [$next, $next, $next, ['rewind'], ['key']],
    [['seek', 1], ['key']],
    [['seek', 2]],
    [['offsetExists', 1]],
    [['offsetExists', 2]],
    [['offsetExists', 'x']],
    [['offsetGet', 0]],
    [['offsetGet', 5]],
    [['offsetGet', 'x']],
    [['offsetSet', 0, 1]],
    [['offsetUnset', 0]],
    [$next, ['getChildren'], ['findByCodes', 'code2']],
    [$next, ['getChildren'], ['findByCodes', ['code1', 'code2']]],
    [$next, ['getChildren'], ['findByCodes', ['code1']]],
];

$out = [];
foreach ($cases as $calls) {
    $iterator = iterator();
    $result = null;
    try {
        foreach ($calls as $call) {
            $target = $result instanceof FormErrorIterator ? $result : $iterator;
            $result = $target->{$call[0]}(...array_slice($call, 1));
        }
        $result = shown($result);
    } catch (Throwable $e) {
        $result = ['thrown' => $e::class, 'message' => $e->getMessage()];
    }
    $out[] = ['calls' => $calls, 'result' => $result];
}

echo json_encode($out, \JSON_PRETTY_PRINT | \JSON_UNESCAPED_SLASHES | \JSON_THROW_ON_ERROR), "\n";
