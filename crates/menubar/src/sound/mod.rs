//! The volume and the outputs there are to choose from.
pub mod pulse;

use crate::head::Head;
use crate::rows::{Act, Mark, Row, Source};
use crate::slider::Slider;
use crate::system;

/// Somewhere sound can come out.
#[derive(Clone, Debug, PartialEq)]
pub struct Output {
    pub label: String,
    /// The sound server's names for the device, and the socket on it.
    pub sink: String,
    pub port: Option<String>,
    /// In use now.
    pub now: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Sound {
    /// 0 to 1. More than 1 is shown as 1.
    pub level: f32,
    pub muted: bool,
    pub outputs: Vec<Output>,
}

/// Something to change.
#[derive(Clone, Debug, PartialEq)]
pub enum Wish {
    /// Unmutes too.
    Level(f32),
    Mute(bool),
    Output { sink: String, port: Option<String> },
}

impl Sound {
    /// How many waves come out of the speaker on the bar; None if it is muted.
    pub fn waves(&self) -> Option<u8> {
        match self.level {
            _ if self.muted => None,
            l if l <= 0.0 => Some(0),
            l if l < 0.34 => Some(1),
            l if l < 0.67 => Some(2),
            _ => Some(3),
        }
    }

    /// Does `wish` here at once, ahead of the sound server's answer.
    pub fn foresee(&mut self, wish: &Wish) {
        match wish {
            Wish::Level(level) => (self.level, self.muted) = (*level, false),
            Wish::Mute(muted) => self.muted = *muted,
            Wish::Output { sink, port } => self.outputs.iter_mut().for_each(|o| o.now = o.sink == *sink && o.port == *port),
        }
    }

    pub fn menu(&self) -> Source {
        let mut rows = vec![Row::Separator];
        if !self.outputs.is_empty() {
            rows.push(Row::Info { label: "Output".into(), value: String::new() });
            rows.extend(self.outputs.iter().map(|o| Row::Item {
                label: o.label.clone(),
                keys: String::new(),
                mark: if o.now { Mark::Dot } else { Mark::None },
                act: Some(Act::Sound(Wish::Output { sink: o.sink.clone(), port: o.port.clone() })),
            }));
            rows.push(Row::Separator);
        }
        let act = Some(Act::System(system::Item::Sound));
        rows.push(Row::Item { label: "Sound Settings…".into(), keys: String::new(), mark: Mark::None, act });
        Source::Headed(Head::Volume(Slider { level: self.level.min(1.0), muted: self.muted }), rows)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn output(label: &str, now: bool) -> Output {
        Output { label: label.into(), sink: label.into(), port: None, now }
    }

    #[test]
    fn waves_grow_with_the_level() {
        let waves = |level, muted| Sound { level, muted, outputs: vec![] }.waves();
        assert_eq!([0.0, 0.01, 0.5, 0.67, 1.5].map(|l| waves(l, false)), [Some(0), Some(1), Some(2), Some(3), Some(3)]);
        assert_eq!(waves(0.5, true), None);
    }

    #[test]
    fn lists_the_outputs() {
        let s = Sound { level: 1.4, muted: false, outputs: vec![output("Speakers", true), output("HDMI", false)] };
        let Source::Headed(Head::Volume(slider), rows) = s.menu() else { panic!() };
        assert_eq!(slider.level, 1.0);
        assert_eq!(rows.iter().map(Row::label).collect::<Vec<_>>(), ["", "Output", "Speakers", "HDMI", "", "Sound Settings…"]);
        assert!(matches!((&rows[2], &rows[3]), (Row::Item { mark: Mark::Dot, .. }, Row::Item { mark: Mark::None, .. })));
    }

    #[test]
    fn foresees_what_was_wished_for() {
        let mut s = Sound { level: 0.2, muted: true, outputs: vec![output("a", true), output("b", false)] };
        s.foresee(&Wish::Level(0.6));
        assert_eq!((s.level, s.muted), (0.6, false));
        s.foresee(&Wish::Mute(true));
        assert!(s.muted);
        s.foresee(&Wish::Output { sink: "b".into(), port: None });
        assert_eq!((s.outputs[0].now, s.outputs[1].now), (false, true));
    }
}
