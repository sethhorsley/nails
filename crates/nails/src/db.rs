//! The database layer under ActiveRecord: Nails' own value, row and
//! connection types, so models, queries and app code don't depend on a
//! particular database driver.
//!
//! SQL is written with `?` placeholders. Each backend turns [`Value`]s into
//! its own parameter types and its rows back into [`Row`]s.

use std::rc::Rc;

use chrono::{NaiveDate, NaiveDateTime};

use crate::error::{Error, Result};

/// One SQL value. Timestamps and booleans keep their type here, so a backend
/// with strict types can bind them as such.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Null,
    Integer(i64),
    Real(f64),
    Text(String),
    Blob(Vec<u8>),
    Bool(bool),
    DateTime(NaiveDateTime),
    Date(NaiveDate),
}

/// Anything that can be bound as a query parameter: `where_("id = ?", &[&id])`.
pub trait ToValue {
    fn to_value(&self) -> Value;
}

/// Anything a column can be read into: model fields, `query_row` results.
pub trait FromValue: Sized {
    fn from_value(value: &Value) -> std::result::Result<Self, String>;
}

impl ToValue for Value {
    fn to_value(&self) -> Value {
        self.clone()
    }
}

impl<T: ToValue + ?Sized> ToValue for &T {
    fn to_value(&self) -> Value {
        (**self).to_value()
    }
}

impl<T: ToValue> ToValue for Option<T> {
    fn to_value(&self) -> Value {
        self.as_ref().map_or(Value::Null, ToValue::to_value)
    }
}

macro_rules! integer_values {
    ($($t:ty),*) => {$(
        impl ToValue for $t {
            fn to_value(&self) -> Value {
                Value::Integer(*self as i64)
            }
        }
        impl FromValue for $t {
            fn from_value(value: &Value) -> std::result::Result<Self, String> {
                let n = match value {
                    Value::Integer(n) => *n,
                    Value::Bool(b) => *b as i64,
                    Value::Text(s) => s.trim().parse().map_err(|_| format!("invalid integer {s:?}"))?,
                    other => return Err(format!("expected an integer, got {other:?}")),
                };
                <$t>::try_from(n).map_err(|_| format!("{n} is out of range for {}", stringify!($t)))
            }
        }
    )*};
}
integer_values!(i64, i32, i16, i8, u32, u16, u8, usize, u64);

impl ToValue for f64 {
    fn to_value(&self) -> Value {
        Value::Real(*self)
    }
}

impl ToValue for f32 {
    fn to_value(&self) -> Value {
        Value::Real(*self as f64)
    }
}

impl FromValue for f64 {
    fn from_value(value: &Value) -> std::result::Result<Self, String> {
        match value {
            Value::Real(f) => Ok(*f),
            Value::Integer(n) => Ok(*n as f64),
            Value::Text(s) => s.trim().parse().map_err(|_| format!("invalid number {s:?}")),
            other => Err(format!("expected a number, got {other:?}")),
        }
    }
}

impl FromValue for f32 {
    fn from_value(value: &Value) -> std::result::Result<Self, String> {
        f64::from_value(value).map(|f| f as f32)
    }
}

impl ToValue for bool {
    fn to_value(&self) -> Value {
        Value::Bool(*self)
    }
}

impl FromValue for bool {
    fn from_value(value: &Value) -> std::result::Result<Self, String> {
        match value {
            Value::Bool(b) => Ok(*b),
            Value::Integer(n) => Ok(*n != 0),
            Value::Text(s) => match s.as_str() {
                "t" | "true" | "1" => Ok(true),
                "f" | "false" | "0" => Ok(false),
                _ => Err(format!("invalid boolean {s:?}")),
            },
            other => Err(format!("expected a boolean, got {other:?}")),
        }
    }
}

impl ToValue for str {
    fn to_value(&self) -> Value {
        Value::Text(self.to_string())
    }
}

impl ToValue for String {
    fn to_value(&self) -> Value {
        Value::Text(self.clone())
    }
}

impl FromValue for String {
    fn from_value(value: &Value) -> std::result::Result<Self, String> {
        match value {
            Value::Text(s) => Ok(s.clone()),
            // SQLite columns can hold any type; a number in a string column still reads.
            Value::Integer(n) => Ok(n.to_string()),
            Value::Real(f) => Ok(f.to_string()),
            Value::Bool(b) => Ok(b.to_string()),
            Value::DateTime(t) => Ok(format_datetime(t)),
            Value::Date(d) => Ok(d.format("%F").to_string()),
            other => Err(format!("expected text, got {other:?}")),
        }
    }
}

impl ToValue for [u8] {
    fn to_value(&self) -> Value {
        Value::Blob(self.to_vec())
    }
}

impl ToValue for Vec<u8> {
    fn to_value(&self) -> Value {
        Value::Blob(self.clone())
    }
}

impl FromValue for Vec<u8> {
    fn from_value(value: &Value) -> std::result::Result<Self, String> {
        match value {
            Value::Blob(b) => Ok(b.clone()),
            Value::Text(s) => Ok(s.clone().into_bytes()),
            other => Err(format!("expected binary data, got {other:?}")),
        }
    }
}

/// How timestamps are written as text (SQLite): what rusqlite used, so
/// existing databases and string comparisons keep working.
pub(crate) fn format_datetime(t: &NaiveDateTime) -> String {
    t.format("%F %T%.f").to_string()
}

impl ToValue for NaiveDateTime {
    fn to_value(&self) -> Value {
        Value::DateTime(*self)
    }
}

impl FromValue for NaiveDateTime {
    fn from_value(value: &Value) -> std::result::Result<Self, String> {
        match value {
            Value::DateTime(t) => Ok(*t),
            Value::Date(d) => Ok(d.and_hms_opt(0, 0, 0).expect("midnight")),
            Value::Text(s) => {
                let s = s.trim().trim_end_matches('Z');
                ["%F %T%.f", "%FT%T%.f", "%F %R", "%FT%R"]
                    .iter()
                    .find_map(|f| NaiveDateTime::parse_from_str(s, f).ok())
                    .ok_or_else(|| format!("invalid timestamp {s:?}"))
            }
            other => Err(format!("expected a timestamp, got {other:?}")),
        }
    }
}

impl ToValue for NaiveDate {
    fn to_value(&self) -> Value {
        Value::Date(*self)
    }
}

impl FromValue for NaiveDate {
    fn from_value(value: &Value) -> std::result::Result<Self, String> {
        match value {
            Value::Date(d) => Ok(*d),
            Value::DateTime(t) => Ok(t.date()),
            Value::Text(s) => NaiveDate::parse_from_str(s.trim().get(..10).unwrap_or(s), "%F").map_err(|_| format!("invalid date {s:?}")),
            other => Err(format!("expected a date, got {other:?}")),
        }
    }
}

impl FromValue for Value {
    fn from_value(value: &Value) -> std::result::Result<Self, String> {
        Ok(value.clone())
    }
}

impl<T: FromValue> FromValue for Option<T> {
    fn from_value(value: &Value) -> std::result::Result<Self, String> {
        match value {
            Value::Null => Ok(None),
            v => T::from_value(v).map(Some),
        }
    }
}

/// One result row. Columns are read by name (`row.get("title")`) or position.
#[derive(Clone, Debug)]
pub struct Row {
    columns: Rc<[String]>,
    values: Vec<Value>,
}

impl Row {
    pub fn get<T: FromValue>(&self, column: &str) -> Result<T> {
        let i = self
            .columns
            .iter()
            .position(|c| c == column)
            .ok_or_else(|| Error::Database(format!("no column named {column:?} in the result")))?;
        T::from_value(&self.values[i]).map_err(|e| Error::Database(format!("column {column:?}: {e}")))
    }

    pub fn get_index<T: FromValue>(&self, i: usize) -> Result<T> {
        let value = self.values.get(i).ok_or_else(|| Error::Database(format!("no column {i} in the result")))?;
        T::from_value(value).map_err(|e| Error::Database(format!("column {i}: {e}")))
    }

    pub fn columns(&self) -> &[String] {
        &self.columns
    }
}

/// One database connection. Each thread opens its own on first use (see
/// `record::with_connection`).
pub struct Connection {
    backend: Backend,
}

enum Backend {
    Sqlite(rusqlite::Connection),
}

fn sqlite_error(e: rusqlite::Error) -> Error {
    Error::Database(e.to_string())
}

fn to_sqlite(value: &Value) -> rusqlite::types::Value {
    use rusqlite::types::Value as S;
    match value {
        Value::Null => S::Null,
        Value::Integer(n) => S::Integer(*n),
        Value::Real(f) => S::Real(*f),
        Value::Text(s) => S::Text(s.clone()),
        Value::Blob(b) => S::Blob(b.clone()),
        Value::Bool(b) => S::Integer(*b as i64),
        Value::DateTime(t) => S::Text(format_datetime(t)),
        Value::Date(d) => S::Text(d.format("%F").to_string()),
    }
}

fn from_sqlite(value: rusqlite::types::ValueRef<'_>) -> Value {
    use rusqlite::types::ValueRef as S;
    match value {
        S::Null => Value::Null,
        S::Integer(n) => Value::Integer(n),
        S::Real(f) => Value::Real(f),
        S::Text(t) => Value::Text(String::from_utf8_lossy(t).into_owned()),
        S::Blob(b) => Value::Blob(b.to_vec()),
    }
}

impl Connection {
    /// Opens a SQLite database file, or `:memory:`.
    pub(crate) fn open_sqlite(path: &std::path::Path) -> Result<Self> {
        let conn = if path.as_os_str() == ":memory:" {
            let conn = rusqlite::Connection::open_in_memory().map_err(sqlite_error)?;
            conn.execute_batch("PRAGMA foreign_keys = ON;").map_err(sqlite_error)?;
            conn
        } else {
            let conn = rusqlite::Connection::open(path).map_err(sqlite_error)?;
            conn.execute_batch("PRAGMA journal_mode = WAL; PRAGMA foreign_keys = ON; PRAGMA busy_timeout = 5000;").map_err(sqlite_error)?;
            conn
        };
        Ok(Self { backend: Backend::Sqlite(conn) })
    }

    /// Runs one statement and returns the number of rows it changed.
    pub fn execute(&self, sql: &str, params: &[Value]) -> Result<usize> {
        match &self.backend {
            Backend::Sqlite(c) => {
                let mut stmt = c.prepare_cached(sql).map_err(sqlite_error)?;
                stmt.execute(rusqlite::params_from_iter(params.iter().map(to_sqlite))).map_err(sqlite_error)
            }
        }
    }

    /// Runs several `;`-separated statements without parameters.
    pub fn execute_batch(&self, sql: &str) -> Result<()> {
        match &self.backend {
            Backend::Sqlite(c) => c.execute_batch(sql).map_err(sqlite_error),
        }
    }

    /// Runs a query and returns every row.
    pub fn query(&self, sql: &str, params: &[Value]) -> Result<Vec<Row>> {
        match &self.backend {
            Backend::Sqlite(c) => {
                let mut stmt = c.prepare_cached(sql).map_err(sqlite_error)?;
                let columns: Rc<[String]> = stmt.column_names().map(|c| c.to_string()).collect();
                let width = columns.len();
                let mut rows = stmt.query(rusqlite::params_from_iter(params.iter().map(to_sqlite))).map_err(sqlite_error)?;
                let mut out = vec![];
                while let Some(row) = rows.next().map_err(sqlite_error)? {
                    let values = (0..width).map(|i| row.get_ref(i).map(from_sqlite)).collect::<rusqlite::Result<Vec<_>>>().map_err(sqlite_error)?;
                    out.push(Row { columns: columns.clone(), values });
                }
                Ok(out)
            }
        }
    }

    /// The first column of the first row, such as a `COUNT(*)`.
    pub fn query_row<T: FromValue>(&self, sql: &str, params: &[Value]) -> Result<T> {
        self.query(sql, params)?.first().ok_or_else(|| Error::Database(format!("query returned no rows: {sql}")))?.get_index(0)
    }

    pub fn table_exists(&self, table: &str) -> Result<bool> {
        match &self.backend {
            Backend::Sqlite(_) => self.query_row("SELECT COUNT(*) > 0 FROM sqlite_master WHERE type = 'table' AND name = ?", &[table.to_value()]),
        }
    }

    /// Every app table, without the database's own.
    pub fn tables(&self) -> Result<Vec<String>> {
        match &self.backend {
            Backend::Sqlite(_) => self
                .query("SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%' ORDER BY name", &[])?
                .iter()
                .map(|r| r.get_index(0))
                .collect(),
        }
    }

    /// A table's column names, in order.
    pub fn columns(&self, table: &str) -> Result<Vec<String>> {
        match &self.backend {
            Backend::Sqlite(_) => self.query(&format!("PRAGMA table_info(\"{table}\")"), &[])?.iter().map(|r| r.get("name")).collect(),
        }
    }

    /// Runs `f` with foreign key checks off, for loading fixtures in any
    /// order. Checks resume afterwards even if `f` fails.
    pub fn without_foreign_keys<T>(&self, f: impl FnOnce() -> Result<T>) -> Result<T> {
        match &self.backend {
            Backend::Sqlite(_) => {
                self.execute_batch("PRAGMA foreign_keys = OFF")?;
                let result = f();
                self.execute_batch("PRAGMA foreign_keys = ON")?;
                result
            }
        }
    }

    /// `CREATE TABLE` / `CREATE INDEX` statements for `db/schema.sql`.
    pub(crate) fn schema_statements(&self) -> Result<Vec<String>> {
        match &self.backend {
            Backend::Sqlite(_) => self
                .query("SELECT sql FROM sqlite_master WHERE sql IS NOT NULL AND name NOT LIKE 'sqlite_%' ORDER BY CASE type WHEN 'table' THEN 0 ELSE 1 END, name", &[])?
                .iter()
                .map(|r| r.get_index(0))
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_through_sqlite() {
        let c = Connection::open_sqlite(std::path::Path::new(":memory:")).unwrap();
        c.execute_batch("CREATE TABLE t (n integer, f float, s varchar, b boolean, at datetime(6), d date, bin blob, missing varchar)").unwrap();
        let at = NaiveDate::from_ymd_opt(2026, 12, 1).unwrap().and_hms_micro_opt(13, 4, 5, 123_456).unwrap();
        let d = at.date();
        let params = [7i64.to_value(), 1.5.to_value(), "hi".to_value(), true.to_value(), at.to_value(), d.to_value(), vec![1u8, 2].to_value(), None::<String>.to_value()];
        c.execute("INSERT INTO t VALUES (?, ?, ?, ?, ?, ?, ?, ?)", &params).unwrap();
        let row = &c.query("SELECT * FROM t", &[]).unwrap()[0];
        assert_eq!(row.get::<i64>("n").unwrap(), 7);
        assert_eq!(row.get::<f64>("f").unwrap(), 1.5);
        assert_eq!(row.get::<String>("s").unwrap(), "hi");
        assert!(row.get::<bool>("b").unwrap());
        assert_eq!(row.get::<NaiveDateTime>("at").unwrap(), at);
        assert_eq!(row.get::<NaiveDate>("d").unwrap(), d);
        assert_eq!(row.get::<Vec<u8>>("bin").unwrap(), [1, 2]);
        assert_eq!(row.get::<Option<String>>("missing").unwrap(), None);
        assert!(row.get::<i64>("nope").is_err());
        // Stored as rusqlite stored it, so old databases still compare correctly.
        assert_eq!(c.query_row::<String>("SELECT at FROM t", &[]).unwrap(), "2026-12-01 13:04:05.123456");
    }
}
