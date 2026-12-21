//! Touch-to-screen times for DoD Q2, written to the log only in builds with the `touch-trace`
//! feature. `scripts/touch-latency.py` reads them.

use std::collections::BTreeMap;
use std::io::Write as _;
use std::time::Duration;

use rune::{App, FrameGate, FrameObservation, FrameStage, StageBoundary};

use crate::State;

/// Logs, for every frame that answered a touch, how long after the touch the screen showed it,
/// and where the frame's own time went. The times are the ones the display reports, from the
/// touch's own timestamp.
pub fn touches(app: App<State>) -> App<State> {
    let mut stages: BTreeMap<String, (Option<_>, Duration)> = BTreeMap::new();
    app.on_frame_observation_when(FrameGate::new(true), move |seen| {
        let line = match seen {
            FrameObservation::Stage(e) => {
                let starts = e.boundary() == StageBoundary::Begin;
                if starts && e.stage() == FrameStage::Redraw {
                    stages.clear();
                }
                let stage = stages.entry(format!("{:?}", e.stage())).or_default();
                if starts {
                    stage.0 = Some(e.at());
                } else if let Some(from) = stage.0.take() {
                    stage.1 += e.at().duration_since(from);
                }
                return;
            }
            FrameObservation::TouchEncoded(t) => {
                let took = stages.iter().filter(|(_, s)| s.1.as_micros() >= 300);
                let took: Vec<String> = took
                    .map(|(name, s)| format!("{name}={:.1?}", s.1))
                    .collect();
                format!("encoded {t:?} stages {}", took.join(" "))
            }
            FrameObservation::TouchPresented(t) => format!("presented {t:?}"),
            _ => return,
        };
        // Rune sends stderr to logcat. A line that can't be written is only a lost sample.
        writeln!(std::io::stderr(), "folio-touch {line}").ok();
    })
}
