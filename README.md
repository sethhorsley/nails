# Nails

Rails 8.1 conventions, in Rust. Same app layout, same generators, same REST
routes, same scaffold output. The API is Rails-shaped Rust: synchronous
controller and model code, no `.await`.

## Try it

    cargo install --path crates/nails-cli
    nails new blog && cd blog
    nails generate scaffold Post title:string body:text published:boolean
    nails db:migrate
    nails server        # http://localhost:3000/posts

## Rails → Nails

| Rails                                  | Nails                                              |
|----------------------------------------|----------------------------------------------------|
| `class Post < ApplicationRecord`       | `#[derive(Model)] struct Post`                     |
| `validates :title, presence: true`     | `errors.validates_presence_of("title", &self.title)` |
| `Post.find(params.expect(:id))`        | `Post::find(c.params().id()?)`                     |
| `params.expect(post: [:title])`        | `c.params().expect("post", &["title"])`            |
| `Post.where(title: "x").order(...)`    | `Post::where_eq("title", "x").order("...").load()` |
| `resources :posts`                     | `r.resources::<PostsController>("posts")`          |
| `root "posts#index"`                   | `r.root(PostsController::index)`                   |
| `redirect_to @post, notice: "..."`     | `c.flash("notice", "..."); c.redirect_to(c.path_for("post", &post))` |
| `render :new, status: :unprocessable_entity` | `c.render_status("new", 422, context! { post, errors })` |
| `app/views/posts/index.html.erb`       | `app/views/posts/index.html.jinja`                 |
| `<%= yield %>` / `content_for :title`  | `{{ yield }}` / `{{ content_for("title", "...") }}` |
| `link_to`, `button_to`, `form_with`    | same names, Jinja call syntax                      |
| `bin/rails db:migrate`, `routes`, `s`  | `nails db:migrate`, `nails routes`, `nails s`      |

## Layout

- `crates/nails`: the framework (ActiveRecord, ActionController, ActionView, routing, migrations, sessions/CSRF/flash)
- `crates/nails-macros`: `#[derive(Model)]`
- `crates/nails-cli`: the `nails` command

## Not built yet

Associations (`has_many`/`belongs_to` helpers), callbacks and `before_action`,
JSON/jbuilder responses, Action Mailer, Active Job / Solid Queue, Action Cable,
Active Storage, encrypted credentials, the console, code reloading, Postgres/MySQL,
system tests, and Kamal deploys. Session cookies are signed, not encrypted.
