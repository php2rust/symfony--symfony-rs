<?php
// Records how PHP reflects symfony/validator's test fixtures
// (Tests/Fixtures), for crates/validator/tests/common: classes, parents,
// interfaces, methods, properties (types, defaults in lib/typed.php's
// format, hooks) and attributes (lib/attributes.php: their classes and
// constructor arguments, in reflection order).
//
//   php oracle/recorders/validator_fixtures.php > crates/validator/tests/data/fixtures.json

require __DIR__.'/lib/typed.php';
require __DIR__.'/lib/attributes.php';

$root = dirname(__DIR__, 2).'/upstream/symfony';
spl_autoload_register(static function (string $class) use ($root): void {
    foreach ([
        'Symfony\\Component\\Validator\\' => 'validator',
        'Symfony\\Contracts\\Translation\\' => 'translation-contracts',
        'Symfony\\Component\\Yaml\\' => 'yaml',
    ] as $prefix => $dir) {
        if (str_starts_with($class, $prefix)) {
            $file = $root.'/'.$dir.'/'.str_replace('\\', '/', substr($class, strlen($prefix))).'.php';
            if (is_file($file)) {
                require_once $file;
            }
        }
    }
});

$fixtures = $root.'/validator/Tests/Fixtures';
$files = new RecursiveIteratorIterator(new RecursiveDirectoryIterator($fixtures, FilesystemIterator::SKIP_DOTS));
$paths = [];
foreach ($files as $file) {
    // Fixtures/Validation belongs to ValidationBundleTest; its Article
    // implements an interface that does not exist.
    if ('php' === $file->getExtension() && !str_contains($file->getPathname(), '/Fixtures/Validation/')) {
        $paths[] = $file->getPathname();
    }
}
sort($paths);
$attributes = [];
foreach ($paths as $path) {
    require_once $path;
    $attributes += record_file_attributes(file_get_contents($path));
}

// Tests/Constraints/Fixtures: the fixtures of the constraint tests.
$constraintFixtures = $root.'/validator/Tests/Constraints/Fixtures';
// WhenTestWithClosure.php and CallbackTestWithClosure.php put closures in
// attributes, which PHP 8.4 cannot compile (upstream runs those tests on
// PHP 8.5 only).
$paths = array_filter(glob($constraintFixtures.'/*.php'), static fn ($p) => !str_ends_with($p, 'TestWithClosure.php'));
sort($paths);
foreach ($paths as $path) {
    require_once $path;
    $attributes += record_file_attributes(file_get_contents($path));
}

// Tests/Dummy: the classes of DebugCommandTest.
$paths = glob($root.'/validator/Tests/Dummy/*.php');
sort($paths);
foreach ($paths as $path) {
    require_once $path;
    $attributes += record_file_attributes(file_get_contents($path));
}

// Classes that a test file declares next to its test case: the class
// declaration is taken from the file's tokens and declared on its own, as
// the test case's parent (PHPUnit) is not installed here.
$testFileClasses = [
    'Constraints/AbstractComparisonValidatorTestCase.php' => ['ComparisonTest_Class'],
    'Constraints/AtLeastOneOfValidatorTest.php' => ['ExpressionConstraintNested', 'Data'],
    'Constraints/AudioTest.php' => ['AudioDummy'],
    'Constraints/BicValidatorTest.php' => ['BicComparisonTestClass', 'BicDummy'],
    'Constraints/RangeValidatorTest.php' => ['Limit', 'MinMax'],
    'Constraints/CardSchemeTest.php' => ['CardSchemeDummy'],
    'Constraints/CascadeTest.php' => ['CascadeDummy'],
    'Constraints/CharsetTest.php' => ['CharsetDummy'],
    'Constraints/ChoiceTest.php' => ['ChoiceDummy'],
    'Constraints/CidrTest.php' => ['CidrDummy'],
    'Constraints/CountTest.php' => ['CountDummy'],
    'Constraints/CountryTest.php' => ['CountryDummy'],
    'Constraints/CssColorTest.php' => ['CssColorDummy'],
    'Constraints/CronTest.php' => ['CronDummy'],
    'Constraints/CurrencyTest.php' => ['CurrencyDummy'],
    'Constraints/DateTest.php' => ['DateDummy'],
    'Constraints/DateTimeTest.php' => ['DateTimeDummy'],
    'Constraints/DisableAutoMappingTest.php' => ['DisableAutoMappingDummy'],
    'Constraints/DivisibleByTest.php' => ['DivisibleByDummy'],
    'Constraints/EmailTest.php' => ['EmailDummy'],
    'Constraints/EnableAutoMappingTest.php' => ['EnableAutoMappingDummy'],
    'Constraints/EqualToTest.php' => ['EqualToDummy'],
    'Constraints/ExpressionSyntaxTest.php' => ['ExpressionSyntaxDummy'],
    'Constraints/ExpressionTest.php' => ['ExpressionDummy'],
    'Constraints/FileTest.php' => ['FileDummy'],
    'Constraints/GreaterThanOrEqualTest.php' => ['GreaterThanOrEqualDummy'],
    'Constraints/GreaterThanTest.php' => ['GreaterThanDummy'],
    'Constraints/HostnameTest.php' => ['HostnameDummy'],
    'Constraints/ImageTest.php' => ['ImageDummy'],
    'Constraints/IbanValidatorTest.php' => ['IbanDummy'],
    'Constraints/IdenticalToTest.php' => ['IdenticalToDummy'],
    'Constraints/IpTest.php' => ['IpDummy'],
    'Constraints/IsbnTest.php' => ['IsbnDummy'],
    'Constraints/IsinTest.php' => ['IsinDummy'],
    'Constraints/IssnTest.php' => ['IssnDummy'],
    'Constraints/JsonTest.php' => ['JsonDummy'],
    'Constraints/LanguageTest.php' => ['LanguageDummy'],
    'Constraints/LengthTest.php' => ['LengthDummy'],
    'Constraints/LessThanOrEqualTest.php' => ['LessThanOrEqualDummy'],
    'Constraints/LessThanTest.php' => ['LessThanDummy'],
    'Constraints/LocaleTest.php' => ['LocaleDummy'],
    'Constraints/LuhnTest.php' => ['LuhnDummy'],
    'Constraints/MacAddressTest.php' => ['MacAddressDummy'],
    'Constraints/NegativeOrZeroTest.php' => ['NegativeOrZeroDummy'],
    'Constraints/NegativeTest.php' => ['NegativeDummy'],
    'Constraints/NotBlankTest.php' => ['NotBlankDummy'],
    'Constraints/NotCompromisedPasswordTest.php' => ['NotCompromisedPasswordDummy'],
    'Constraints/NotEqualToTest.php' => ['NotEqualToDummy'],
    'Constraints/NotIdenticalToTest.php' => ['NotIdenticalToDummy'],
    'Constraints/PositiveOrZeroTest.php' => ['PositiveOrZeroDummy'],
    'Constraints/PositiveTest.php' => ['PositiveDummy'],
    'Constraints/RegexTest.php' => ['RegexDummy'],
    'Constraints/SequentiallyValidatorTest.php' => ['SequentiallyValidContainer', 'SequentiallyValidChild', 'SequentiallyInvalidChild', 'SequentiallyStaticGroupSequenceContainer', 'DirectStaticGroupSequenceContainer', 'SequentiallyCascadingStaticGroupSequenceContainer', 'DirectCascadingStaticGroupSequenceContainer', 'SequentiallyGroupSequenceProviderContainer', 'DirectGroupSequenceProviderContainer', 'SequentiallyCascadingGroupSequenceProviderContainer', 'DirectCascadingGroupSequenceProviderContainer', 'SequentiallyGroupSequenceChild', 'SequentiallyCurrentGroupOnlyChild', 'ComposedGroupSequenceProperties', 'ComposedStaticGroupSequenceContainer', 'ComposedCascadingStaticGroupSequenceContainer', 'ComposedGroupSequenceProviderContainer', 'ComposedCascadingGroupSequenceProviderContainer', 'CompoundWithSequentiallyValid', 'CompoundWithValidSequence', 'ContextualValidGroupSequenceContainer', 'ContextualValidGroupSequenceChild', 'ContextualValid', 'ContextualValidValidator'],
    'Constraints/TimeTest.php' => ['TimeDummy'],
    'Constraints/TimezoneTest.php' => ['TimezoneDummy'],
    'Constraints/TraverseTest.php' => ['TraverseDummy', 'DoNotTraverseMe'],
    'Constraints/TypeTest.php' => ['TypeDummy'],
    'Constraints/UlidTest.php' => ['UlidDummy'],
    'Constraints/UniqueTest.php' => ['UniqueDummy'],
    'Constraints/UrlTest.php' => ['UrlDummy'],
    'Constraints/UuidTest.php' => ['UuidDummy'],
    'Constraints/VideoTest.php' => ['VideoDummy'],
    'Constraints/ValidTest.php' => ['ValidDummy'],
    'Constraints/ValidValidatorTest.php' => ['Foo', 'FooBar', 'FooBarBaz', 'FooTraversables'],
    'Constraints/WeekTest.php' => ['WeekDummy'],
    'Constraints/WordCountTest.php' => ['WordCountDummy'],
    'Constraints/XmlTest.php' => ['XmlDummy'],
    'Constraints/YamlTest.php' => ['YamlDummy'],
    'DependencyInjection/AttributeMetadataPassTest.php' => ['_AttrMeta_Source', '_AttrMeta_Target', '_AttrMeta_BadSource', '_AttrMeta_PublicProperty', '_AttrMeta_PrivateProperty', '_AttrMeta_PrivatePromotedProperty', '_AttrMeta_PrivateCallback', '_AttrMeta_NoConstraint', '_AttrMeta_NotAutoconfigured', '_AttrMeta_IgnoredAttributes', '_AttrMeta_PrivatePropertyFromTrait'],
    'Mapping/Loader/AttributeLoaderTest.php' => ['_AttrMap_Target', '_AttrMap_Source', '_AttrMap_TargetWithOwnConstraints', '_AttrMap_ExtensionForTargetWithOwnConstraints', '_AttrMap_ClassLevelSource'],
];
$declaredIn = [];
foreach ($testFileClasses as $file => $classes) {
    $code = file_get_contents($root.'/validator/Tests/'.$file);
    $tokens = token_get_all($code);
    $attributes += record_file_attributes($code);
    $namespace = '';
    $uses = '';
    $depth = 0;
    foreach ($tokens as $i => $token) {
        if (is_array($token) && T_NAMESPACE === $token[0]) {
            for ($j = $i + 1; ';' !== $tokens[$j]; ++$j) {
                $namespace .= is_array($tokens[$j]) ? trim($tokens[$j][1]) : '';
            }
        } elseif (is_array($token) && T_USE === $token[0] && 0 === $depth) {
            // the file's imports: attributes name classes through them
            for ($j = $i; ';' !== $tokens[$j]; ++$j) {
                $uses .= is_array($tokens[$j]) ? $tokens[$j][1] : $tokens[$j];
            }
            $uses .= '; ';
        } elseif ('{' === $token) {
            ++$depth;
        } elseif ('}' === $token) {
            --$depth;
        }
    }
    foreach ($classes as $class) {
        $start = null;
        foreach ($tokens as $i => $token) {
            if (is_array($token) && in_array($token[0], [T_CLASS, T_TRAIT], true) && is_array($tokens[$i + 2]) && $class === $tokens[$i + 2][1]) {
                $start = $i;
                // keep "final" and the attributes in front of "class"
                for ($k = $i - 1; $k >= 0; --$k) {
                    if (is_array($tokens[$k]) && in_array($tokens[$k][0], [T_FINAL, T_WHITESPACE], true)) {
                        $start = $k;
                    } elseif (']' === $tokens[$k]) {
                        for ($depth = 0; $k >= 0; --$k) {
                            $piece = is_array($tokens[$k]) ? $tokens[$k][1] : $tokens[$k];
                            if (']' === $piece || ')' === $piece) {
                                ++$depth;
                            } elseif ('[' === $piece || '(' === $piece || '#[' === $piece) {
                                --$depth;
                            }
                            if (0 === $depth) {
                                break;
                            }
                        }
                        $start = $k;
                    } else {
                        break;
                    }
                }
                break;
            }
        }
        if (null === $start) {
            throw new RuntimeException(sprintf('No class "%s" in "%s".', $class, $file));
        }
        $text = '';
        $depth = 0;
        for ($i = $start; $i < count($tokens); ++$i) {
            $piece = is_array($tokens[$i]) ? $tokens[$i][1] : $tokens[$i];
            $text .= $piece;
            if ('{' === $piece || (is_array($tokens[$i]) && T_CURLY_OPEN === $tokens[$i][0])) {
                ++$depth;
            } elseif ('}' === $piece) {
                --$depth;
                if (0 === $depth) {
                    break;
                }
            }
        }
        eval('namespace '.$namespace.'; '.$uses.$text);
        $declaredIn[$namespace.'\\'.$class] = $file;
    }
}

$prefixes = [
    'Symfony\\Component\\Validator\\Tests\\Fixtures\\',
    'Symfony\\Component\\Validator\\Tests\\Constraints\\',
    'Symfony\\Component\\Validator\\Tests\\Mapping\\',
    'Symfony\\Component\\Validator\\Tests\\DependencyInjection\\',
    'Symfony\\Component\\Validator\\Tests\\Dummy\\',
];
$names = array_merge(get_declared_classes(), get_declared_interfaces(), get_declared_traits());
$names = array_values(array_filter($names, static function ($n) use ($prefixes) {
    foreach ($prefixes as $prefix) {
        if (str_starts_with($n, $prefix)) {
            return true;
        }
    }

    return false;
}));
sort($names);

/** The file of a class: relative to Tests/Fixtures, or to Tests/ for the others. */
function class_file(ReflectionClass $c, string $fixtures, array $declaredIn): string
{
    if (isset($declaredIn[$c->name])) {
        return $declaredIn[$c->name];
    }
    $file = $c->getFileName();
    if (str_starts_with($file, $fixtures.'/')) {
        return substr($file, strlen($fixtures) + 1);
    }

    return substr($file, strlen(dirname($fixtures)) + 1);
}

function visibility(ReflectionMethod|ReflectionProperty $r): string
{
    return $r->isPrivate() ? 'private' : ($r->isProtected() ? 'protected' : 'public');
}

function type(?ReflectionType $t): ?string
{
    return null === $t ? null : (string) $t;
}

function parameter(ReflectionParameter $p): array
{
    $out = [
        'name' => $p->name,
        'type' => type($p->getType()),
        'optional' => $p->isOptional(),
        'variadic' => $p->isVariadic(),
    ];
    if ($p->isDefaultValueAvailable()) {
        try {
            $out['default'] = typed_value($p->getDefaultValue());
        } catch (Throwable) {
        }
    }

    return $out;
}

$out = [];
foreach ($names as $name) {
    $c = new ReflectionClass($name);
    $class = [
        'name' => $c->name,
        'kind' => $c->isEnum() ? 'enum' : ($c->isInterface() ? 'interface' : ($c->isTrait() ? 'trait' : 'class')),
        'abstract' => $c->isAbstract() && !$c->isInterface(),
        'file' => class_file($c, $fixtures, $declaredIn),
        'parent' => $c->getParentClass() ? $c->getParentClass()->name : null,
        'interfaces' => $c->getInterfaceNames(),
        'backing' => $c->isEnum() ? type((new ReflectionEnum($name))->getBackingType()) : null,
        'traits' => $c->getTraitNames(),
        'methods' => [],
        'properties' => [],
        'attributes' => class_attributes($c, $attributes),
    ];
    foreach ($c->getMethods() as $m) {
        $class['methods'][] = [
            'name' => $m->name,
            'class' => $m->class,
            'visibility' => visibility($m),
            'static' => $m->isStatic(),
            'abstract' => $m->isAbstract(),
            'return' => type($m->getReturnType()),
            'parameters' => array_map('parameter', $m->getParameters()),
        ];
    }
    $defaults = $c->getDefaultProperties();
    foreach ($c->getProperties() as $p) {
        $class['properties'][] = [
            'name' => $p->name,
            'class' => $p->class,
            'visibility' => visibility($p),
            'static' => $p->isStatic(),
            'readonly' => $p->isReadOnly(),
            'virtual' => $p->isVirtual(),
            'get_hook' => $p->hasHook(PropertyHookType::Get),
            'set_hook' => $p->hasHook(PropertyHookType::Set),
            'type' => type($p->getType()),
            'default' => $p->hasDefaultValue() || array_key_exists($p->name, $defaults) && $p->isStatic() ? typed_value($p->isStatic() ? $defaults[$p->name] : $p->getDefaultValue()) : null,
        ];
    }
    $out[] = $class;
}

echo json_encode($out, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_PRESERVE_ZERO_FRACTION | JSON_THROW_ON_ERROR), "\n";
