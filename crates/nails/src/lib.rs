//! Nails: the Rails 8.1 conventions, in Rust.
//!
//! | Rails                        | Nails                                   |
//! |------------------------------|-----------------------------------------|
//! | `ApplicationRecord`          | `#[derive(Model)]` + [`Model`]          |
//! | `ActionController::Base`     | [`Controller`] + [`Ctx`]                |
//! | `config/routes.rb`           | `config/routes.rs` drawing [`Routes`]   |
//! | ERB views                    | `app/views/**/*.html.jinja`             |
//! | `ActiveRecord::Migration`    | `db/migrate/*.rs` using [`migration`]   |
//! | `bin/rails`                  | the `nails` CLI + [`Application::run`]  |

pub mod app;
pub mod controller;
pub mod error;
pub mod jobs;
pub mod mailer;
pub mod migration;
pub mod params;
pub mod record;
pub mod routing;
pub mod session;
pub mod view;

pub use app::Application;
pub use controller::{Controller, Ctx, Request, Response};
pub use error::{Error, Result};
pub use jobs::{Job, Jobs};
pub use mailer::Mail;
pub use migration::Migration;
pub use minijinja::context;
pub use nails_macros::Model;
pub use params::Params;
pub use record::{Callbacks, Errors, Model, Relation, ToParam, Validations, transaction};
pub use routing::Routes;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Timestamps are stored as UTC `datetime(6)` columns.
pub type DateTime = chrono::NaiveDateTime;
pub type Date = chrono::NaiveDate;

/// `Time.current`, truncated to microseconds like Rails stores it.
pub fn now() -> DateTime {
    use chrono::{DurationRound, TimeDelta};
    let now = chrono::Utc::now().naive_utc();
    now.duration_trunc(TimeDelta::microseconds(1)).unwrap_or(now)
}

/// Writes one line to the development log (stdout).
pub fn log(line: impl AsRef<str>) {
    use std::io::Write;
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{}", line.as_ref());
}

/// `Rails::HealthController#show`, mounted at `/up` by the app template.
pub mod health {
    use crate::{Ctx, Response, Result};

    pub fn show(_c: &mut Ctx) -> Result<Response> {
        Ok(Response::html(200, "<!DOCTYPE html><html><body style=\"background-color: green\"></body></html>"))
    }
}

/// Everything a controller or model file needs: `use nails::prelude::*;`
pub mod prelude {
    pub use crate::{
        Callbacks, Controller, Ctx, Date, DateTime, Error, Errors, Job, Mail, Model, Params, Relation, Response, Result, Routes, ToParam,
        Validations, context, transaction,
    };
}

#[doc(hidden)]
pub mod __private {
    pub use rusqlite;
    pub use serde_json;
    pub use serde;
}
