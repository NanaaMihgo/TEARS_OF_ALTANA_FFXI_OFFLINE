//! Shared authority boundary regressions for the selected-world integration.
use super::*;
use crate::puppetmaster_trial_travel::Action;

#[test]
fn puppetmaster_trial_travel_wire_intent_rejects_invalid_tags_and_unused_payload() {
    for action in [
        Action::AdoptRuntime,
        Action::Invite,
        Action::Enter,
        Action::Exit,
        Action::Report,
    ] {
        let command = Command::PuppetmasterTrialTravel(action);
        let request = Request {
            sequence: 42,
            command,
        };
        let bytes = request.encode().unwrap();
        assert_eq!(Request::decode(&bytes).unwrap().command, command);
        for tag in [0, 6, 255] {
            let mut invalid = request.encode().unwrap();
            invalid[20] = tag;
            assert!(Request::decode(&invalid).is_err());
        }
        let mut padded = request.encode().unwrap();
        padded[21] = 1;
        assert!(Request::decode(&padded).is_err());
    }
}

#[test]
fn puppetmaster_trial_travel_ordinary_escape_guards_preserve_real_resources_and_attempt() {
    let mut host = puppetmaster_trial_runtime_actions::fixture();
    let before = host.checkpoint();
    for command in [
        Command::Respawn,
        Command::UseInstantWarp,
        Command::BoardKazhamAirship,
        Command::MaatTransport,
        Command::UseStarsCircle,
        Command::EnterBattlefield,
    ] {
        assert!(!host
            .request(Request {
                sequence: host.next_sequence(),
                command
            })
            .unwrap());
        assert_eq!(host.checkpoint(), before);
    }
    assert!(host.recovered_checkpoint().is_err());
    assert!(host.paid_warp_checkpoint(1).is_err());
    assert!(host
        .spell_travel_checkpoint(crate::spellbook::Spell::Warp)
        .is_err());
    assert!(host.pet_departure_checkpoint().is_err());
    assert!(crate::spell_travel::blocker(&host.state, crate::spellbook::Spell::Warp).is_some());
    assert!(host.state.instant_warp_blocker().is_some());
    assert_eq!(host.checkpoint(), before);

    // The old generic Respawn command could heal before the host discovered
    // that this was an active slot. Prove it cannot mutate a real lost attempt.
    host.state.health.hp = 0;
    let round = host.state.practice.as_mut().unwrap();
    round.player_hp = 0;
    round.finish(crate::practice::Outcome::Lost);
    puppetmaster_trial_runtime_actions::finish_outcome(&mut host.state).unwrap();
    let defeated = host.checkpoint();
    assert!(!host
        .request(Request {
            sequence: host.next_sequence(),
            command: Command::Respawn
        })
        .unwrap());
    assert_eq!(host.checkpoint(), defeated);
    assert_eq!(host.state.health.hp, 0);
    assert!(host.recovered_checkpoint().is_err());
}
