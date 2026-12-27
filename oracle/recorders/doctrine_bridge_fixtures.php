<?php
// Describes the doctrine-bridge test fixtures (Tests/Fixtures) for
// crates/doctrine-bridge/tests/data/fixtures.json: each class's kind,
// flags, parent and interfaces, its declared properties (type, default,
// visibility) and methods, an enum's cases, and the mapping attributes of
// the class, its properties and its methods (newInstance()'s public
// properties; the other attributes, such as validator constraints, under
// "validator_attributes" in the format of lib/attributes.php), in the format of php2rust-doctrine-orm's model recorder
// (oracle/recorders/orm_models.php there). symfony_doctrine_bridge's
// test::recorded_classes declares them in persistence's class registry and
// the ORM's attribute registry, as a derive macro would.
//
// A fixture is described when its parent, if any, is a fixture too or
// the ORM's EntityRepository (which php2rust-doctrine-orm declares); other
// Doctrine classes some fixtures extend are not declared on the Rust side. Arguments name the fixture files
// (without .php) to describe instead of all of them.
//
// Run with scripts/record.sh doctrine-bridge-fixtures (Tests/Fixtures) or
// doctrine-bridge-property-info-fixtures (Tests/PropertyInfo/Fixtures),
// or doctrine-orm-key-management-fixtures (that package's Tests/Fixtures)
// or key-management-fixtures (that package's Tests/Fixtures/Entity).

namespace {
    ini_set('display_errors', 'stderr');
    error_reporting(E_ALL);
    require __DIR__.'/lib/upstream_install.php';
    require __DIR__.'/lib/typed.php';
    require __DIR__.'/lib/attributes.php';

    $package = getenv('FIXTURES_PACKAGE') ?: 'symfony/doctrine-bridge';
    // the entities of key-management have attributes of its ORM bridge
    upstream_install($package, 'symfony/key-management' === $package ? ['doctrine/orm', 'symfony/doctrine-orm-key-management'] : null);
}

namespace {
    use Doctrine\ORM\Mapping\MappingAttribute;

    /** Mapping attributes as [class, typed public properties]. */
    function attributes(array $reflectionAttributes): array
    {
        $out = [];
        foreach ($reflectionAttributes as $attribute) {
            $name = $attribute->getName();
            if (! is_subclass_of($name, MappingAttribute::class) && ! str_starts_with($name, 'Symfony\\Component\\KeyManagement\\Bridge\\DoctrineOrm\\')) {
                continue;
            }

            $instance = $attribute->newInstance();
            if (str_starts_with($name, 'Doctrine\\ORM\\Mapping\\')) {
                $out[] = typed_value($instance);
                continue;
            }

            // A mapping attribute the application declares, or one of
            // doctrine-orm-key-management's.
            $flags = (new ReflectionClass($name))->getAttributes(Attribute::class)[0]->newInstance()->flags;
            $out[] = ['custom', $name, ($flags & Attribute::IS_REPEATABLE) > 0, typed_value($instance)];
        }

        return $out;
    }

    function type_of(?ReflectionType $type): ?array
    {
        if ($type === null) {
            return null;
        }

        $name = $type instanceof ReflectionNamedType ? $type->getName() : (string) $type;

        return [$name, $type->allowsNull()];
    }

    function describe(ReflectionClass $class): array
    {
        $kind = match (true) {
            $class->isEnum() => 'enum',
            $class->isInterface() => 'interface',
            $class->isTrait() => 'trait',
            default => 'class',
        };

        $properties = [];
        $defaults   = $class->getDefaultProperties();
        foreach ($class->getProperties() as $property) {
            if ($property->class !== $class->name || $kind === 'enum') {
                continue;
            }

            $properties[] = [
                'name' => $property->name,
                'visibility' => $property->isPrivate() ? 'private' : ($property->isProtected() ? 'protected' : 'public'),
                'static' => $property->isStatic(),
                'readonly' => $property->isReadOnly(),
                'type' => type_of($property->getType()),
                'default' => $property->hasDefaultValue()
                    ? typed_value($property->isStatic() ? $property->getValue() : $defaults[$property->name] ?? null)
                    : null,
                'attributes' => attributes($property->getAttributes()),
            ];
        }

        $methods = [];
        foreach ($class->getMethods() as $method) {
            if ($method->class !== $class->name) {
                continue;
            }

            $methods[] = [
                'name' => $method->name,
                'visibility' => $method->isPrivate() ? 'private' : ($method->isProtected() ? 'protected' : 'public'),
                'static' => $method->isStatic(),
                'required' => $method->getNumberOfRequiredParameters(),
                'attributes' => attributes($method->getAttributes()),
            ];
        }

        $parent = $class->getParentClass();
        $own    = $class->getInterfaceNames();
        if ($parent !== false) {
            $own = array_values(array_diff($own, $parent->getInterfaceNames()));
        }

        return [
            'name' => $class->name,
            'kind' => $kind,
            'abstract' => $kind === 'class' && $class->isAbstract(),
            'final' => $class->isFinal(),
            'parent' => $parent === false ? null : $parent->name,
            'interfaces' => $own,
            'properties' => $properties,
            'methods' => $methods,
            'cases' => $kind === 'enum' ? array_map(typed_value(...), $class->name::cases()) : [],
            'attributes' => attributes($class->getAttributes()),
        ];
    }

    /** The class names among the strings of a typed value. */
    function class_strings(mixed $typed, array &$out): void
    {
        if (! is_array($typed)) {
            return;
        }

        if (($typed[0] ?? null) === 'string' && count($typed) === 2 && is_string($typed[1])) {
            $string = base64_decode($typed[1]);
            if (preg_match('/^\\\\?[A-Za-z_][A-Za-z0-9_\\\\]*$/', $string) === 1) {
                $out[] = ltrim($string, '\\');
            }

            return;
        }

        foreach ($typed as $item) {
            class_strings($item, $out);
        }
    }

    function load(string $name): bool
    {
        return class_exists($name) || interface_exists($name) || enum_exists($name) || trait_exists($name);
    }

    // FIXTURES_DIR: the fixture directory under Tests/ (Fixtures, or
    // PropertyInfo/Fixtures for DoctrineExtractorTest).
    $sub = getenv('FIXTURES_DIR') ?: 'Fixtures';
    // FIXTURES_PACKAGE and FIXTURES_NAMESPACE: another package that has
    // entity fixtures, and the namespace of its tests.
    $namespace = getenv('FIXTURES_NAMESPACE') ?: 'Symfony\\Bridge\\Doctrine\\Tests';
    $prefix = $namespace.'\\'.str_replace('/', '\\', $sub).'\\';
    $dir = '/work/upstream/'.(getenv('FIXTURES_PACKAGE') ?: 'symfony/doctrine-bridge').'/Tests/'.$sub;
    $names = array_slice($argv, 1);
    if (!$names) {
        $iterator = new RecursiveIteratorIterator(new RecursiveDirectoryIterator($dir, FilesystemIterator::SKIP_DOTS));
        foreach ($iterator as $file) {
            if ('php' === $file->getExtension()) {
                $names[] = str_replace('/', '\\', substr($file->getPathname(), strlen($dir) + 1, -4));
            }
        }
    }
    sort($names);

    $described = [];
    foreach ($names as $name) {
        $class = $prefix.$name;
        try {
            if (!load($class)) {
                continue;
            }
        } catch (Throwable $e) {
            fwrite(STDERR, "skipped $class: {$e->getMessage()}\n");
            continue;
        }
        $reflection = new ReflectionClass($class);
        $parent = $reflection->getParentClass();
        if (false !== $parent && !str_starts_with($parent->name, $prefix) && Doctrine\ORM\EntityRepository::class !== $parent->name) {
            fwrite(STDERR, "skipped $class: extends {$parent->name}\n");
            continue;
        }
        $described[$class] = describe($reflection);
    }

    // The other classes a fixture file declares (StringCastableObjectIdentity
    // in SingleStringCastableIdEntity.php).
    foreach (get_declared_classes() as $class) {
        if (isset($described[$class]) || !str_starts_with($class, $prefix)) {
            continue;
        }
        $reflection = new ReflectionClass($class);
        if (!str_starts_with((string) $reflection->getFileName(), $dir.'/')) {
            continue;
        }
        $parent = $reflection->getParentClass();
        if (false !== $parent && !str_starts_with($parent->name, $prefix)) {
            continue;
        }
        $described[$class] = describe($reflection);
    }

    // The other attributes (validator constraints, auto-mapping), in the
    // format of lib/attributes.php: "validator_attributes" (the fixtures
    // of another package have none).
    foreach (getenv('FIXTURES_PACKAGE') === 'symfony/doctrine-bridge' ? array_keys($described) : [] as $class) {
        $reflection = new ReflectionClass($class);
        $recorded = record_file_attributes(file_get_contents($reflection->getFileName()));
        $all = class_attributes($reflection, $recorded);
        $other = static fn (array $list): array => array_values(array_filter(
            $list,
            static fn (array $a): bool => !str_starts_with(ltrim($a['name'], '\\'), 'Doctrine\\ORM\\Mapping\\'),
        ));
        $members = static fn (array $pairs): array => array_values(array_filter(
            array_map(static fn (array $pair): array => [$pair[0], $other($pair[1])], $pairs),
            static fn (array $pair): bool => [] !== $pair[1],
        ));
        $described[$class]['validator_attributes'] = [
            'class' => $other($all['class']),
            'properties' => $members($all['properties']),
            'methods' => $members($all['methods']),
        ];
    }

    // Parents and interfaces before the classes that use them.
    $ordered = [];
    $visit = static function (string $name) use (&$visit, &$ordered, $described): void {
        if (isset($ordered[$name]) || !isset($described[$name])) {
            return;
        }
        $class = new ReflectionClass($name);
        if (false !== $class->getParentClass()) {
            $visit($class->getParentClass()->name);
        }
        foreach ($class->getInterfaceNames() as $interface) {
            $visit($interface);
        }
        $ordered[$name] = $described[$name];
    };
    foreach (array_keys($described) as $name) {
        $visit($name);
    }

    $lines = array_map(
        static fn (array $class): string => json_encode($class, JSON_UNESCAPED_SLASHES | JSON_THROW_ON_ERROR),
        array_values($ordered),
    );
    echo '{"php": ', json_encode(PHP_VERSION), ', "classes": [', "\n", implode(",\n", $lines), "\n]}\n";
}
