<?php
// Records how PHP reflects the classes symfony/object-mapper's tests
// declare (Tests/Fixtures), for crates/object-mapper/tests/declared.rs:
// kind, parent, interfaces, attributes, methods with their parameters,
// properties with types and defaults (lib/typed.php's format), and plain
// method bodies, in the format of serializer_fixtures.php.
//
// The arguments of an attribute are recorded as values; an object among
// them (`new TargetClass(B::class)`, `new MapCollection()`) is recorded as
// ['object', class, pairs] with every property it holds, private ones
// included, so the tests can build the same condition or transform.
//
// A method body that is one of a few plain statement forms is recorded as
// statements, so the tests can run it without a hand-written body:
//
//   ["return", null|expr]        return; / return <expr>;
//   ["assign", name, expr]       $this->name = <expr>;
//   ["push", name, expr]         $this->name[] = <expr>;
//   ["parent", method, [expr]]   parent::method(<expr>, ...);
//
// with expr one of ["this", name] ($this->name), ["var", name] ($name),
// ["value", typed] (a constant expression, evaluated in the class scope).
// Any other body is recorded as null: the tests give the method a Rust
// body. The statements are read with PHP's own tokenizer.
//
//   scripts/record.sh object-mapper-fixtures

require __DIR__.'/lib/typed.php';
require __DIR__.'/lib/upstream_install.php';

// The test files declare TestCase subclasses next to their fixtures; the
// recorder needs only the fixtures, so PHPUnit is a stand-in that declares
// any class, interface or trait it is asked for.
spl_autoload_register(static function (string $class): void {
    foreach (['PHPUnit\\', 'Symfony\\Bridge\\PhpUnit\\'] as $prefix) {
        if (str_starts_with($class, $prefix)) {
            $pos = strrpos($class, '\\');
            $ns = substr($class, 0, $pos);
            $short = substr($class, $pos + 1);
            $kind = str_ends_with($short, 'Trait') ? 'trait' : (str_ends_with($short, 'Interface') ? 'interface' : 'abstract class');
            eval("namespace $ns; $kind $short {}");

            return;
        }
    }
});

// doctrine/persistence is not in the package's require-dev, but two tests
// need its Proxy interface and are skipped without it.
upstream_install('symfony/object-mapper', ['symfony/property-access', 'symfony/var-exporter', 'doctrine/persistence']);

$base = '/work/upstream/symfony/object-mapper/Tests';
$files = new RecursiveIteratorIterator(new RecursiveDirectoryIterator($base, FilesystemIterator::SKIP_DOTS));
$paths = [];
foreach ($files as $file) {
    // Closures in attributes need PHP 8.5; the tests declare these classes
    // themselves.
    if (PHP_VERSION_ID < 80500 && str_contains($file->getPathname(), '/ClosureCallable/')) {
        continue;
    }
    // The bundle's test declares a kernel of the DependencyInjection
    // component, not a fixture of the mapper.
    if ('ObjectMapperBundleTest.php' === $file->getFilename()) {
        continue;
    }
    if ('php' === $file->getExtension()) {
        $paths[] = $file->getPathname();
    }
}
sort($paths);
$before = array_merge(get_declared_classes(), get_declared_interfaces(), get_declared_traits());
foreach ($paths as $path) {
    require_once $path;
}

$names = [];
foreach (array_merge(get_declared_classes(), get_declared_interfaces(), get_declared_traits()) as $name) {
    $r = new ReflectionClass($name);
    $file = (string) $r->getFileName();
    if (!str_starts_with($file, $base.'/') || $r->isAnonymous()) {
        continue;
    }
    // The test classes and traits themselves.
    if ($r->isSubclassOf('PHPUnit\\Framework\\TestCase') || preg_match('/(Test|TestTrait|TestCase)$/', $r->getShortName())) {
        continue;
    }
    $names[] = $r->name;
}
sort($names);

function visibility(ReflectionMethod|ReflectionProperty|ReflectionClassConstant $r): string
{
    return $r->isPrivate() ? 'private' : ($r->isProtected() ? 'protected' : 'public');
}

function type_name(?ReflectionType $t): ?string
{
    return null === $t ? null : (string) $t;
}

/** typed_value(), with every property of an object, private ones included. */
function attribute_value(mixed $v): array
{
    if (is_array($v)) {
        $pairs = [];
        foreach ($v as $k => $item) {
            $pairs[] = [typed_value($k), attribute_value($item)];
        }

        return ['array', $pairs];
    }
    if (is_object($v) && !$v instanceof UnitEnum && !$v instanceof Closure) {
        $pairs = [];
        $r = new ReflectionObject($v);
        do {
            foreach ($r->getProperties() as $p) {
                if ($p->isStatic() || $p->class !== $r->name || !$p->isInitialized($v)) {
                    continue;
                }
                $pairs[] = [typed_value($p->name), attribute_value($p->getValue($v))];
            }
        } while ($r = $r->getParentClass());

        return ['object', $v::class, $pairs];
    }

    return typed_value($v);
}

function attributes(array $attributes): array
{
    $list = [];
    foreach ($attributes as $attribute) {
        try {
            $arguments = attribute_value($attribute->getArguments());
        } catch (Throwable $e) {
            $arguments = ['unsupported', $e->getMessage()];
        }
        $list[] = [$attribute->getName(), $arguments];
    }

    return $list;
}

function parameter(ReflectionParameter $p): array
{
    $out = [
        'name' => $p->name,
        'type' => type_name($p->getType()),
        'optional' => $p->isOptional(),
        'variadic' => $p->isVariadic(),
        'reference' => $p->isPassedByReference(),
        'promoted' => $p->isPromoted(),
        'attributes' => attributes($p->getAttributes()),
    ];
    if ($p->isDefaultValueAvailable()) {
        try {
            $out['default'] = typed_value($p->getDefaultValue());
        } catch (Throwable) {
        }
    }

    return $out;
}

/** The tokens of a method body, without whitespace and comments. */
function body_tokens(ReflectionMethod $m): ?array
{
    $source = file($m->getFileName());
    $text = implode('', array_slice($source, $m->getStartLine() - 1, $m->getEndLine() - $m->getStartLine() + 1));
    $tokens = PhpToken::tokenize('<?php '.$text);
    $i = 0;
    $n = count($tokens);
    // Find `function name`, then the body's opening brace.
    for (; $i < $n; ++$i) {
        if ($tokens[$i]->is(T_FUNCTION)) {
            $j = $i + 1;
            while ($j < $n && $tokens[$j]->isIgnorable()) {
                ++$j;
            }
            if ($j < $n && 0 === strcasecmp($tokens[$j]->text, $m->name)) {
                break;
            }
        }
    }
    if ($i >= $n) {
        return null;
    }
    $depth = 0;
    for (; $i < $n; ++$i) {
        if ('(' === $tokens[$i]->text) {
            ++$depth;
        } elseif (')' === $tokens[$i]->text) {
            --$depth;
        } elseif (0 === $depth && ('{' === $tokens[$i]->text || ';' === $tokens[$i]->text)) {
            break;
        }
    }
    if ($i >= $n || ';' === $tokens[$i]->text) {
        return null;
    }
    $body = [];
    $depth = 1;
    for (++$i; $i < $n; ++$i) {
        $t = $tokens[$i];
        if ('{' === $t->text || $t->is([T_CURLY_OPEN, T_DOLLAR_OPEN_CURLY_BRACES])) {
            ++$depth;
        } elseif ('}' === $t->text) {
            if (0 === --$depth) {
                return $body;
            }
        }
        if (!$t->isIgnorable()) {
            $body[] = $t;
        }
    }

    return null;
}

/** Splits tokens into statements at top-level `;`. */
function statements(array $tokens): ?array
{
    $list = [];
    $current = [];
    $depth = 0;
    foreach ($tokens as $t) {
        if (in_array($t->text, ['(', '[', '{'], true)) {
            ++$depth;
        } elseif (in_array($t->text, [')', ']', '}'], true)) {
            --$depth;
        }
        if (0 === $depth && ';' === $t->text) {
            $list[] = $current;
            $current = [];
            continue;
        }
        if (0 === $depth && '}' === $t->text) {
            return null;
        }
        $current[] = $t;
    }

    return [] === $current ? $list : null;
}

/** A constant expression: no variables, calls, `new` or closures. */
function constant_expression(array $tokens): bool
{
    if ([] === $tokens) {
        return false;
    }
    foreach ($tokens as $k => $t) {
        if ($t->is([T_VARIABLE, T_NEW, T_FUNCTION, T_FN, T_STATIC, T_OBJECT_OPERATOR, T_NULLSAFE_OBJECT_OPERATOR, T_INCLUDE, T_REQUIRE, T_EVAL, T_PRINT, T_ECHO, T_THROW, T_MATCH, T_ISSET, T_EMPTY, T_LIST])) {
            return false;
        }
        // A name followed by `(` is a call (`array(` aside).
        if ($t->is([T_STRING, T_NAME_QUALIFIED, T_NAME_FULLY_QUALIFIED, T_NAME_RELATIVE]) && isset($tokens[$k + 1]) && '(' === $tokens[$k + 1]->text) {
            return false;
        }
        if ($t->is(T_DOUBLE_COLON) && isset($tokens[$k + 2]) && '(' === $tokens[$k + 2]->text) {
            return false;
        }
        if ('`' === $t->text || '$' === $t->text) {
            return false;
        }
    }

    return true;
}

function expression(array $tokens, string $class, string $file): ?array
{
    if (1 === count($tokens) && $tokens[0]->is(T_VARIABLE)) {
        return ['var', substr($tokens[0]->text, 1)];
    }
    if (3 === count($tokens) && '$this' === $tokens[0]->text && $tokens[1]->is(T_OBJECT_OPERATOR) && $tokens[2]->is(T_STRING)) {
        return ['this', $tokens[2]->text];
    }
    if (!constant_expression($tokens)) {
        return null;
    }
    // Evaluated in the class's scope and namespace, with the file's `use`
    // imports.
    $code = implode(' ', array_map(static fn ($t) => $t->text, $tokens));
    $namespace = substr($class, 0, (int) strrpos($class, '\\'));
    preg_match_all('/^use\s+[^;(]+;/m', file_get_contents($file), $m);
    $uses = implode("\n", $m[0]);
    try {
        $value = eval("namespace $namespace;\n$uses\nreturn (static fn () => $code)->bindTo(null, \\$class::class)();");
    } catch (Throwable) {
        return null;
    }
    if (is_object($value) && !$value instanceof UnitEnum) {
        return null;
    }

    return ['value', typed_value($value)];
}

/** The statements of a plain method body, or null. */
function plain_body(ReflectionMethod $m, string $class): ?array
{
    $tokens = body_tokens($m);
    if (null === $tokens) {
        return null;
    }
    $statements = statements($tokens);
    if (null === $statements) {
        return null;
    }
    $file = $m->getFileName();
    $out = [];
    foreach ($statements as $s) {
        $count = count($s);
        if ($count >= 1 && $s[0]->is(T_RETURN)) {
            if (1 === $count) {
                $out[] = ['return', null];
                continue;
            }
            $e = expression(array_slice($s, 1), $class, $file);
            if (null === $e) {
                return null;
            }
            $out[] = ['return', $e];
            continue;
        }
        if ($count >= 5 && '$this' === $s[0]->text && $s[1]->is(T_OBJECT_OPERATOR) && $s[2]->is(T_STRING)) {
            if ('=' === $s[3]->text) {
                $e = expression(array_slice($s, 4), $class, $file);
                if (null === $e) {
                    return null;
                }
                $out[] = ['assign', $s[2]->text, $e];
                continue;
            }
            if ($count >= 7 && '[' === $s[3]->text && ']' === $s[4]->text && '=' === $s[5]->text) {
                $e = expression(array_slice($s, 6), $class, $file);
                if (null === $e) {
                    return null;
                }
                $out[] = ['push', $s[2]->text, $e];
                continue;
            }

            return null;
        }
        if ($count >= 5 && $s[0]->is(T_STRING) && 'parent' === strtolower($s[0]->text) && $s[1]->is(T_DOUBLE_COLON) && $s[2]->is(T_STRING) && '(' === $s[3]->text && ')' === $s[$count - 1]->text) {
            $arguments = [];
            $current = [];
            $depth = 0;
            foreach (array_slice($s, 4, $count - 5) as $t) {
                if (in_array($t->text, ['(', '[', '{'], true)) {
                    ++$depth;
                } elseif (in_array($t->text, [')', ']', '}'], true)) {
                    --$depth;
                }
                if (0 === $depth && ',' === $t->text) {
                    $arguments[] = $current;
                    $current = [];
                    continue;
                }
                $current[] = $t;
            }
            if ([] !== $current) {
                $arguments[] = $current;
            }
            $list = [];
            foreach ($arguments as $a) {
                $e = expression($a, $class, $file);
                if (null === $e) {
                    return null;
                }
                $list[] = $e;
            }
            $out[] = ['parent', $s[2]->text, $list];
            continue;
        }

        return null;
    }

    return $out;
}

$out = [];
foreach ($names as $name) {
    $c = new ReflectionClass($name);
    $class = [
        'name' => $c->name,
        'kind' => $c->isEnum() ? 'enum' : ($c->isInterface() ? 'interface' : ($c->isTrait() ? 'trait' : 'class')),
        'abstract' => $c->isAbstract() && !$c->isInterface() && !$c->isTrait(),
        'final' => $c->isFinal(),
        'readonly' => $c->isReadOnly(),
        'file' => substr($c->getFileName(), strlen($base) + 1),
        'parent' => $c->getParentClass() ? $c->getParentClass()->name : null,
        'interfaces' => $c->getInterfaceNames(),
        'traits' => $c->getTraitNames(),
        'doc' => $c->getDocComment() ?: null,
        'attributes' => attributes($c->getAttributes()),
        'backing' => $c->isEnum() ? type_name((new ReflectionEnum($name))->getBackingType()) : null,
        'cases' => [],
        'methods' => [],
        'properties' => [],
        'constants' => [],
    ];
    if ($c->isEnum()) {
        foreach ((new ReflectionEnum($name))->getCases() as $case) {
            $class['cases'][] = [$case->name, $case instanceof ReflectionEnumBackedCase ? typed_value($case->getBackingValue()) : null];
        }
    }
    foreach ($c->getMethods() as $m) {
        $record = [
            'name' => $m->name,
            'class' => $m->class,
            'visibility' => visibility($m),
            'static' => $m->isStatic(),
            'abstract' => $m->isAbstract(),
            'by_ref' => $m->returnsReference(),
            'return' => type_name($m->getReturnType()),
            'doc' => $m->getDocComment() ?: null,
            'attributes' => attributes($m->getAttributes()),
            'parameters' => array_map('parameter', $m->getParameters()),
        ];
        if ($m->class === $c->name && !$m->isAbstract() && $m->getFileName()) {
            $record['body'] = plain_body($m, $c->name);
        }
        $class['methods'][] = $record;
    }
    $defaults = $c->getDefaultProperties();
    foreach ($c->getProperties() as $p) {
        $setHook = $p->getHook(PropertyHookType::Set);
        $class['properties'][] = [
            'name' => $p->name,
            'class' => $p->class,
            'visibility' => visibility($p),
            'set_visibility' => $p->isPrivateSet() ? 'private' : ($p->isProtectedSet() ? 'protected' : ($p->isReadOnly() && $p->isPublic() ? 'public' : null)),
            'static' => $p->isStatic(),
            'readonly' => $p->isReadOnly(),
            'virtual' => $p->isVirtual(),
            'get_hook' => $p->hasHook(PropertyHookType::Get),
            'set_hook' => null === $setHook ? null : array_map('parameter', $setHook->getParameters()),
            'promoted' => $p->isPromoted(),
            'type' => type_name($p->getType()),
            'default' => $p->hasDefaultValue() || array_key_exists($p->name, $defaults) && $p->isStatic() ? typed_value($p->isStatic() ? $defaults[$p->name] : $p->getDefaultValue()) : null,
            'doc' => $p->getDocComment() ?: null,
            'attributes' => attributes($p->getAttributes()),
        ];
    }
    if (!$c->isEnum()) {
        foreach ($c->getReflectionConstants() as $const) {
            try {
                $class['constants'][] = [$const->getName(), typed_value($const->getValue())];
            } catch (Throwable $e) {
                $class['constants'][] = [$const->getName(), ['unsupported', $e->getMessage()]];
            }
        }
    }
    $out[] = $class;
}

echo json_encode($out, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_PRESERVE_ZERO_FRACTION | JSON_THROW_ON_ERROR), "\n";
