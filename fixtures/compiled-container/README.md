<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# Compiled container fixture

Private workspace crate; MIT. The proof for option C: a Symfony service
configuration compiled to Rust at build time creates the same services as
`ContainerBuilder::get()` does from the same configuration.

- `config/services.yaml`: the services. Their parameters include a class
  name and an escaped `%`. There is a private service shared by two others,
  inline services, a public alias, method calls with a skipped optional
  one, a configurator, a non-shared service, a factory with a wither, and a
  deprecated service.
- `src/classes.rs`: the class registry, which holds the Rust code of each
  constructor, method and static factory method.
- `src/setup.rs`: the `ContainerBuilder`, loaded with `YamlFileLoader` and
  compiled.
- `build.rs`: compiles the builder with `symfony-di-emitter`'s
  `compile_container()` into `OUT_DIR/container.rs`. It tells Cargo to
  rerun when `config/` or a resource the builder tracked changes.
- `src/lib.rs`: includes the generated container; `container()` creates
  it.

| Claim | Test |
|---|---|
| Getting every public service and alias twice, then the removed ids, gives the same objects, shared instances, deprecations and errors from the compiled container as from `ContainerBuilder::get()` | `tests/equivalence.rs::the_compiled_container_creates_what_the_builder_creates` |
| The objects are the configured ones | `the_services_are_built_as_configured` |
| The parameters are the builder's compiled parameters, and the container is compiled | `the_parameters_are_the_compiled_ones` |
| An env parameter is read on first use; a service closure creates its service when called (or gives `null` for a missing one); an iterator yields the services that exist, an uninitialized one only once created; a service locator creates its services on `get()` (shared, private, non-shared, uninitialized and the container) and gives upstream's not-found message; a lazy service is a proxy, shared at once, that creates its instance on the first call (with a constructor or a factory); a closure keeps its container, as PHP's does: it still gives the shared service when nothing else holds the container | `tests/dumped_features.rs` |
| A kernel whose `initializeContainer()` takes the compiled container boots with it: its container creates the services and holds the kernel as `kernel` | `tests/kernel.rs::the_kernel_boots_with_the_compiled_container` |
