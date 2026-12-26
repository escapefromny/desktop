//! `MenuTree` for the real bus. Reads only (GetRelationSet, the
//! Description property, GetActions); like `bus.rs`, nothing here can set a
//! property or switch accessibility on. It uses `bus.rs`'s `call`, so a
//! reply timeout is a `CallError::Timeout`, not a reconnect (A1-5).

use zbus::zvariant;

use super::{ActionEntry, MenuTree};
use crate::atspi::bus::classify;
use crate::atspi::{CallError, NodeRef, ZbusTree};

const ACCESSIBLE: &str = "org.a11y.atspi.Accessible";
const ACTION: &str = "org.a11y.atspi.Action";

impl MenuTree for ZbusTree {
    async fn relations(&self, node: &NodeRef) -> Result<Vec<(u32, Vec<NodeRef>)>, CallError> {
        let m = self
            .call(
                &node.bus_name,
                &node.path,
                ACCESSIBLE,
                "GetRelationSet",
                &(),
            )
            .await?;
        let set: Vec<(u32, Vec<(String, zvariant::OwnedObjectPath)>)> =
            m.body().deserialize().map_err(classify)?;
        Ok(set
            .into_iter()
            .map(|(kind, targets)| {
                let targets = targets
                    .into_iter()
                    .map(|(bus, path)| NodeRef::new(bus, path.as_str()))
                    .collect();
                (kind, targets)
            })
            .collect())
    }

    async fn description(&self, node: &NodeRef) -> Result<String, CallError> {
        let m = self
            .call(
                &node.bus_name,
                &node.path,
                "org.freedesktop.DBus.Properties",
                "Get",
                &(ACCESSIBLE, "Description"),
            )
            .await?;
        let v: zvariant::OwnedValue = m.body().deserialize().map_err(classify)?;
        String::try_from(v).map_err(|e| CallError::Other(format!("Description: {e}")))
    }

    async fn action_entries(&self, node: &NodeRef) -> Result<Vec<ActionEntry>, CallError> {
        let m = self
            .call(&node.bus_name, &node.path, ACTION, "GetActions", &())
            .await?;
        let list: Vec<(String, String, String)> = m.body().deserialize().map_err(classify)?;
        Ok(list
            .into_iter()
            .map(|(name, _desc, key_binding)| ActionEntry { name, key_binding })
            .collect())
    }
}
