<?php
// A request handler of an application's own class, and form types that no
// extension knows (crates/form/tests/data/request_handlers.json).
// "requests": what the form holds after the handler got each request.
// "types": what the factory gives for a class that it must make itself.
// "errors": wrong arguments.
// Output: crates/form/tests/data/request_handlers.json
// (scripts/record.sh form-request-handlers).

require getenv('ORACLE_AUTOLOAD') ?: '/demo/vendor/autoload.php';

use Symfony\Component\Form\AbstractType;
use Symfony\Component\Form\Extension\Core\Type\FileType;
use Symfony\Component\Form\Extension\Core\Type\FormType;
use Symfony\Component\Form\Extension\Core\Type\TextType;
use Symfony\Component\Form\Extension\HttpFoundation\HttpFoundationRequestHandler;
use Symfony\Component\Form\Extension\HttpFoundation\Type\FormTypeHttpFoundationExtension;
use Symfony\Component\Form\FormInterface;
use Symfony\Component\Form\Forms;
use Symfony\Component\Form\RequestHandlerInterface;

final class ListHandler implements RequestHandlerInterface
{
    public function handleRequest(FormInterface $form, mixed $request = null): void
    {
        if (!is_array($request)) {
            throw new DomainException('Not a list for '.$form->getName().'.', 6);
        }
        if (isset($request[$form->getName()])) {
            $form->submit($request[$form->getName()], false);
        }
    }

    public function isFileUpload(mixed $data): bool
    {
        if ('broken' === $data) {
            throw new DomainException('No uploads today.', 7);
        }

        return is_string($data) && str_starts_with($data, 'file:');
    }

    public function getUploadFileError(mixed $data): ?int
    {
        return 'file:partial' === $data ? \UPLOAD_ERR_PARTIAL : null;
    }
}

final class PlainType extends AbstractType
{
    public function getParent(): string
    {
        return TextType::class;
    }

    public function getBlockPrefix(): string
    {
        return 'shop_plain';
    }
}

final class NotAType
{
    public function __construct(string $needed)
    {
    }
}

function attempt(callable $call): array
{
    try {
        return ['gives' => $call()];
    } catch (Throwable $e) {
        return ['class' => $e::class, 'message' => preg_replace('/, called in .*$/', '', $e->getMessage()), 'code' => $e->getCode()];
    }
}

$handler = new ListHandler();
$factory = Forms::createFormFactoryBuilder()
    ->addTypeExtension(new FormTypeHttpFoundationExtension($handler))
    ->getFormFactory();

$requests = [
    'submitted' => ['order' => ['note' => 'Hello', 'picture' => 'file:a']],
    'partial' => ['order' => ['note' => 'Hello', 'picture' => 'file:partial']],
    'not_a_file' => ['order' => ['picture' => 'text']],
    'own_exception' => ['order' => ['picture' => 'broken']],
    'other_form' => ['other' => ['note' => 'Hello']],
    'not_a_list' => 5,
];
$results = ['requests' => [], 'types' => [], 'errors' => []];
foreach ($requests as $name => $request) {
    $results['requests'][$name] = attempt(static function () use ($factory, $request) {
        $form = $factory->createNamedBuilder('order', FormType::class)
            ->add('note', TextType::class)
            ->add('picture', FileType::class)
            ->getForm();
        $form->handleRequest($request);

        return [
            'data' => $form->getData(),
            'submitted' => $form->isSubmitted(),
            'errors' => array_map(static fn ($error) => $error->getMessage(), iterator_to_array($form->getErrors(true))),
        ];
    });
}

foreach (['PlainType', 'NotAType', 'Missing'] as $type) {
    $results['types'][$type] = attempt(static fn () => $factory->createNamed('plain', $type, 'text')->createView()->vars['block_prefixes']);
}

$builder = $factory->createNamedBuilder('plain', FormType::class);
$results['errors'] = [
    'own' => attempt(static fn () => $builder->getRequestHandler() === $handler),
    'set' => attempt(static fn () => $builder->setRequestHandler(new HttpFoundationRequestHandler())->getRequestHandler()::class),
    'wrong' => attempt(static fn () => $builder->setRequestHandler(new NotAType('x'))),
    'extension' => attempt(static fn () => new FormTypeHttpFoundationExtension(new NotAType('x'))),
];
echo json_encode($results, \JSON_PRETTY_PRINT | \JSON_UNESCAPED_SLASHES | \JSON_THROW_ON_ERROR), "\n";
