<?php
// Records the PHP attributes of the classes in a file as data: for each
// attribute, its class and the arguments its constructor gets, with each
// `new X(...)` inside the arguments kept as ['new', X, arguments] (not as
// the object), so that a port can build the same objects.
//
// PHP's reflection gives the objects only, so the file's tokens are read:
// each attribute `Name(args)` is evaluated as `\__rec(Name::class)(args)`
// and each `new X(args)` in it as `\__rec(X::class)(args)`, in the file's
// namespace with its `use` imports. attribute_check() compares the result
// with ReflectionAttribute.

require_once __DIR__.'/typed.php';

/** The class and the arguments of an attribute or a `new` expression. */
final class AttributeCall
{
    public array $arguments = [];

    public function __construct(public string $class)
    {
    }

    public function __invoke(mixed ...$arguments): self
    {
        $this->arguments = $arguments;

        return $this;
    }
}

function __rec(string $class): AttributeCall
{
    return new AttributeCall($class);
}

/** The typed JSON form of an argument value. */
function attribute_value(mixed $v): array
{
    if ($v instanceof AttributeCall) {
        return ['new', $v->class, attribute_arguments($v->arguments)];
    }
    if (\is_array($v)) {
        return ['array', attribute_arguments($v)];
    }

    return typed_value($v);
}

/** Pairs of [typed key, typed value]: an int key is a positional argument. */
function attribute_arguments(array $arguments): array
{
    $pairs = [];
    foreach ($arguments as $k => $v) {
        $pairs[] = [typed_value($k), attribute_value($v)];
    }

    return $pairs;
}

function attribute_text(array|string $token): string
{
    return \is_array($token) ? $token[1] : $token;
}

/** The index of the next token that is not whitespace or a comment. */
function attribute_skip(array $tokens, int $i): int
{
    while ($i < \count($tokens) && \is_array($tokens[$i]) && \in_array($tokens[$i][0], [T_WHITESPACE, T_COMMENT, T_DOC_COMMENT], true)) {
        ++$i;
    }

    return $i;
}

/** The index of the token after the `]` that closes the group at $i. */
function attribute_group_end(array $tokens, int $i): int
{
    $depth = 0;
    for (; $i < \count($tokens); ++$i) {
        $t = attribute_text($tokens[$i]);
        if ('#[' === $t || '[' === $t || '(' === $t) {
            ++$depth;
        } elseif (']' === $t || ')' === $t) {
            --$depth;
            if (0 === $depth) {
                return $i + 1;
            }
        }
    }
    throw new RuntimeException('Unterminated attribute group.');
}

/**
 * The PHP code of one attribute's arguments, with `new X(` as
 * `\__rec(X::class)(`.
 */
function attribute_code(array $tokens): string
{
    $code = '';
    $n = \count($tokens);
    for ($i = 0; $i < $n; ++$i) {
        if (\is_array($tokens[$i]) && T_NEW === $tokens[$i][0]) {
            $j = attribute_skip($tokens, $i + 1);
            $name = attribute_text($tokens[$j]);
            $k = attribute_skip($tokens, $j + 1);
            if ($k < $n && '(' === attribute_text($tokens[$k])) {
                $code .= '\__rec('.$name.'::class)';
                $i = $k - 1;
            } else {
                $code .= '\__rec('.$name.'::class)()';
                $i = $j;
            }
            continue;
        }
        $code .= attribute_text($tokens[$i]);
    }

    return $code;
}

/**
 * The attributes of the group whose tokens (without `#[` and `]`) are
 * given, each as ['code' => evaluable PHP].
 */
function attribute_group(array $tokens): array
{
    // split at the top-level commas
    $parts = [[]];
    $depth = 0;
    foreach ($tokens as $token) {
        $t = attribute_text($token);
        if ('(' === $t || '[' === $t) {
            ++$depth;
        } elseif (')' === $t || ']' === $t) {
            --$depth;
        } elseif (',' === $t && 0 === $depth) {
            $parts[] = [];
            continue;
        }
        $parts[\count($parts) - 1][] = $token;
    }
    $out = [];
    foreach ($parts as $part) {
        $i = attribute_skip($part, 0);
        if ($i >= \count($part)) {
            continue; // trailing comma
        }
        $name = attribute_text($part[$i]);
        $j = attribute_skip($part, $i + 1);
        $arguments = $j < \count($part) ? attribute_code(\array_slice($part, $j)) : '()';
        $out[] = '\__rec('.$name.'::class)'.$arguments;
    }

    return $out;
}

/**
 * The attributes in $code: [class => ['class' => [...], 'properties' =>
 * [name => [...]], 'methods' => [name => [...]]]], each attribute as
 * ['name' => class, 'arguments' => pairs].
 */
function record_file_attributes(string $code): array
{
    $tokens = token_get_all($code);
    $n = \count($tokens);
    $namespace = '';
    $uses = '';
    $depth = 0;
    $classes = []; // [name, body depth]
    $parens = 0;
    $out = [];
    for ($i = 0; $i < $n; ++$i) {
        $token = $tokens[$i];
        $t = attribute_text($token);
        if (\is_array($token) && T_NAMESPACE === $token[0] && 0 === $depth) {
            $namespace = '';
            for ($j = $i + 1; ';' !== $tokens[$j]; ++$j) {
                $namespace .= trim(attribute_text($tokens[$j]));
            }
            $i = $j;
            continue;
        }
        if (\is_array($token) && T_USE === $token[0] && 0 === $depth) {
            for ($j = $i; ';' !== $tokens[$j]; ++$j) {
                $uses .= attribute_text($tokens[$j]);
            }
            $uses .= ";\n";
            $i = $j;
            continue;
        }
        if ('{' === $t || (\is_array($token) && \in_array($token[0], [T_CURLY_OPEN, T_DOLLAR_OPEN_CURLY_BRACES], true))) {
            ++$depth;
            continue;
        }
        if ('}' === $t) {
            --$depth;
            if ($classes && $classes[\count($classes) - 1][1] === $depth + 1) {
                array_pop($classes);
            }
            continue;
        }
        if ('(' === $t) {
            ++$parens;
            continue;
        }
        if (')' === $t) {
            --$parens;
            continue;
        }
        if (\is_array($token) && \in_array($token[0], [T_CLASS, T_INTERFACE, T_TRAIT, T_ENUM], true)) {
            $p = $i - 1;
            while ($p >= 0 && \is_array($tokens[$p]) && \in_array($tokens[$p][0], [T_WHITESPACE, T_COMMENT, T_DOC_COMMENT], true)) {
                --$p;
            }
            if ($p >= 0 && \is_array($tokens[$p]) && \in_array($tokens[$p][0], [T_DOUBLE_COLON, T_NEW], true)) {
                continue; // X::class, new class
            }
            $j = attribute_skip($tokens, $i + 1);
            $classes[] = [('' === $namespace ? '' : $namespace.'\\').attribute_text($tokens[$j]), $depth + 1];
            continue;
        }
        if (!\is_array($token) || T_ATTRIBUTE !== $token[0]) {
            continue;
        }

        $end = attribute_group_end($tokens, $i);
        $attributes = attribute_group(\array_slice($tokens, $i + 1, $end - $i - 2));

        // the target: the declaration after the attribute groups
        $j = attribute_skip($tokens, $end);
        while (\is_array($tokens[$j]) && T_ATTRIBUTE === $tokens[$j][0]) {
            $j = attribute_skip($tokens, attribute_group_end($tokens, $j));
        }
        $target = null;
        $promoted = false;
        for (; $j < $n; ++$j) {
            $tj = $tokens[$j];
            if (!\is_array($tj)) {
                if (';' === $tj || '{' === $tj || '=' === $tj || ',' === $tj || ')' === $tj) {
                    break;
                }
                continue;
            }
            if (\in_array($tj[0], [T_CLASS, T_INTERFACE, T_TRAIT, T_ENUM], true)) {
                $k = attribute_skip($tokens, $j + 1);
                $target = ['class', ('' === $namespace ? '' : $namespace.'\\').attribute_text($tokens[$k])];
                break;
            }
            if (T_FUNCTION === $tj[0]) {
                $k = attribute_skip($tokens, $j + 1);
                if ('&' === attribute_text($tokens[$k])) {
                    $k = attribute_skip($tokens, $k + 1);
                }
                $target = ['methods', attribute_text($tokens[$k])];
                break;
            }
            if (\in_array($tj[0], [T_PUBLIC, T_PROTECTED, T_PRIVATE, T_VAR], true) || (\defined('T_PUBLIC_SET') && \in_array($tj[0], [T_PUBLIC_SET, T_PROTECTED_SET, T_PRIVATE_SET], true))) {
                $promoted = true;
            }
            if (T_VARIABLE === $tj[0]) {
                // a property, or a parameter (a promoted one is also a property)
                if (0 === $parens || $promoted) {
                    $target = ['properties', substr($tj[1], 1)];
                }
                break;
            }
            if (\in_array($tj[0], [T_CONST, T_CASE, T_FN], true)) {
                break;
            }
        }

        if (null !== $target) {
            $class = 'class' === $target[0] ? $target[1] : ($classes ? $classes[\count($classes) - 1][0] : null);
            if (null === $class) {
                throw new RuntimeException('An attribute outside a class.');
            }
            foreach ($attributes as $attribute) {
                $call = eval(('' === $namespace ? '' : 'namespace '.$namespace.";\n").$uses.'return '.$attribute.';');
                $record = ['name' => $call->class, 'arguments' => attribute_arguments($call->arguments)];
                if ('class' === $target[0]) {
                    $out[$class]['class'][] = $record;
                } else {
                    $out[$class][$target[0]][$target[1]][] = $record;
                }
            }
        }
        $i = $end - 1;
    }

    return $out;
}

/**
 * The attributes of class $c in reflection order (its own properties and
 * methods only), checked against ReflectionAttribute: the same classes in
 * the same order.
 */
function class_attributes(ReflectionClass $c, array $recorded): array
{
    $check = static function (string $where, array $reflected, array $records): void {
        $names = array_map(static fn (ReflectionAttribute $a) => $a->getName(), $reflected);
        $got = array_map(static fn (array $r) => $r['name'], $records);
        if (array_map('strtolower', $names) !== array_map('strtolower', $got)) {
            throw new RuntimeException(sprintf('%s: reflection has [%s], the tokens give [%s].', $where, implode(', ', $names), implode(', ', $got)));
        }
    };
    $mine = $recorded[$c->name] ?? [];
    // a trait's members carry their attributes into the class
    foreach ($c->getTraitNames() as $trait) {
        foreach (['properties', 'methods'] as $kind) {
            $mine[$kind] = ($mine[$kind] ?? []) + ($recorded[$trait][$kind] ?? []);
        }
    }
    $check($c->name, $c->getAttributes(), $mine['class'] ?? []);
    $out = ['class' => $mine['class'] ?? [], 'properties' => [], 'methods' => []];
    foreach ($c->getProperties() as $p) {
        if ($p->class !== $c->name) {
            continue;
        }
        $records = $mine['properties'][$p->name] ?? [];
        $check($c->name.'::$'.$p->name, $p->getAttributes(), $records);
        if ($records) {
            $out['properties'][] = [$p->name, $records];
        }
    }
    foreach ($c->getMethods() as $m) {
        if ($m->class !== $c->name) {
            continue;
        }
        $records = $mine['methods'][$m->name] ?? [];
        $check($c->name.'::'.$m->name.'()', $m->getAttributes(), $records);
        if ($records) {
            $out['methods'][] = [$m->name, $records];
        }
    }

    return $out;
}
