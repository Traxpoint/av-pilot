//! Gemeinsames für langlebige Sitzungen (Terminal, Telnet, VNC, RDP, Tunnel):
//! Wartezeiten im Leerlauf, begrenzte Warteschlangen zum Browser und das Ende
//! einer Sitzung, wenn die Anmeldung endet.

use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::state::AppState;

/// Warteschlange Terminal/Telnet → Browser: so viele Blöcke (je bis 16 KiB).
/// Ist sie voll, wartet der Lese-Thread – das Gerät wird gebremst, statt dass
/// der Speicher wächst.
pub const TERM_QUEUE: usize = 256;

/// Wartezeit, wenn gerade nichts zu tun ist: kurz, solange die Sitzung in den
/// letzten Sekunden aktiv war (flüssiges Tippen), danach länger – eine offene,
/// unbenutzte Sitzung weckt den Prozessor dann 40- statt 200-mal je Sekunde.
pub fn idle_wait(last_activity: Instant) -> Duration {
    if last_activity.elapsed() < Duration::from_secs(2) {
        Duration::from_millis(5)
    } else {
        Duration::from_millis(25)
    }
}

/// Kehrt zurück, sobald die Anmeldung zu `token` nicht mehr gilt (abgemeldet,
/// abgelaufen, durch Passwortwechsel beendet). Ohne Benutzerverwaltung nie.
pub async fn session_ended(state: Arc<AppState>, token: Option<String>) {
    let mut tick = tokio::time::interval(Duration::from_secs(5));
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        tick.tick().await;
        if !state.auth.session_alive(token.as_deref()) {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn idle_wait_grows_after_inactivity() {
        assert_eq!(idle_wait(Instant::now()), Duration::from_millis(5));
        let old = Instant::now() - Duration::from_secs(3);
        assert_eq!(idle_wait(old), Duration::from_millis(25));
    }
}
