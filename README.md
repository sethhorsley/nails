<div align="center">

<img src="docs/assets/logo.png" alt="RRails" width="200">

**Rails conventions, in Rust.**

[![CI](https://github.com/sethhorsley/rrails/actions/workflows/ci.yml/badge.svg)](https://github.com/sethhorsley/rrails/actions/workflows/ci.yml)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](#license)
![Status: experimental](https://img.shields.io/badge/status-experimental-orange.svg)

[Quick start](#quick-start) ·
[Tour](#a-short-tour) ·
[Rails → RRails](docs/rails-to-rrails.md) ·
[Databases](docs/databases.md) ·
[Contributing](CONTRIBUTING.md)

</div>

---

If you know Rails, you already know most of RRails. `rrails new`,
`rrails g scaffold`, `db:migrate`, fixtures and system tests work the way you
expect, with the same names and the same app layout. Your models and
controllers are plain synchronous Rust, with no `.await`.

```rust
#[rrails::model]
#[derive(Debug, Clone, Default)]
#[has_many(Comment, dependent = destroy)]
pub struct Post {
    pub id: i64,
    pub title: String,
    pub published: bool,
    pub created_at: DateTime,
    pub updated_at: DateTime,
}

let posts = Post::where_eq("published", true).order("created_at DESC").load()?;
```

> [!NOTE]
> RRails is young and built by one person. Use it for side projects, not
> production yet. Missing pieces are tracked in the
> [Rails parity issues][parity].

[parity]: https://github.com/sethhorsley/rrails/issues?q=is%3Aissue+is%3Aopen+label%3A%22rails+parity%22

## Quick start

You need a Rust toolchain. Install the CLI from a checkout of this repo:

```sh
git clone https://github.com/sethhorsley/rrails
cd rrails
cargo install --path crates/rrails-cli
```

Generated apps depend on this checkout by path, so keep it where it is. Set
`RRAILS_PATH` to use a different copy.

Then make an app:

```sh
rrails new blog
cd blog
rrails generate scaffold Post title:string body:text published:boolean
rrails db:migrate
rrails server        # http://localhost:3000/posts
```

Run `rrails` with no arguments to list every command.

<details>
<summary><b>What <code>rrails new</code> makes</b></summary>

The same layout as a Rails app, with Rust files where Rails has Ruby. Here it
is after `rrails g scaffold Post title:string`:

```text
blog/
├── Cargo.toml
├── app/
│   ├── controllers/
│   │   ├── mod.rs
│   │   └── posts_controller.rs
│   ├── jobs/mod.rs
│   ├── mailers/mod.rs
│   ├── models/
│   │   ├── mod.rs
│   │   └── post.rs
│   └── views/
│       ├── layouts/
│       │   ├── application.html.jinja
│       │   ├── mailer.html.jinja
│       │   └── mailer.text.jinja
│       └── posts/
│           ├── _form.html.jinja
│           ├── _post.html.jinja
│           ├── _post.json.jinja
│           ├── edit.html.jinja
│           ├── index.html.jinja
│           ├── index.json.jinja
│           ├── new.html.jinja
│           ├── show.html.jinja
│           └── show.json.jinja
├── config/
│   ├── credentials.yml.enc
│   ├── database.yml
│   ├── master.key           # git-ignored
│   └── routes.rs
├── db/
│   ├── migrate/
│   │   ├── 20261201195110_create_posts.rs
│   │   └── mod.rs           # rewritten by the generators
│   ├── schema.sql           # written by db:migrate
│   └── seeds.rs
├── public/                  # 404.html, 500.html, robots.txt, assets/
├── src/
│   ├── lib.rs               # the Application: routes, migrations, jobs
│   └── main.rs              # the binary behind `rrails server`, `db:*`, ...
├── test/
│   ├── controllers/posts_controller_test.rs
│   ├── fixtures/posts.yml
│   ├── models/post_test.rs
│   ├── main.rs
│   └── test_helper.rs
├── log/  storage/  tmp/
└── README.md
```

</details>

## Features

- **Active Record:** `#[rrails::model]`, validations, callbacks,
  transactions, `has_many`, `has_one`, `through`, polymorphic associations and
  `includes`.
- **Controllers and routes:** `resources`, strong params, `before_action`,
  `respond_to`, flash, and signed and encrypted cookies.
- **Views:** Jinja templates with Rails helper names: `link_to`,
  `form_with`, `content_for`, partials and JSON views.
- **Generators:** `scaffold`, `model`, `migration`, `controller`, `job`,
  `mailer`, `script`, `system_test` and `authentication`.
- **Jobs and mail:** `perform_later`, mailers with `deliver_later`, and a
  mail preview at `/rrails/mails` in development.
- **Testing:** fixtures, integration tests, `assert_select`, and system tests
  in headless Chrome.
- **Databases:** SQLite by default, Postgres with `-d postgresql`.
- **Dev tools:** a server that rebuilds on save and shows compile errors in
  the browser, plus `console`, `runner`, `dbconsole` and encrypted
  credentials.

Under the hood it's [axum](https://github.com/tokio-rs/axum) and tokio for
HTTP, and [minijinja](https://github.com/mitsuhiko/minijinja) for views.

## A short tour

The code below is what the generators write, plus a few lines added by hand.

### Models

A model is a struct with `#[rrails::model]`. The table is the plural of the
struct name. Associations are attributes; validations go in `Validations`.

```rust
use rrails::prelude::*;

#[rrails::model]
#[derive(Debug, Clone, Default)]
#[has_many(Comment, dependent = destroy)]
pub struct Post {
    pub id: i64,
    pub title: String,
    pub body: String,
    pub published: bool,
    pub created_at: DateTime,
    pub updated_at: DateTime,
}

impl Validations for Post {
    fn validate(&self, errors: &mut Errors) {
        errors.validates_presence_of("title", &self.title);
    }
}

#[rrails::model]
#[derive(Debug, Clone, Default)]
pub struct Comment {
    pub id: i64,
    #[belongs_to(Post)]
    pub post_id: i64,
    pub body: String,
    pub created_at: DateTime,
    pub updated_at: DateTime,
}
```

That gives you `post.comments()`, `comment.post()`, `Post::find(id)`,
`Post::where_eq("title", "x").order("created_at DESC").load()` and the rest.

### Controllers and routes

Controllers implement `Controller`. This is the scaffold's `create`:

```rust
fn create(c: &mut Ctx) -> Result<Response> {
    let mut post = Post::new(&post_params(c)?);

    match post.save() {
        Ok(()) => c.respond_to(
            |c| {
                c.flash("notice", "Post was successfully created.");
                c.redirect_to(c.path_for("post", &post))
            },
            |c| {
                let location = c.url_for("post", &post);
                Ok(c.render_status("show", 201, context! { post })?.location(&location))
            },
        ),
        Err(Error::RecordInvalid(errors)) => c.respond_to(
            |c| c.render_status("new", 422, context! { post, errors }),
            |c| c.render_json(422, &errors.as_json()),
        ),
        Err(e) => Err(e),
    }
}

// Only allow a list of trusted parameters through.
fn post_params(c: &Ctx) -> Result<Params> {
    c.params().expect("post", &["title", "body", "published"])
}
```

Routes live in `config/routes.rs`:

```rust
pub fn draw(r: &mut Routes) {
    r.resources::<PostsController>("posts");
    r.get("/up", rrails::health::show).as_("rrails_health_check");
}
```

### Views

Views are Jinja templates in `app/views`. Rails helpers keep their names and
use Jinja call syntax. This is the scaffold's `index.html.jinja`:

```jinja
<p style="color: green">{{ notice }}</p>

{{ content_for("title", "Posts") }}

<h1>Posts</h1>

<div id="posts">
  {% for post in posts %}
    {% include "posts/_post.html.jinja" %}
    <p>
      {{ link_to("Show this post", post_path(post)) }}
    </p>
  {% endfor %}
</div>

{{ link_to("New post", new_post_path()) }}
```

### Tests

`rrails test` runs `test/`. Each test gets its own database, loaded with the
YAML fixtures in `test/fixtures` and rolled back at the end:

```rust
#[test]
fn should_create_post() {
    let (mut t, post) = setup();
    assert_difference(|| Post::count().unwrap(), 1, || {
        t.post(&t.path("posts"), &[
            ("post[title]", post.title.clone()),
            ("post[body]", post.body.clone()),
            ("post[published]", post.published.to_string()),
        ]);
    });
    t.assert_redirected_to(&t.path_for("post", &Post::last().unwrap().unwrap()));
}
```

System tests drive headless Chrome. `rrails g system_test posts` creates
`test/system/posts_test.rs`, and `rrails test:system` runs it. A failing
system test saves a screenshot to `tmp/screenshots/`.

```rust
#[test]
fn creating_a_post() {
    let t = browser();
    t.visit(&t.path("posts"));
    t.click_on("New post");

    t.fill_in("Title", "Hello");
    t.click_on("Create Post");

    t.assert_text("Post was successfully created.");
}
```

### Databases

Apps use SQLite by default. For Postgres, pass `-d postgresql`, as in Rails:

```sh
rrails new blog -d postgresql
```

See [docs/databases.md](docs/databases.md) for `database.yml`,
`DATABASE_URL` and how tests run on Postgres.

## Rails → RRails

A few common mappings. The [full list](docs/rails-to-rrails.md) covers
associations, jobs, mail, testing and the CLI.

| Rails | RRails |
|---|---|
| `class Post < ApplicationRecord` | `#[rrails::model] struct Post` |
| `has_many :comments, dependent: :destroy` | `#[has_many(Comment, dependent = destroy)]` |
| `Post.where(title: "x").order(...)` | `Post::where_eq("title", "x").order("...").load()` |
| `resources :posts` | `r.resources::<PostsController>("posts")` |
| `params.expect(post: [:title])` | `c.params().expect("post", &["title"])` |
| `app/views/posts/index.html.erb` | `app/views/posts/index.html.jinja` |
| `CleanupJob.perform_later(post)` | `CleanupJob { post_id }.perform_later()?` |
| `bin/rails test` | `rrails test` |
| `bin/rails console` | `rrails console` |

## How RRails compares

**[Loco](https://loco.rs)** is also a Rails-inspired Rust framework. The
differences:

- Loco app code is async. RRails models and controllers are synchronous, like
  Rails.
- Loco uses SeaORM. RRails has its own Active Record layer.
- Loco has its own layout and names. RRails copies Rails as closely as Rust
  allows.
- Loco is older, with releases and a community. RRails is new.

## Contributing

Rails features RRails doesn't have yet (Active Storage, Action Cable, MySQL,
Kamal deploys and more) are tracked as [Rails parity issues][parity]. Pick one
up, or open an issue for anything else you miss.

See [CONTRIBUTING.md](CONTRIBUTING.md) for setup, running the tests and how
the code is laid out.

## Contributors

Thanks to everyone who has contributed to RRails. The [emoji key](https://allcontributors.org/docs/en/emoji-key) explains each contribution type.

<!-- ALL-CONTRIBUTORS-LIST:START - Do not remove or modify this section -->
<!-- prettier-ignore-start -->
<!-- markdownlint-disable -->
<table>
  <tbody>
    <tr>
      <td align="center" valign="top" width="14.28%"><a href="https://github.com/wesleygrimes"><img src="https://avatars.githubusercontent.com/u/324308?size=100" width="100px" height="100px" alt="Wes Grimes"/><br /><sub><b>Wes Grimes</b></sub></a><br /><a href="https://github.com/sethhorsley/rrails/commits?author=wesleygrimes" title="Code">💻</a> <a href="https://github.com/sethhorsley/rrails/commits?author=wesleygrimes" title="Documentation">📖</a> <a href="#maintenance-wesleygrimes" title="Maintenance">🚧</a></td>
      <td align="center" valign="top" width="14.28%"><a href="http://mattbriggs.net"><img src="https://avatars.githubusercontent.com/u/89260?v=4&size=100" width="100px" height="100px" alt="Matt Briggs"/><br /><sub><b>Matt Briggs</b></sub></a><br /><a href="https://github.com/sethhorsley/rrails/commits?author=mbriggs" title="Code">💻</a></td>
    </tr>
  </tbody>
</table>

<!-- markdownlint-restore -->
<!-- prettier-ignore-end -->

<!-- ALL-CONTRIBUTORS-LIST:END -->

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or
[MIT license](LICENSE-MIT) at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted
for inclusion in RRails by you, as defined in the Apache-2.0 license, shall be
dual licensed as above, without any additional terms or conditions.
