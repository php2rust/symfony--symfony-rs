<?php

/**
 * The trait whose code holds this method: a method imported from a trait
 * has the using class as its declaring class, so only the file and the
 * lines tell.
 */
function method_trait(ReflectionMethod $method, ReflectionClass $class): ?string
{
    foreach ($class->getTraits() as $trait) {
        if (null !== $inner = method_trait($method, $trait)) {
            return $inner;
        }
        if ($trait->getFileName() === $method->getFileName() && $trait->getStartLine() <= $method->getStartLine() && $method->getEndLine() <= $trait->getEndLine()) {
            return $trait->name;
        }
    }

    return null;
}

/** [method, trait] of each method of $class that a trait gives it. */
function method_traits(ReflectionClass $class): array
{
    $out = [];
    foreach ($class->getMethods() as $method) {
        if ($method->class === $class->name && null !== $trait = method_trait($method, $class)) {
            $out[] = [$method->name, $trait];
        }
    }

    return $out;
}
