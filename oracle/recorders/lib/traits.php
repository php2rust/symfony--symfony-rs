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

/** The doc comments in front of the "use" statements for traits of a class. */
function trait_use_docs(ReflectionClass $class): array
{
    if (!$class->getTraitNames()) {
        return [];
    }
    $docs = [];
    $doc = null;
    $depth = 0;
    foreach (PhpToken::tokenize(file_get_contents($class->getFileName())) as $token) {
        if ($token->line < $class->getStartLine() || $token->line > $class->getEndLine() || $token->is([T_WHITESPACE, T_COMMENT])) {
            continue;
        }
        if (1 === $depth && null !== $doc && $token->is(T_USE)) {
            $docs[] = $doc;
        }
        $doc = 1 === $depth && $token->is(T_DOC_COMMENT) ? $token->text : null;
        $depth += match (true) {
            $token->is(['{', T_CURLY_OPEN, T_DOLLAR_OPEN_CURLY_BRACES]) => 1,
            $token->is('}') => -1,
            default => 0,
        };
    }

    return $docs;
}
