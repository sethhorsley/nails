//! `nails new APP_PATH`

use std::path::PathBuf;
use std::process::Command;

use crate::templates::app as t;
use crate::{create_file, framework_path};

pub fn run(args: &[String]) -> Result<(), String> {
    let Some(path) = args.iter().find(|a| !a.starts_with('-')) else {
        return Err("Usage: nails new APP_PATH".into());
    };
    let root = PathBuf::from(path);
    if root.join("Cargo.toml").exists() {
        return Err(format!(
            "Can't initialize a new Nails application within the directory of another, please change to a non-Nails directory first.\n({path} already has a Cargo.toml)"
        ));
    }
    let dir = root.file_name().and_then(|n| n.to_str()).ok_or("invalid app path")?;
    let name: String = dir.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '_' }).collect();
    let title = cruet::to_class_case(&name);
    let nails = framework_path();
    let api = args.iter().any(|a| a == "--api");

    let fill = |s: &str| {
        s.replace("__APP__", &name).replace("__TITLE__", &title).replace("__NAILS_PATH__", &nails.display().to_string()).replace("__VERSION__", crate::VERSION)
    };

    let files: &[(&str, &str)] = &[
        ("Cargo.toml", t::CARGO_TOML),
        ("README.md", t::README),
        (".gitignore", t::GITIGNORE),
        ("src/main.rs", t::MAIN_RS),
        ("src/lib.rs", t::LIB_RS),
        ("test/main.rs", t::TEST_MAIN),
        ("test/test_helper.rs", t::TEST_HELPER),
        ("test/models/mod.rs", t::TEST_MODELS_MOD),
        ("test/controllers/mod.rs", t::TEST_CONTROLLERS_MOD),
        ("test/fixtures/.keep", ""),
        ("app/mod.rs", t::APP_MOD),
        ("app/controllers/mod.rs", t::CONTROLLERS_MOD),
        ("app/models/mod.rs", t::MODELS_MOD),
        ("app/jobs/mod.rs", t::JOBS_MOD),
        ("app/mailers/mod.rs", t::MAILERS_MOD),
        ("app/views/layouts/mailer.html.jinja", t::MAILER_LAYOUT_HTML),
        ("app/views/layouts/mailer.text.jinja", t::MAILER_LAYOUT_TEXT),
        ("app/views/layouts/application.html.jinja", t::LAYOUT),
        ("config/routes.rs", t::ROUTES),
        ("db/migrate/mod.rs", t::MIGRATE_MOD),
        ("db/seeds.rs", t::SEEDS),
        ("public/assets/application.css", t::APPLICATION_CSS),
        ("public/assets/application.js", t::APPLICATION_JS),
        ("public/robots.txt", t::ROBOTS),
        ("storage/.keep", ""),
        ("tmp/.keep", ""),
        ("log/.keep", ""),
    ];
    // API apps skip the layout and front-end assets, like `rails new --api`.
    let html_only = ["app/views/layouts/application.html.jinja", "public/assets/application.css", "public/assets/application.js"];
    for (rel, contents) in files {
        if api && html_only.contains(rel) {
            continue;
        }
        let contents = if api && *rel == "src/lib.rs" {
            contents.replace("        .seeds(seeds::run)\n", "        .seeds(seeds::run)\n        .api_only()\n")
        } else {
            contents.to_string()
        };
        create_file(&root, rel, &fill(&contents))?;
    }
    for (code, message) in [
        ("400", "The server cannot process the request due to a client error."),
        ("404", "The page you were looking for doesn't exist."),
        ("422", "The change you wanted was rejected."),
        ("500", "We're sorry, but something went wrong."),
    ] {
        let page = fill(t::ERROR_PAGE).replace("__CODE__", code).replace("__MESSAGE__", message);
        create_file(&root, &format!("public/{code}.html"), &page)?;
    }

    crate::credentials::init(&root, None)?;

    if !root.join(".git").exists() {
        let ok = Command::new("git").args(["init", "-q"]).current_dir(&root).status().is_ok_and(|s| s.success());
        if ok {
            println!("         \x1b[1;32mrun\x1b[0m  git init from \".\"");
        }
    }
    println!("\nDone! Next:\n\n  cd {path}\n  nails generate scaffold Post title:string body:text\n  nails db:migrate\n  nails server\n");
    Ok(())
}
