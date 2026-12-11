<?php
// A FrameworkBundle kernel with forms and validation, booted in the test
// environment with debug, on the install of an application that requires
// symfony/framework-bundle, symfony/form and symfony/validator
// (lib/upstream_install.php); the form factory of its container creates
// and submits a form with constraints.
// (scripts/record.sh framework-bundle-form-validation)
//
// The kernel (FormValidationKernel) is a MicroKernelTrait kernel with
// only FrameworkBundle and this configuration:
//   framework: { secret: S3CRET, test: true, http_method_override: false,
//     handle_all_throwables: true, php_errors: { log: true },
//     csrf_protection: false, form: true, validation: { enabled: true } }
// and a public alias app.form_factory of form.factory.
//
// The form ("form", FormType) has a TextType "name" with NotBlank and
// Length(max: 3) constraints, and a TextType "email" with an Email
// constraint. Each case submits data and records:
// - "valid": isValid();
// - "errors": getErrors(true) as [origin name, message, message template,
//   parameters, cause property path, cause code, constraint class].
//
// Records also:
// - "versions": the installed packages, their normalized versions and
//   whether only the require-dev list reaches them;
// - "classes": every class PHP declared at the end (lib/declared_classes.php);
// - "booted": the services the booted container holds, public
//   ($services) then private ($privates), in creation order, once the
//   cases ran.
//
// Paths are written from ROOT: upstream/ is ROOT/vendor, the project
// directory ROOT/project.
//
// Output: crates/framework-bundle/tests/data/form_validation.json

ini_set('display_errors', 'stderr');
error_reporting(E_ALL);
require __DIR__.'/lib/upstream_install.php';
require __DIR__.'/lib/declared_classes.php';

$versions = upstream_install('symfony/framework-bundle', ['symfony/form', 'symfony/validator']);

use Symfony\Bundle\FrameworkBundle\FrameworkBundle;
use Symfony\Bundle\FrameworkBundle\Kernel\MicroKernelTrait;
use Symfony\Component\DependencyInjection\Container;
use Symfony\Component\DependencyInjection\Loader\Configurator\ContainerConfigurator;
use Symfony\Component\Form\Extension\Core\Type\FormType;
use Symfony\Component\Form\Extension\Core\Type\TextType;
use Symfony\Component\HttpKernel\Kernel;
use Symfony\Component\Validator\Constraints\Email;
use Symfony\Component\Validator\Constraints\Length;
use Symfony\Component\Validator\Constraints\NotBlank;

$projectDir = '/tmp/project';
@mkdir($projectDir, 0o777, true);
$root = static fn (string $s): string => str_replace(['/tmp/var', $projectDir, '/work/upstream'], ['ROOT/project/var', 'ROOT/project', 'ROOT/vendor'], $s);

final class FormValidationKernel extends Kernel
{
    use MicroKernelTrait;

    public function registerBundles(): iterable
    {
        return [new FrameworkBundle()];
    }

    public function getProjectDir(): string
    {
        return '/tmp/project';
    }

    public function getCacheDir(): string
    {
        return '/tmp/var/cache/'.$this->environment;
    }

    public function getLogDir(): string
    {
        return '/tmp/var/log';
    }

    protected function configureContainer(ContainerConfigurator $container): void
    {
        $container->extension('framework', [
            'secret' => 'S3CRET',
            'test' => true,
            'http_method_override' => false,
            'handle_all_throwables' => true,
            'php_errors' => ['log' => true],
            'csrf_protection' => false,
            'translator' => false,
            'form' => true,
            'validation' => ['enabled' => true],
        ]);
        // The form factory is private and unused: a public alias keeps it.
        $container->services()->alias('app.form_factory', 'form.factory')->public();
    }
}

$kernel = new FormValidationKernel('test', true);
$kernel->boot();
$factory = $kernel->getContainer()->get('app.form_factory');

$case = static function (array $data) use ($factory): array {
    $form = $factory->createNamedBuilder('form', FormType::class)
        ->add('name', TextType::class, ['constraints' => [new NotBlank(), new Length(max: 3)]])
        ->add('email', TextType::class, ['constraints' => [new Email()]])
        ->getForm();
    $form->submit($data);
    $errors = [];
    foreach ($form->getErrors(true) as $error) {
        $cause = $error->getCause();
        $errors[] = [
            $error->getOrigin()?->getName(),
            $error->getMessage(),
            $error->getMessageTemplate(),
            $error->getMessageParameters(),
            $cause?->getPropertyPath(),
            $cause?->getCode(),
            null === $cause?->getConstraint() ? null : $cause->getConstraint()::class,
        ];
    }

    return ['data' => $data, 'valid' => $form->isValid(), 'errors' => $errors];
};

$cases = [
    $case(['name' => 'Ann', 'email' => 'ann@example.com']),
    $case(['name' => '', 'email' => 'ann@example.com']),
    $case(['name' => 'Annabel', 'email' => 'not an email']),
    $case(['email' => 'ann@example.com', 'extra' => 'x']),
];

$property = static fn (string $name): array => array_keys((new ReflectionProperty(Container::class, $name))->getValue($kernel->getContainer()));
$booted = ['services' => $property('services'), 'privates' => $property('privates')];

echo json_encode([
    'versions' => $versions,
    'cases' => $cases,
    'classes' => declared_classes($root),
    'booted' => $booted,
], JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_THROW_ON_ERROR), "\n";
