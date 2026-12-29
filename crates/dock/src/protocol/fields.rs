//! Reading a message's fields, each error naming the field's path. Every
//! field is required (a nullable one must be there, as `null`); fields this
//! end does not know are ignored.
use serde_json::{Map, Value};

use super::error::DecodeError;

type Result<T> = std::result::Result<T, DecodeError>;

/// A value and where it is in the message.
#[derive(Clone, Debug)]
pub(crate) struct At<'a> {
    pub value: &'a Value,
    pub path: String,
}

/// An object in the message, with its path (empty for the message itself).
#[derive(Debug)]
pub(crate) struct Obj<'a> {
    map: &'a Map<String, Value>,
    path: String,
}

/// A number either end can read as an integer in `min..=max`. JSON has one
/// kind of number, so `3.0` is 3 here as it is in JavaScript.
fn integer(v: &Value, min: u32, max: u32) -> Option<u32> {
    let n = v.as_f64()?;
    let ok = n.fract() == 0.0 && n >= f64::from(min) && n <= f64::from(max);
    // In range and whole, so the cast is exact.
    ok.then_some(n as u32)
}

impl<'a> At<'a> {
    pub fn obj(self) -> Result<Obj<'a>> {
        match self.value {
            Value::Object(map) => Ok(Obj {
                map,
                path: self.path,
            }),
            _ => Err(DecodeError::field(self.path, "expected an object")),
        }
    }

    pub fn str(self) -> Result<String> {
        match self.value {
            Value::String(s) => Ok(s.clone()),
            _ => Err(DecodeError::field(self.path, "expected a string")),
        }
    }

    /// A string that is not empty.
    pub fn key(self) -> Result<String> {
        match self.value {
            Value::String(s) if !s.is_empty() => Ok(s.clone()),
            _ => Err(DecodeError::field(
                self.path,
                "expected a string that is not empty",
            )),
        }
    }

    /// A finite number, at least `min`; `open` excludes `min` itself.
    pub fn number(self, min: f64, open: bool) -> Result<f64> {
        let n = self.value.as_f64().filter(|n| n.is_finite());
        match n {
            Some(n) if n > min || (!open && n == min) => Ok(n),
            _ => {
                let bound = if open { "more than" } else { "at least" };
                Err(DecodeError::field(
                    self.path,
                    format!("expected a number {bound} {min}"),
                ))
            }
        }
    }

    pub fn uint(self, min: u32, max: u32) -> Result<u32> {
        integer(self.value, min, max).ok_or_else(|| {
            DecodeError::field(
                self.path,
                format!("expected an integer from {min} to {max}"),
            )
        })
    }
}

impl<'a> Obj<'a> {
    pub fn top(map: &'a Map<String, Value>) -> Obj<'a> {
        Obj {
            map,
            path: String::new(),
        }
    }

    /// The path of this object's field `key`.
    pub fn at(&self, key: &str) -> String {
        if self.path.is_empty() {
            key.to_string()
        } else {
            format!("{}.{key}", self.path)
        }
    }

    /// Calls `read` with the field, or fails if it is missing.
    fn with<T>(&self, key: &str, read: impl FnOnce(At<'a>) -> Result<T>) -> Result<T> {
        let path = self.at(key);
        match self.map.get(key) {
            Some(value) => read(At { value, path }),
            None => Err(DecodeError::field(path, "missing")),
        }
    }

    /// `null` is `None`; anything else goes to `read`.
    pub fn nullable<T>(
        &self,
        key: &str,
        read: impl FnOnce(At<'a>) -> Result<T>,
    ) -> Result<Option<T>> {
        self.with(key, |at| {
            if at.value.is_null() {
                Ok(None)
            } else {
                read(at).map(Some)
            }
        })
    }

    pub fn str(&self, key: &str) -> Result<String> {
        self.with(key, At::str)
    }

    /// A tile's or a stack's key: a string that is not empty.
    pub fn key(&self, key: &str) -> Result<String> {
        self.with(key, At::key)
    }

    pub fn nullable_key(&self, key: &str) -> Result<Option<String>> {
        self.nullable(key, At::key)
    }

    pub fn nullable_str(&self, key: &str) -> Result<Option<String>> {
        self.nullable(key, At::str)
    }

    pub fn bool(&self, key: &str) -> Result<bool> {
        self.with(key, |at| {
            at.value
                .as_bool()
                .ok_or_else(|| DecodeError::field(at.path, "expected a boolean"))
        })
    }

    pub fn number(&self, key: &str, min: f64, open: bool) -> Result<f64> {
        self.with(key, |at| at.number(min, open))
    }

    pub fn uint(&self, key: &str, min: u32, max: u32) -> Result<u32> {
        self.with(key, |at| at.uint(min, max))
    }

    pub fn nullable_uint(&self, key: &str, min: u32, max: u32) -> Result<Option<u32>> {
        self.nullable(key, |at| at.uint(min, max))
    }

    /// One of `table`'s names.
    pub fn choice<T: Copy>(&self, key: &str, table: &[(&str, T)]) -> Result<T> {
        self.with(key, |at| {
            let found = at
                .value
                .as_str()
                .and_then(|s| table.iter().find(|(name, _)| *name == s));
            found.map(|&(_, v)| v).ok_or_else(|| {
                let names: Vec<&str> = table.iter().map(|(name, _)| *name).collect();
                DecodeError::field(at.path, format!("expected one of: {}", names.join(", ")))
            })
        })
    }

    pub fn obj(&self, key: &str) -> Result<Obj<'a>> {
        self.with(key, At::obj)
    }

    /// An object passed on as it is (a menu command, which only the host
    /// reads), with a string `kind`.
    pub fn command(&self, key: &str) -> Result<Map<String, Value>> {
        self.with(key, |at| match at.value {
            Value::Object(map) if map.get("kind").is_some_and(Value::is_string) => Ok(map.clone()),
            _ => Err(DecodeError::field(
                at.path,
                "expected an object with a string kind",
            )),
        })
    }

    /// An array, each element read by `read` at its own path (`key[i]`).
    pub fn list<T>(&self, key: &str, mut read: impl FnMut(At<'a>) -> Result<T>) -> Result<Vec<T>> {
        self.with(key, |at| {
            let Value::Array(items) = at.value else {
                return Err(DecodeError::field(at.path, "expected an array"));
            };
            items
                .iter()
                .enumerate()
                .map(|(i, value)| {
                    read(At {
                        value,
                        path: format!("{}[{i}]", at.path),
                    })
                })
                .collect()
        })
    }
}
