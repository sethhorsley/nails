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
| `has_one :profile, dependent: :destroy` | `#[has_one(Profile, dependent = destroy)]` → `profile()`, `create_profile` |
| `has_many :tags, through: :taggings`   | `#[has_many(Tag, through = Tagging)]` → `post.tags()` |
| `belongs_to :commentable, polymorphic: true` | `#[belongs_to(polymorphic)] commentable_id` + `commentable_type: String` → `comment.commentable::<Post>()?` (`None` for another type), `set_commentable(&post)` |
| `has_many :comments, as: :commentable` | `#[has_many(Comment, as = commentable)]` (also `has_one`, `dependent = destroy`, `includes`) |
| `g model Comment commentable:references{polymorphic}` | same; `t.references_polymorphic("commentable")` in the migration |
| fixtures: `commentable: one (Post)`    | same                                               |
| `post.comments << comment`, `post.comment_ids` | `post.add_comment(&mut comment)?`, `post.comment_ids()?` |
| `post.tags << tag`, `post.tags.delete(tag)` | `post.add_tag(&mut tag)?`, `post.remove_tag(&tag)?` (join records only) |
| `post.tag_ids = [1, 2]`                | `post.set_tag_ids(&[1, 2])?` (in a transaction)    |
| `ActiveRecord::Base.connection.select_all(sql)` | `with_connection(\|c\| c.query(sql, &[id.to_value()]))` (`nails::db`) |
| `Post.where(...).ids`, `delete_all`, `destroy_all` | same names on `Relation`               |
| `Post.includes(:comments, :user)`      | `Post::query().includes(Post::COMMENTS).includes(Post::USER).load_included()?` |
| `post.comments` (preloaded)            | `post.many(Post::COMMENTS)`; `{{ post.comments }}` in templates |
| `Post.where(id: [1, 2])`, `joins(...)` | `.where_in("id", &[1, 2])`, `.joins("INNER JOIN ...")` |
| `assert_queries_count(2) { }`          | `assert_queries_count(2, \|\| { ... })`             |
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
| `assert_select "h1", "Posts"`, `count: 2` | `t.assert_select_text("h1", "Posts")`, `t.assert_select_count("li", 2)` |
| `bin/rails test:system`                | `nails test:system` (headless Chrome; fixtures reloaded per test, one test at a time) |
| `bin/rails g system_test posts`        | `nails g system_test posts` (the first adds test/system and the `system-tests` feature) |
| `visit posts_url; click_on "New post"` | `t.visit(&t.path("posts")); t.click_on("New post")` |
| `fill_in "Title", with: "Hi"`, `check`, `select` | `t.fill_in("Title", "Hi")`, `t.check(..)`, `t.select(option, from)` |
| `assert_text`, `assert_selector`, `assert_current_path` | same names, retried for 5s; a failure saves `tmp/screenshots/*.png` |
| `assert_difference("Post.count") { }`  | `assert_difference(\|\| Post::count().unwrap(), 1, \|\| { ... })` |
| `assert_enqueued_jobs`, `assert_emails` | same names, plus `perform_enqueued_jobs()`        |
| `bin/rails server` (code reloading)    | `nails server`: rebuilds and restarts on `.rs` changes; compile errors show in the browser |
| `bin/rails runner "Post.count"`        | `nails runner 'Post::count()?'`                    |
| `bin/rails generate script backfill`   | `nails g script backfill` → `nails runner script/backfill.rs` |
| `bin/rails console`                    | `nails console` (one expression per line, no saved variables) |
| `bin/rails dbconsole`                  | `nails dbconsole` (sqlite3)                        |
| `config/credentials.yml.enc` + `master.key` | same files (AES-128-GCM; YAML payload, not Rails-interchangeable) |
| `bin/rails credentials:edit -e production` | `nails credentials:edit -e production`         |
| `Rails.application.credentials.dig(:aws, :key)` | `nails::credentials().get("aws.key")`     |
| `cookies.signed[:user_id]`, `cookies.encrypted[:token]` | `c.cookies.signed("user_id")`, `c.cookies.encrypted("token")` |
| `app/views/posts/index.html.erb`       | `app/views/posts/index.html.jinja`                 |
| `<%= yield %>` / `content_for :title`  | `{{ yield }}` / `{{ content_for("title", "...") }}` |
| `link_to`, `button_to`, `form_with`    | same names, Jinja call syntax                      |
| `bin/rails db:migrate`, `routes`, `s`  | `nails db:migrate`, `nails routes`, `nails s`      |

## Layout

- `crates/nails`: the framework (ActiveRecord, ActionController, ActionView, routing, migrations, sessions/CSRF/flash)
- `crates/nails-macros`: `#[derive(Model)]`
- `crates/nails-cli`: the `nails` command

## Not built yet

`includes` on a polymorphic belongs_to,
removing a reference column (SQLite needs a table rebuild), Action Cable,
Active Storage, a stateful console, Postgres/MySQL,
and Kamal deploys.
