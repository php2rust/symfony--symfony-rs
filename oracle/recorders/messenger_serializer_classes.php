<?php
// The declarations that symfony/serializer reflects on for messenger's
// sendable stamps and GroupSequence, for
// crates/messenger/tests/data/serializer_classes.json
// (scripts/record.sh messenger-serializer-classes): each class's
// properties (in reflection order), constructor parameters, and the
// public instance methods without required parameters (the getters the
// ObjectNormalizer reads, in declaration order).
//
// Only the official php:8.4.27-cli-bookworm image is needed: the classes
// are loaded from upstream/symfony/{messenger,validator,lock}.

spl_autoload_register(static function (string $class): void {
    foreach (['Symfony\\Component\\Messenger\\' => 'messenger', 'Symfony\\Component\\Validator\\' => 'validator', 'Symfony\\Component\\Lock\\' => 'lock'] as $prefix => $package) {
        if (str_starts_with($class, $prefix)) {
            $file = __DIR__.'/../../upstream/symfony/'.$package.'/'.str_replace('\\', '/', substr($class, strlen($prefix))).'.php';
            if (is_file($file)) {
                require $file;
            }
        }
    }
});

$classes = [
    'Symfony\\Component\\Messenger\\Stamp\\BusNameStamp',
    'Symfony\\Component\\Messenger\\Stamp\\CausationStamp',
    'Symfony\\Component\\Messenger\\Stamp\\CorrelationStamp',
    'Symfony\\Component\\Messenger\\Stamp\\DelayStamp',
    'Symfony\\Component\\Messenger\\Stamp\\ErrorDetailsStamp',
    'Symfony\\Component\\Messenger\\Stamp\\HandledStamp',
    'Symfony\\Component\\Messenger\\Stamp\\MessageDecodingFailedStamp',
    'Symfony\\Component\\Messenger\\Stamp\\MessageIdStamp',
    'Symfony\\Component\\Messenger\\Stamp\\OutboxStamp',
    'Symfony\\Component\\Messenger\\Stamp\\RedeliveryStamp',
    'Symfony\\Component\\Messenger\\Stamp\\RouterContextStamp',
    'Symfony\\Component\\Messenger\\Stamp\\SentToFailureTransportStamp',
    'Symfony\\Component\\Messenger\\Stamp\\SerializerStamp',
    'Symfony\\Component\\Messenger\\Stamp\\TransportMessageIdStamp',
    'Symfony\\Component\\Messenger\\Stamp\\TransportNamesStamp',
    'Symfony\\Component\\Messenger\\Stamp\\ValidationStamp',
    'Symfony\\Component\\Messenger\\Stamp\\DeduplicateStamp',
    'Symfony\\Component\\Validator\\Constraints\\GroupSequence',
];

$out = [];
foreach ($classes as $class) {
    $r = new ReflectionClass($class);
    $properties = [];
    foreach ($r->getProperties() as $p) {
        $properties[] = [
            'name' => $p->getName(),
            'visibility' => $p->isPrivate() ? 'private' : ($p->isProtected() ? 'protected' : 'public'),
            'type' => (string) $p->getType(),
            'promoted' => $p->isPromoted(),
        ];
    }
    $constructor = [];
    foreach ($r->getConstructor()?->getParameters() ?? [] as $p) {
        $constructor[] = [
            'name' => $p->getName(),
            'type' => (string) $p->getType(),
            'optional' => $p->isOptional(),
        ];
    }
    $getters = [];
    foreach ($r->getMethods(ReflectionMethod::IS_PUBLIC) as $m) {
        if (!$m->isStatic() && !$m->isConstructor() && 0 === $m->getNumberOfRequiredParameters()) {
            $getters[] = ['name' => $m->getName(), 'returns' => (string) $m->getReturnType()];
        }
    }
    $out[] = ['class' => $class, 'interfaces' => $r->getInterfaceNames(), 'properties' => $properties, 'constructor' => $constructor, 'getters' => $getters];
}

echo json_encode($out, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES), "\n";
