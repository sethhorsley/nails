//! The `rrails` command: `rrails new`, `rrails generate`, and everything else
//! forwarded to the app binary (`cargo run -- <command>`), like `bin/rails`.

mod credentials;
mod dev;
mod generate;
mod new;
mod runner;
mod templates;

use std::path::{Path, PathBuf};
use std::process::{Command, exit};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

const USAGE: &str = "Usage:
  rrails new APP_PATH [--api] [-d DATABASE]   Create a new RRails application

Inside an application:
  rrails generate GENERATOR [args] (g)        scaffold, model, controller, migration, job, mailer
  rrails server [-p PORT] [-b IP]   (s)       Start the server (rebuilds on change in development;
                                             --no-reload to skip)
  rrails console                    (c)       Evaluate Rust expressions against the app
  rrails runner 'CODE' | script/X.rs  (r)     Run code or a script with the app booted
  rrails dbconsole                  (db)      Open psql or sqlite3 on the database
  rrails credentials:edit [-e ENV]            Edit encrypted credentials in $EDITOR
  rrails credentials:show [-e ENV]            Print the decrypted credentials
  rrails db:migrate                           Run pending migrations
  rrails db:rollback [STEP=n]                 Revert the last migration(s)
  rrails db:migrate:status                    Show migration status
  rrails db:seed | db:prepare | db:drop       Seed, set up, or drop the database
  rrails routes                               List all routes
  rrails jobs                                 Run a background job worker
  rrails jobs:status | jobs:work_off          Show queue counts / run due jobs once
  rrails jobs:clear                           Delete finished jobs older than a day
  rrails test                                 Run the test suite (except system tests)
  rrails test:system                          Run the system tests in test/system (headless Chrome)
  rrails version (-v)                         Show the RRails version";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(command) = args.first() else {
        println!("{USAGE}");
        return;
    };
    let rest = &args[1..];
    let result = match command.as_str() {
        "new" => new::run(rest),
        "generate" | "g" => app_root().and_then(|root| generate::run(&root, rest)),
        "version" | "-v" | "--version" => {
            println!("RRails {VERSION}");
            Ok(())
        }
        "help" | "-h" | "--help" => {
            println!("{USAGE}");
            Ok(())
        }
        "test" | "t" => app_root().map(|root| cargo(&root, &["test", "--test", "test"], rest)),
        "test:system" => app_root().and_then(|root| {
            if !root.join("test/system/main.rs").exists() {
                return Err("No system tests yet. Create one with `rrails g system_test NAME`.".into());
            }
            cargo(&root, &["test", "--test", "system"], rest);
            Ok(())
        }),
        "server" | "s" => app_root().and_then(|root| {
            let production = std::env::var("RRAILS_ENV").is_ok_and(|e| e != "development");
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
            return Err("Not inside a RRails application. Run `rrails new APP_PATH` to create one.".into());
        }
    }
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

/// Where the `rrails` crate lives, for the generated app's Cargo.toml.
pub fn framework_path() -> PathBuf {
    std::env::var("RRAILS_PATH")
        .map(PathBuf::from)
        .unwrap_or_else(|_| Path::new(env!("CARGO_MANIFEST_DIR")).join("../rrails").canonicalize().expect("rrails crate path"))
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
