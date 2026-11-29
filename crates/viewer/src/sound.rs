//! Snapshot-driven authored feedback; never infer or replay events from saved records.
use audio::cues::Cue;
use world_core::{authority::State, practice::Opponent};
#[derive(Clone, Copy)]
struct Seen {
    ticks: u64,
    hp: u16,
    wins: u32,
    enemy: Option<(Opponent, u16)>,
}
#[derive(Default)]
pub struct Observer {
    seen: Option<Seen>,
}
impl Observer {
    pub fn reset(&mut self) {
        self.seen = None;
    }
    pub fn observe(&mut self, state: &State, active: bool) -> Vec<Cue> {
        self.compare(
            Seen {
                ticks: state.clock.ticks(),
                hp: state.health.hp,
                wins: state.progression.wins,
                enemy: state.practice.map(|r| (r.opponent, r.enemy_hp)),
            },
            active,
        )
    }
    fn compare(&mut self, now: Seen, active: bool) -> Vec<Cue> {
        let prior = self.seen.replace(now);
        let Some(prior) = prior.filter(|p| active && now.ticks >= p.ticks) else {
            return Vec::new();
        };
        let mut cues = Vec::new();
        if now.hp == 0 && prior.hp > 0 {
            cues.push(Cue::Downed);
        } else if now.hp < prior.hp {
            cues.push(Cue::Hurt);
        } else if now.hp > prior.hp {
            cues.push(Cue::Heal);
        }
        if let (Some((before, hp)), Some((after, remaining))) = (prior.enemy, now.enemy) {
            if before == after && remaining < hp {
                cues.push(Cue::Strike);
            }
        }
        if now.wins > prior.wins {
            cues.push(Cue::Victory);
        }
        cues
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn changes_emit_once_and_entry_pause_load_reset_do_not_replay() {
        let mut o = Observer::default();
        let mut s = Seen {
            ticks: 100,
            hp: 100,
            wins: 0,
            enemy: Some((Opponent::Rival, 80)),
        };
        assert!(o.compare(s, true).is_empty());
        s.hp = 86;
        s.enemy = Some((Opponent::Rival, 55));
        s.ticks += 1;
        assert_eq!(o.compare(s, true), [Cue::Hurt, Cue::Strike]);
        assert!(o.compare(s, true).is_empty());
        s.hp = 100;
        assert_eq!(o.compare(s, true), [Cue::Heal]);
        s.wins = 1;
        s.enemy = Some((Opponent::Rival, 0));
        assert_eq!(o.compare(s, true), [Cue::Strike, Cue::Victory]);
        s.hp = 0;
        assert_eq!(o.compare(s, true), [Cue::Downed]);
        s.hp = 100;
        assert!(o.compare(s, false).is_empty());
        assert!(o.compare(s, true).is_empty());
        o.reset();
        s.hp = 0;
        assert!(o.compare(s, true).is_empty());
        s.ticks = 0;
        s.hp = 100;
        assert!(o.compare(s, true).is_empty());
    }
}
