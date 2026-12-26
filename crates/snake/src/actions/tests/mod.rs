mod convention;
mod frame;
mod paths;
mod standard;
mod value;

use std::collections::HashMap;
use zbus::zvariant::{OwnedValue, Value};

use super::ActionTable;
use crate::gmenu::ActionDesc;

fn ov<'a>(v: impl Into<Value<'a>>) -> OwnedValue {
    OwnedValue::try_from(v.into()).unwrap()
}

/// A stateless action without a parameter.
fn plain(enabled: bool) -> ActionDesc {
    ActionDesc { enabled, param: String::new(), state: None }
}

fn stateful(param: &str, state: OwnedValue) -> ActionDesc {
    ActionDesc { enabled: true, param: param.into(), state: Some(state) }
}

fn table(actions: &[(&str, ActionDesc)]) -> ActionTable {
    ActionTable(actions.iter().map(|(n, d)| (n.to_string(), d.clone())).collect::<HashMap<_, _>>())
}

/// Every action an app exports, enabled and parameterless.
fn exported(names: &[&str]) -> ActionTable {
    table(&names.iter().map(|n| (*n, plain(true))).collect::<Vec<_>>())
}
