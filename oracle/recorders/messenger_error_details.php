<?php
// What serialize() writes for messenger's ErrorDetailsStamp (and, under
// "validation", ValidationStamp with validator's GroupSequence), for
// crates/messenger/tests/data/error_details.json
// (scripts/record.sh messenger-error-details): the stamp of each case,
// its FlattenException (error-handler) included. Each exception gets a
// fixed file and line, so that nothing depends on this file.
//
// Serialized strings travel as base64 (they hold NUL bytes).
//
// Only the official php:8.4.27-cli-bookworm image is needed: the classes
// are loaded from upstream/symfony/{messenger,error-handler,http-foundation,validator}.

spl_autoload_register(static function (string $class): void {
    foreach ([
        'Symfony\\Component\\Messenger\\' => 'messenger',
        'Symfony\\Component\\ErrorHandler\\' => 'error-handler',
        'Symfony\\Component\\HttpFoundation\\' => 'http-foundation',
        'Symfony\\Component\\Validator\\' => 'validator',
    ] as $prefix => $dir) {
        if (str_starts_with($class, $prefix)) {
            $file = __DIR__.'/../../upstream/symfony/'.$dir.'/'.str_replace('\\', '/', substr($class, strlen($prefix))).'.php';
            if (is_file($file)) {
                require $file;
            }
        }
    }
});

use Symfony\Component\Messenger\Exception\RecoverableExceptionInterface;
use Symfony\Component\Messenger\Stamp\ValidationStamp;
use Symfony\Component\Validator\Constraints\GroupSequence;
use Symfony\Component\Messenger\Stamp\ErrorDetailsStamp;

final class RecoverableTestException extends \RuntimeException implements RecoverableExceptionInterface
{
    public function getRetryDelay(): ?int
    {
        return null;
    }
}

function located(\Throwable $e, string $file, int $line, int|string|null $code = null): \Throwable
{
    $class = new \ReflectionClass($e);
    while (!$class->hasProperty('file') || $class->getProperty('file')->getDeclaringClass()->getName() !== $class->getName()) {
        $class = $class->getParentClass();
    }
    $class->getProperty('file')->setValue($e, $file);
    $class->getProperty('line')->setValue($e, $line);
    if (null !== $code) {
        $class->getProperty('code')->setValue($e, $code);
    }

    return $e;
}

$cases = [
    'exception' => ErrorDetailsStamp::create(located(new \Exception('exception message'), '/app/a.php', 12)),
    'with previous exceptions' => ErrorDetailsStamp::create(located(new \LogicException("on top\0é", 3, located(new \Exception('below', 0, located(new \RuntimeException('deepest'), '/app/c.php', 1)), '/app/b.php', 9)), '/app/a.php', 10)),
    'string code' => ErrorDetailsStamp::create(located(new \RuntimeException('string code'), '/app/d.php', 4, '23000')),
    'recoverable' => ErrorDetailsStamp::create(new RecoverableTestException('recoverable', 123)),
    'constructed' => new ErrorDetailsStamp('StringCodeTestException', '23000', 'string code'),
];

$out = [];
foreach ($cases as $name => $stamp) {
    $out[] = ['name' => $name, 'serialized' => base64_encode(serialize($stamp))];
}

$validation = [];
foreach ([
    'group names' => new ValidationStamp(['Default', 'Extra']),
    'group sequence' => new ValidationStamp(new GroupSequence(['Default', ['A', 'B']])),
] as $name => $stamp) {
    $validation[] = ['name' => $name, 'serialized' => base64_encode(serialize($stamp))];
}

echo json_encode(['stamps' => $out, 'validation' => $validation], \JSON_PRETTY_PRINT | \JSON_UNESCAPED_SLASHES | \JSON_THROW_ON_ERROR), "\n";
