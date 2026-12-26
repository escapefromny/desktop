use zbus::{zvariant, Connection};

use super::DbusmenuProxy;

/// Invoke a dbusmenu item action.
pub(crate) async fn activate_dbusmenu_item(conn: &Connection, sender: &str, object_path: &str, item_id: i32) {
    let proxy = match DbusmenuProxy::builder(conn)
        .destination(sender)
        .expect("valid destination")
        .path(object_path)
        .expect("valid path")
        .build()
        .await
    {
        Ok(p) => p,
        Err(e) => {
            eprintln!("  [dbusmenu] proxy failed: {}", e);
            return;
        }
    };

    let timestamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as u32)
        .unwrap_or(0);

    if let Err(e) = proxy
        .event(item_id, "clicked", zvariant::Value::I32(0), timestamp)
        .await
    {
        eprintln!("  [dbusmenu] Event({}) failed: {}", item_id, e);
    }
}
