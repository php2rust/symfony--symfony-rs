# Typed pages

Owner's decision (December 30): the port behaves as PHP by default, and an
application can write its busy pages in typed Rust, one at a time.

A typed page is a normal controller method. The runtime, the kernel, the
routes, the listeners, the session, the security and the CSRF tokens are the
same as for the other pages. Only two parts change:

| Part | Page as in PHP | Typed page |
|---|---|---|
| Data | Doctrine entities | SQL into Rust structs |
| HTML | a Twig template | a template that is compiled with its types, such as Askama |

The controller gives the HTML to `Response::new()`, as `render()` does. The
libraries for typed data and templates are dependencies of the application.
No crate of this repository needs them.

## When to use one

Move the application first, with its Twig templates and entities, and compare
it with PHP. Then measure. Change a page only when it is busy and slow.

On the first page of a small application (50 rows, SQLite, 50 connections, 2
CPUs, median of 3 rounds on one computer, link-time optimization on), the
page as in PHP gave 914 pages a second and the typed page 2,307.

## What is not the same

- Doctrine's events, filters and type conversions do not run. The SQL must do
  what they did.
- Changes that are in the entity manager and not in the database yet are not
  in the result.
- Twig extensions, globals and overridden templates do not apply.
- The HTML can have other white space, and other names for the same
  character (`&#38;` for `&amp;`).
- `csrf_token()` in Twig gives a new text for each call. A typed page that
  asks for the token once has one text for all its forms. Both are valid.

## Rules

- Use the database connection of the request, with bound parameters only.
- Keep nothing of a visitor in a `static` or in the shared state of the
  application.
- Keep the old page as a test: load both as a guest, as a signed-in person
  and with special characters in the data, and compare the content.
