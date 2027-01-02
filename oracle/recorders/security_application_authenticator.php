<?php
// An authenticator, a token, an exception and a response that an application
// writes as its own classes, in the AuthenticatorManager
// (scripts/record.sh security-application-authenticator). Each case gives the
// authenticator another passport; the record has the calls that the
// authenticator got, the response and the token that the storage has after it.
// crates/security-http/tests/application_authenticator_recorded.rs has the
// same classes as PHP objects.
//
//   php security_application_authenticator.php

require '/demo/vendor/autoload.php';

use Symfony\Component\EventDispatcher\EventDispatcher;
use Symfony\Component\HttpFoundation\JsonResponse;
use Symfony\Component\HttpFoundation\Request;
use Symfony\Component\HttpFoundation\Response;
use Symfony\Component\Security\Core\Authentication\Token\AbstractToken;
use Symfony\Component\Security\Core\Authentication\Token\Storage\TokenStorage;
use Symfony\Component\Security\Core\Authentication\Token\TokenInterface;
use Symfony\Component\Security\Core\Exception\AuthenticationException;
use Symfony\Component\Security\Core\User\InMemoryUser;
use Symfony\Component\Security\Core\User\UserInterface;
use Symfony\Component\Security\Http\Authentication\AuthenticatorManager;
use Symfony\Component\Security\Http\Authenticator\AuthenticatorInterface;
use Symfony\Component\Security\Http\Authenticator\Passport\Badge\CsrfTokenBadge;
use Symfony\Component\Security\Http\Authenticator\Passport\Badge\RememberMeBadge;
use Symfony\Component\Security\Http\Authenticator\Passport\Badge\UserBadge;
use Symfony\Component\Security\Http\Authenticator\Passport\Credentials\CustomCredentials;
use Symfony\Component\Security\Http\Authenticator\Passport\Credentials\PasswordCredentials;
use Symfony\Component\Security\Http\Authenticator\Passport\Passport;
use Symfony\Component\Security\Http\Authenticator\Passport\SelfValidatingPassport;
use Symfony\Component\Security\Http\Event\CheckPassportEvent;

class AppToken extends AbstractToken
{
    public function __construct(UserInterface $user, private string $credentials)
    {
        parent::__construct($user->getRoles());
        $this->setUser($user);
    }

    public function getCredentials(): string
    {
        return $this->credentials;
    }
}

class AppException extends AuthenticationException
{
    public function getMessageKey(): string
    {
        return 'The key of the application';
    }
}

class AppResponse extends JsonResponse
{
    public function __construct(private string $text, int $status)
    {
        parent::__construct(null, $status);
    }

    public function setData(mixed $data = []): static
    {
        return parent::setData((array) $data + ['text' => $this->text]);
    }

    public function getText(): string
    {
        return $this->text;
    }
}

function shown(mixed $value): mixed
{
    return match (true) {
        $value instanceof Passport => $value::class.' '.implode(',', array_map(static fn ($class) => substr($class, strrpos($class, '\\') + 1), array_keys($value->getBadges()))),
        $value instanceof Request => $value::class.' '.$value->getPathInfo(),
        $value instanceof Throwable => $value::class.' '.$value->getMessage(),
        $value instanceof TokenInterface => $value::class.' '.$value->getUserIdentifier().' '.implode(',', $value->getRoleNames()),
        default => $value,
    };
}

class AppAuthenticator implements AuthenticatorInterface
{
    public array $calls = [];

    public function __construct(private Closure $passport, private ?Response $success)
    {
    }

    public function supports(Request $request): ?bool
    {
        $this->calls[] = ['supports', shown($request)];

        return true;
    }

    public function authenticate(Request $request): Passport
    {
        $this->calls[] = ['authenticate', shown($request)];

        return ($this->passport)();
    }

    public function createToken(Passport $passport, string $firewallName): TokenInterface
    {
        $this->calls[] = ['createToken', shown($passport), $firewallName];

        return new AppToken($passport->getUser(), $passport->getAttribute('token', 'none'));
    }

    public function onAuthenticationSuccess(Request $request, TokenInterface $token, string $firewallName): ?Response
    {
        $this->calls[] = ['onAuthenticationSuccess', shown($request), shown($token), $firewallName];

        return $this->success;
    }

    public function onAuthenticationFailure(Request $request, AuthenticationException $exception): ?Response
    {
        $this->calls[] = ['onAuthenticationFailure', shown($request), shown($exception), $exception->getMessageKey()];

        return new AppResponse($exception->getMessageKey(), 401);
    }
}

$user = static fn (string $name, ?array $attributes = null) => new InMemoryUser($name, 'hash', $attributes['roles'] ?? ['ROLE_USER']);
$valid = static fn (...$arguments) => static fn () => new SelfValidatingPassport(new UserBadge(...$arguments));
$late = static function () use ($user) {
    $badge = new UserBadge('anna');
    $badge->setUserLoader($user);
    $passport = new SelfValidatingPassport($badge);
    $passport->setAttribute('token', 'secret');

    return $passport;
};
$custom = static fn (mixed $given) => static fn () => new Passport(new UserBadge('anna', $user), new CustomCredentials(static fn ($credentials, UserInterface $user) => $credentials === $user->getUserIdentifier(), $given));
$cases = [
    'signs_in' => $valid('anna', $user),
    'signs_in_with_a_response' => $valid('anna', $user),
    'attributes' => $valid('anna', $user, ['roles' => ['ROLE_ADMIN', 'ROLE_API']]),
    'normalizer' => $valid('ANNA', $user, null, static fn (string $name) => strtolower($name)),
    'empty_after_the_normalizer' => $valid('ANNA', $user, null, static fn (string $name) => ''),
    'set_user_loader' => $late,
    'no_user' => $valid('anna', static fn () => null),
    'another_value' => $valid('anna', static fn () => 'text'),
    'no_loader' => $valid('anna'),
    'empty_identifier' => $valid('', $user),
    'own_exception' => static fn () => throw new AppException('The message of the application'),
    'another_exception' => static fn () => throw new DomainException('stop'),
    'right_credentials' => $custom('anna'),
    'wrong_credentials' => $custom('other'),
    'badges' => static fn () => new SelfValidatingPassport(new UserBadge('anna', $user), [new RememberMeBadge(['p' => 1])]),
    'open_badge' => static fn () => new SelfValidatingPassport(new UserBadge('anna', $user), [new CsrfTokenBadge('login', 'value')]),
    'open_password' => static fn () => new Passport(new UserBadge('anna', $user), new PasswordCredentials('secret')),
    'wrong_credentials_class' => static fn () => new Passport(new UserBadge('anna', $user), new RememberMeBadge()),
];

$recorded = [];
foreach ($cases as $name => $passport) {
    $authenticator = new AppAuthenticator($passport, 'signs_in_with_a_response' === $name ? new AppResponse('welcome', 202) : null);
    $storage = new TokenStorage();
    $dispatcher = new EventDispatcher();
    $dispatcher->addListener(CheckPassportEvent::class, static function (CheckPassportEvent $event): void {
        $passport = $event->getPassport();
        if ($passport->hasBadge(CustomCredentials::class)) {
            $passport->getBadge(CustomCredentials::class)->executeCustomChecker($passport->getUser());
        }
    });
    $manager = new AuthenticatorManager([$authenticator], $storage, $dispatcher, 'main');
    $request = Request::create('/page');
    try {
        $manager->supports($request);
        $response = $manager->authenticateRequest($request);
        $result = ['response' => null === $response ? null : [$response::class, $response->getText(), $response->getStatusCode(), $response->getContent(), $response instanceof JsonResponse]];
    } catch (Throwable $e) {
        $result = ['throws' => $e::class.': '.preg_replace('/, called in .*/', '', $e->getMessage())];
    }
    $token = $storage->getToken();
    $recorded[] = ['name' => $name, 'calls' => $authenticator->calls] + $result + ['token' => null === $token ? null : [shown($token), $token->getCredentials()]];
}
echo json_encode($recorded, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_THROW_ON_ERROR), "\n";
