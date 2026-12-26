//! The diagnostics dump (F15).

use crate::daemon::{Daemon, Remapper};
use crate::rules::synthetic_id_with_phys;

impl<R: Remapper> Daemon<R> {
    /// The diagnostics dump (F15): context, state and every device.
    pub fn dump(&mut self) {
        log::info!("diagnostics: enabled {}", self.enabled);
        log::info!("diagnostics: context {}", self.engine.context_line());
        // Which keys are down is key data: only how many, unless tracing
        // (keys.md, Errors and edge cases: Trace logging).
        let down: Vec<&str> = self.engine.output_down().iter().map(|k| k.name()).collect();
        log::info!("diagnostics: {} output key(s) down", down.len());
        log::trace!("diagnostics: output keys down [{}]", down.join(", "));
        for r in &self.records {
            let kb = r
                .kbtype
                .as_ref()
                .map_or(String::new(), |(k, s)| format!(" type {} ({s});", k.name()));
            log::info!(
                "diagnostics: {} {:?}: {} {:?};{kb} id {}; {}",
                r.event,
                r.facts.name,
                r.classified.class.name(),
                r.state,
                synthetic_id_with_phys(&r.facts),
                r.classified.reason,
            );
        }
    }
}
