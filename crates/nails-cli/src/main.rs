//! The `nails` command: `nails new`, `nails generate`, and everything else
//! forwarded to the app binary (`cargo run -- <command>`), like `bin/rails`.

mod credentials;
mod dev;
mod generate;
mod new;
mod runner;
mod templates;

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio, exit};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

const USAGE: &str = "Usage:
  nails new APP_PATH [--api] [-d DATABASE]   Create a new Nails application
  nails setup                                Compile the framework once, so `nails new` is quick

Inside an application:
  nails generate GENERATOR [args] (g)        scaffold, model, controller, migration, job, mailer
  nails server [-p PORT] [-b IP]   (s)       Start the server (rebuilds on change in development;
                                             --no-reload to skip)
  nails console                    (c)       Evaluate Rust expressions against the app
  nails runner 'CODE' | script/X.rs  (r)     Run code or a script with the app booted
  nails dbconsole                  (db)      Open psql or sqlite3 on the database
  nails credentials:edit [-e ENV]            Edit encrypted credentials in $EDITOR
  nails credentials:show [-e ENV]            Print the decrypted credentials
  nails db:migrate                           Run pending migrations
  nails db:rollback [STEP=n]                 Revert the last migration(s)
  nails db:migrate:status                    Show migration status
  nails db:create | db:drop [--build]        Create or drop the database (--build: via the compiled app)
  nails db:seed | db:prepare                 Seed or set up the database
  nails routes                               List all routes
  nails jobs                                 Run a background job worker
  nails jobs:status | jobs:work_off          Show queue counts / run due jobs once
  nails jobs:clear                           Delete finished jobs older than a day
  nails test                                 Run the test suite (except system tests)
  nails test:system                          Run the system tests in test/system (headless Chrome)
  nails version (-v)                         Show the Nails version";

fn main() {
    // Every app builds into one shared directory, like Ruby's shared gem
    // directory, so the framework's dependencies compile once per machine.
    if std::env::var_os("CARGO_TARGET_DIR").is_none()
        && let Some(cache) = cache_dir()
    {
        // SAFETY: nothing else is running yet to read the environment.
        unsafe { std::env::set_var("CARGO_TARGET_DIR", cache.join(VERSION).join("target")) };
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(command) = args.first() else {
        println!("{USAGE}");
        return;
    };
    let rest = &args[1..];
    let result = match command.as_str() {
        "new" => new::run(rest),
        "setup" => setup(),
        "generate" | "g" => app_root().and_then(|root| generate::run(&root, rest)),
        "version" | "-v" | "--version" => {
            println!("Nails {VERSION}");
            Ok(())
        }
        "help" | "-h" | "--help" => {
            println!("{USAGE}");
            Ok(())
        }
        "test" | "t" => app_root().map(|root| cargo(&root, &["test", "--test", "test"], rest)),
        "test:system" => app_root().and_then(|root| {
            if !root.join("test/system/main.rs").exists() {
                return Err("No system tests yet. Create one with `nails g system_test NAME`.".into());
            }
            cargo(&root, &["test", "--test", "system"], rest);
            Ok(())
        }),
        "server" | "s" => app_root().and_then(|root| {
            let production = std::env::var("NAILS_ENV").is_ok_and(|e| e != "development");
            if production || rest.iter().any(|a| a == "--no-reload") {
                let args: Vec<String> = args.iter().filter(|a| *a != "--no-reload").cloned().collect();
                cargo(&root, &["run", "--quiet", "--"], &args);
            }
            dev::server(&root, &args)
        }),
        "credentials:edit" => app_root().and_then(|root| credentials::edit(&root, rest)),
        "credentials:show" => app_root().and_then(|root| credentials::show(&root, rest)),
        "console" | "c" => app_root().and_then(|root| runner::console(&root)),
        "runner" | "r" => app_root().and_then(|root| runner::runner(&root, rest)),
        "dbconsole" | "db" => app_root().and_then(|root| runner::dbconsole(&root)),
        "db:create" | "db:drop" => app_root().and_then(|root| db_create_or_drop(&root, &args)),
        "routes" | "jobs" => app_root().map(|root| cargo(&root, &["run", "--quiet", "--"], &args)),
        c if c.starts_with("db:") || c.starts_with("jobs:") => app_root().map(|root| cargo(&root, &["run", "--quiet", "--"], &args)),
        other => Err(format!("Unrecognized command \"{other}\"\n\n{USAGE}")),
    };
    if let Err(e) = result {
        eprintln!("{e}");
        exit(1);
    }
}

/// Walks up from the current directory to the app root (has `config/routes.rs`).
fn app_root() -> Result<PathBuf, String> {
    let mut dir = std::env::current_dir().map_err(|e| e.to_string())?;
    loop {
        if dir.join("config/routes.rs").exists() && dir.join("Cargo.toml").exists() {
            return Ok(dir);
        }
        if !dir.pop() {
            return Err("Not inside a Nails application. Run `nails new APP_PATH` to create one.".into());
        }
    }
}

/// `db:create` / `db:drop` need no app code, so this binary runs them itself
/// instead of compiling the app. `--build` runs them in the app instead, as do
/// Postgres apps (this binary is built without the `postgres` feature).
fn db_create_or_drop(root: &Path, args: &[String]) -> Result<(), String> {
    let env = std::env::var("NAILS_ENV").unwrap_or_else(|_| "development".into());
    let postgres = nails::app::databases(root, &env).map_err(|e| e.to_string())?.iter().any(|db| matches!(db, nails::db::Config::Postgres(_)));
    if postgres || args.iter().any(|a| a == "--build") {
        let args: Vec<String> = args.iter().filter(|a| *a != "--build").cloned().collect();
        cargo(root, &["run", "--quiet", "--"], &args);
    }
    let result = if args[0] == "db:create" { nails::app::create_databases(root, &env) } else { nails::app::drop_databases(root, &env) };
    result.map_err(|e| format!("nails aborted!\n{}: {e}", e.class_name()))
}

/// `nails setup`: builds an empty app into the shared build directory, so
/// the framework and its dependencies are compiled before the first `nails new`.
/// Run after installing or upgrading nails.
fn setup() -> Result<(), String> {
    let dir = std::env::temp_dir().join("nails_setup");
    let _ = std::fs::remove_dir_all(&dir);
    println!("Compiling the framework into {}", std::env::var("CARGO_TARGET_DIR").unwrap_or_default());
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    // Only cargo's progress (stderr) shows; the generated files don't matter.
    let built = Command::new(exe).arg("new").arg(&dir).stdout(Stdio::null()).status().is_ok_and(|s| s.success());
    let _ = std::fs::remove_dir_all(&dir);
    if built { Ok(()) } else { Err("nails setup failed".into()) }
}

/// Runs cargo in the app and exits with its status.
fn cargo(root: &Path, cargo_args: &[&str], app_args: &[String]) {
    let status = Command::new("cargo").args(cargo_args).args(app_args).current_dir(root).status().unwrap_or_else(|e| {
        eprintln!("Could not run cargo: {e}");
        exit(1)
    });
    exit(status.code().unwrap_or(1));
}

/// The app's crate name, from Cargo.toml.
pub fn package_name(root: &Path) -> Result<String, String> {
    let cargo = std::fs::read_to_string(root.join("Cargo.toml")).map_err(|e| e.to_string())?;
    cargo.lines().find_map(|l| l.strip_prefix("name = ").map(|v| v.trim_matches('"').replace('-', "_"))).ok_or_else(|| "Cargo.toml has no package name".into())
}

/// Where the `nails` crate lives, for the generated app's Cargo.toml.
pub fn framework_path() -> PathBuf {
    std::env::var("NAILS_PATH")
        .map(PathBuf::from)
        .unwrap_or_else(|_| Path::new(env!("CARGO_MANIFEST_DIR")).join("../nails").canonicalize().expect("nails crate path"))
}

/// `~/.cache/nails` (or `$XDG_CACHE_HOME/nails`): one build directory per
/// nails version.
pub fn cache_dir() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))?;
    Some(base.join("nails"))
}

/// Where cargo puts the app's build: the shared directory, or `target/`.
pub fn target_dir(root: &Path) -> PathBuf {
    root.join(std::env::var_os("CARGO_TARGET_DIR").unwrap_or_else(|| "target".into()))
}

/// Writes a file, printing Rails' `create` line. Never overwrites.
pub fn create_file(root: &Path, rel: &str, contents: &str) -> Result<(), String> {
    let path = root.join(rel);
    if path.exists() {
        println!("      \x1b[1;34midentical\x1b[0m  {rel}");
        return Ok(());
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    std::fs::write(&path, contents).map_err(|e| format!("{rel}: {e}"))?;
    println!("      \x1b[1;32mcreate\x1b[0m  {rel}");
    Ok(())
}

/// Appends a line to a file unless it is already there.
pub fn append_line(root: &Path, rel: &str, line: &str) -> Result<(), String> {
    let path = root.join(rel);
    let current = std::fs::read_to_string(&path).unwrap_or_default();
    if current.lines().any(|l| l.trim() == line.trim()) {
        return Ok(());
    }
    let sep = if current.is_empty() || current.ends_with('\n') { "" } else { "\n" };
    std::fs::write(&path, format!("{current}{sep}{line}\n")).map_err(|e| format!("{rel}: {e}"))
}
