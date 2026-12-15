<?php
// The hashes SignatureHasher computes, for
// crates/security-core/tests/data/signature.json
// (scripts/record.sh security-core-signature):
//
// - cases: a user (its identifier and one getter per signature property,
//   each value given as {"type", "value"}), the signature properties, the
//   secret and the expire time, with the hash computeSignatureHash()
//   gives, or what it throws ({"class", "message"}).
//
// Only the official php:8.4.27-cli-bookworm image is needed: the classes
// are loaded from upstream/symfony.

spl_autoload_register(static function (string $class): void {
    $packages = [
        'Symfony\\Component\\Security\\Core\\' => 'security-core',
        'Symfony\\Component\\PropertyAccess\\' => 'property-access',
        'Symfony\\Component\\PropertyInfo\\' => 'property-info',
        'Symfony\\Component\\TypeInfo\\' => 'type-info',
        'Symfony\\Component\\String\\' => 'string',
        'Symfony\\Component\\Cache\\' => 'cache',
        'Symfony\\Contracts\\Cache\\' => 'cache-contracts',
        'Symfony\\Contracts\\Service\\' => 'service-contracts',
        'Psr\\Cache\\' => '../psr/cache/src',
        'Psr\\Container\\' => '../psr/container/src',
    ];
    foreach ($packages as $prefix => $package) {
        if (null !== $package && str_starts_with($class, $prefix)) {
            $file = __DIR__.'/../../upstream/symfony/'.$package.'/'.str_replace('\\', '/', substr($class, strlen($prefix))).'.php';
            if (is_file($file)) {
                require $file;
            }
        }
    }
});

use Symfony\Component\PropertyAccess\PropertyAccess;
use Symfony\Component\Security\Core\Signature\SignatureHasher;
use Symfony\Component\Security\Core\User\UserInterface;

enum Status
{
    case Active;
    case Inactive;
}

enum Role: string
{
    case Admin = 'admin';
    case User = 'user';
}

enum Level: int
{
    case One = 1;
}

final class Text implements \Stringable
{
    public function __construct(private string $text)
    {
    }

    public function __toString(): string
    {
        return $this->text;
    }
}

/** A user whose public properties hold the given values. */
#[\AllowDynamicProperties]
final class SignedUser implements UserInterface
{
    public function __construct(private string $identifier, array $values)
    {
        foreach ($values as $name => $value) {
            $this->{$name} = $value;
        }
    }

    public function getUserIdentifier(): string
    {
        return $this->identifier;
    }

    public function getRoles(): array
    {
        return ['ROLE_USER'];
    }
}

/** A value from its description. */
function value(array $value): mixed
{
    return match ($value['type']) {
        'null' => null,
        'string', 'int', 'float', 'bool', 'array' => $value['value'],
        'unit-enum' => constant(Status::class.'::'.$value['value']),
        'string-enum' => constant(Role::class.'::'.$value['value']),
        'int-enum' => constant(Level::class.'::'.$value['value']),
        'date' => new \DateTimeImmutable($value['value'][0], new \DateTimeZone($value['value'][1])),
        'stringable' => new Text($value['value']),
    };
}

$v = static fn (string $type, mixed $value = null): array => ['type' => $type, 'value' => $value];

$cases = [
    ['john', ['password' => $v('string', 'my-password')], 's3cret', 4102444800],
    ['john', ['password' => $v('string', 'my-password')], 'other secret', 4102444800],
    ['john', ['password' => $v('string', 'my-password')], 's3cret', 1700000000],
    ['jane@example.com', ['password' => $v('string', 'pa$$word'), 'email' => $v('string', 'jane@example.com')], 's3cret', 4102444800],
    ['jöhn', ['password' => $v('string', "bytes \u{e9}\u{1F600}")], "secret\u{e9}", 4102444800],
    ['john', [], 's3cret', 4102444800],
    ['john', ['optionalValue' => $v('null')], 's3cret', 4102444800],
    ['john', ['count' => $v('int', 42)], 's3cret', 4102444800],
    ['john', ['count' => $v('int', -7)], 's3cret', 4102444800],
    ['john', ['ratio' => $v('float', 1.5)], 's3cret', 4102444800],
    ['john', ['ratio' => $v('float', 0.30000000000000004)], 's3cret', 4102444800],
    ['john', ['ratio' => $v('float', 1e100)], 's3cret', 4102444800],
    ['john', ['enabled' => $v('bool', true)], 's3cret', 4102444800],
    ['john', ['enabled' => $v('bool', false)], 's3cret', 4102444800],
    ['john', ['status' => $v('unit-enum', 'Active')], 's3cret', 4102444800],
    ['john', ['status' => $v('unit-enum', 'Inactive')], 's3cret', 4102444800],
    ['john', ['role' => $v('string-enum', 'Admin')], 's3cret', 4102444800],
    ['john', ['level' => $v('int-enum', 'One')], 's3cret', 4102444800],
    ['john', ['createdAt' => $v('date', ['2024-01-15 10:30:00', 'UTC'])], 's3cret', 4102444800],
    ['john', ['createdAt' => $v('date', ['2024-01-15 10:30:00.123456', 'Europe/Paris'])], 's3cret', 4102444800],
    ['john', ['createdAt' => $v('date', ['2024-07-01 00:00:00', 'America/New_York'])], 's3cret', 4102444800],
    ['john', ['data' => $v('stringable', 'stringable-value')], 's3cret', 4102444800],
    ['john', ['data' => $v('array', ['invalid'])], 's3cret', 4102444800],
    ['', ['password' => $v('string', '')], 's3cret', 0],
];

$out = [];
$accessor = PropertyAccess::createPropertyAccessor();
foreach ($cases as [$identifier, $values, $secret, $expires]) {
    $user = new SignedUser($identifier, array_map('value', $values));
    $hasher = new SignatureHasher($accessor, array_keys($values), $secret);
    $case = [
        'identifier' => $identifier,
        'values' => $values,
        'secret' => $secret,
        'expires' => $expires,
    ];
    try {
        $case['hash'] = $hasher->computeSignatureHash($user, $expires);
    } catch (\Throwable $e) {
        $case['exception'] = ['class' => $e::class, 'message' => $e->getMessage()];
    }
    $out[] = $case;
}

echo json_encode(['cases' => $out], \JSON_PRETTY_PRINT | \JSON_UNESCAPED_SLASHES | \JSON_UNESCAPED_UNICODE | \JSON_PRESERVE_ZERO_FRACTION), "\n";
