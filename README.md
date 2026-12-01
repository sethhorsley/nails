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
| `has_many :comments, dependent: :destroy` | `#[has_many(Comment, dependent = destroy)]` on the struct |
| `belongs_to :post`                     | `#[belongs_to(Post)] pub post_id: i64`             |
| `post.comments.create(params)`         | `post.comments().create(&params)?`                 |
| `before_save :set_slug`                | `#[nails(callbacks)]` + `impl Callbacks { fn before_save }` |
| `before_action :authenticate, only: [:edit]` | `fn before_action(c)` + `c.action_in(&["edit"])` |
| `ActiveRecord::Base.transaction { }`   | `nails::transaction(\|\| { ... })` (nests via savepoints) |
| `resources :posts`                     | `r.resources::<PostsController>("posts")`          |
| `root "posts#index"`                   | `r.root(PostsController::index)`                   |
| `redirect_to @post, notice: "..."`     | `c.flash("notice", "..."); c.redirect_to(c.path_for("post", &post))` |
| `render :new, status: :unprocessable_entity` | `c.render_status("new", 422, context! { post, errors })` |
| `respond_to { \|format\| format.json { } }` | `c.respond_to(\|c\| html..., \|c\| json...)`         |
| `index.json.jbuilder`                  | `index.json.jinja` (values auto JSON-encoded)      |
| `render json: @post.errors, status: 422` | `c.render_json(422, &errors.as_json())`          |
| `rails new --api`                      | `nails new --api` (no sessions, CSRF or views)     |
| `CleanupJob.perform_later(post)`       | `CleanupJob { post_id }.perform_later()?`          |
| `set(wait: 1.hour).perform_later`      | `.perform_later_in(Duration::from_secs(3600))`     |
| Solid Queue / `bin/jobs`               | `nails_jobs` SQLite table / `nails jobs` (in-server in development) |
| `UserMailer.with(user:).welcome.deliver_later` | `UserMailer::welcome(&user).deliver_later()?` |
| letter_opener / `ActionMailer::Base.deliveries` | `/nails/mails` in development / `nails::mailer::deliveries()` in test |
| `bin/rails test`                       | `nails test` (each test: own in-memory DB, rolled back) |
| `test/fixtures/posts.yml`, `posts(:one)` | same YAML, `fixture::<Post>("one")` (same ids as Rails) |
| `get posts_url; assert_response :success` | `t.get(&t.path("posts")); t.assert_response("success")` |
| `assert_difference("Post.count") { }`  | `assert_difference(\|\| Post::count().unwrap(), 1, \|\| { ... })` |
| `assert_enqueued_jobs`, `assert_emails` | same names, plus `perform_enqueued_jobs()`        |
| `bin/rails server` (code reloading)    | `nails server`: rebuilds and restarts on `.rs` changes; compile errors show in the browser |
| `bin/rails runner "Post.count"`        | `nails runner 'Post::count()?'`                    |
| `bin/rails generate script backfill`   | `nails g script backfill` → `nails runner script/backfill.rs` |
| `bin/rails console`                    | `nails console` (one expression per line, no saved variables) |
| `bin/rails dbconsole`                  | `nails dbconsole` (sqlite3)                        |
| `app/views/posts/index.html.erb`       | `app/views/posts/index.html.jinja`                 |
| `<%= yield %>` / `content_for :title`  | `{{ yield }}` / `{{ content_for("title", "...") }}` |
| `link_to`, `button_to`, `form_with`    | same names, Jinja call syntax                      |
| `bin/rails db:migrate`, `routes`, `s`  | `nails db:migrate`, `nails routes`, `nails s`      |

## Layout

- `crates/nails`: the framework (ActiveRecord, ActionController, ActionView, routing, migrations, sessions/CSRF/flash)
- `crates/nails-macros`: `#[derive(Model)]`
- `crates/nails-cli`: the `nails` command

## Not built yet

`has_one`, `has_many :through`, eager loading (`includes`), Action Cable,
Active Storage, encrypted credentials, a stateful console, Postgres/MySQL,
system tests (browser), `assert_select`, and Kamal deploys. Session cookies are signed, not encrypted.
