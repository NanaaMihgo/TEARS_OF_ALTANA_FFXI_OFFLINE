//! Rise of the Zilart, every `mission_line` step, as authored stages driven
//! by the ordinary Interact command. Retail plays most of these as cutscenes
//! or quests; here each is an authored text stage: speaking to the stage's
//! speaker in its scene completes the current step (granting and consuming
//! its key items through `key_items`). Speakers and dialogue are authored
//! offline policy, not retail script.
//!
//! A step gated by a `battlefield` is spoken at that battlefield's entrance:
//! the first examine enters it (a timed `battlefield::Record` instance). The
//! Sacrificial Chamber, Chamber of Oracles and Celestial Nexus battlefields
//! are real fights: entering wakes their authored opponents in the zone and
//! only defeating every one of them in combat wins. The Stellar Fulcrum, Ark
//! Angels and Storms of Fate battlefields are real fights in their own
//! battlefield zones (`zilart_zones::ARENA_ZONES`, from `zilart-working-r8`):
//! entering at the entrance carries the player into the arena, where
//! Kam'lanaut, the five Ark Angels or Bahamut wait, and the host carries the
//! player back once the battlefield closes. Apocalypse Nigh stages no opponent
//! (its retail foe has no owned identity here, and its retail arena, Empyreal
//! Paradox, is not registered), so the second examine settles it with an
//! **authored outcome**, labelled as such in the log. From checkpoint 27R,
//! a catalog with the opt-in `zilart-paradox.rules` policy (and 27Q's
//! Empyreal Paradox) makes it a real fight instead (`zilart_paradox`):
//! once Chains of Promathia 8-4 Dawn is complete, the Pincerstone opens
//! `battlefield::ZILART[7]`, the host carries the player to Empyreal
//! Paradox's second arena, and Kam'lanaut and Eald'narche must both be
//! defeated. The timer expiring or being knocked out inside loses any
//! battlefield.
//!
//! Stand-ins (all authored):
//! - Norg's dock resident Muzaffar stands in for the arrival cutscene, and
//!   Kazham's only admitted resident (the return clerk) carries the
//!   chieftainess's message.
//! - The Sacrificial Chamber is entered from Den of Rancor's Drop Gate.
//! - Headstone Pilgrimage's seven headstone fights are absent: Norg's
//!   Jaucribaix hands over the seven fragments.
//! - The Stellar Fulcrum is entered from the teleporter pad on the twelfth
//!   floor of Upper Delkfutt's Tower. The client gives the pad no name and no
//!   entity of its own: [`DELKFUTT_PAD`] is one of the zone's unused ones.
//! - La'Loff Amphitheater (Ark Angels) and Riverne - Site #B01 (Storms of
//!   Fate) are entered from Hall of the Gods' two Shimmering Circles.
//! - The Sealed Shrine (Apocalypse Nigh) is entered from a Ru'Aun Pincerstone.
//!   This placement differs from retail: BG-Wiki lists Apocalypse Nigh as a
//!   later quest (it needs ZM17, Chains of Promathia 8-4 and Shadows of the
//!   Departed) fought in Empyreal Paradox, which is not registered here.
//! - Shadows of the Departed's Promyvion slivers come from Norg's Comitiolus.
use crate::key_items::KeyItems;
use crate::mission_line::Progress;
use crate::zilart_zones as z;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stage {
    /// `mission_line::ZILART` index this stage completes.
    pub step: u8,
    pub scene: u64,
    pub actor: u32,
    /// Spoken before the step is complete, while it is the current step
    /// (for a battlefield step: before entering it).
    pub prompt: &'static str,
    /// Spoken while an earlier step is still open, if this speaker speaks.
    pub early: Option<&'static str>,
    /// The authored "cutscene" text, repeated until the next step completes.
    pub dialogue: &'static [&'static str],
    /// Short battle-log line recorded once, when the step completes.
    pub log: &'static str,
    /// Battlefield steps only: spoken while inside its battlefield.
    pub fight: Option<&'static str>,
    /// Spoken once a later step has completed, if this speaker speaks.
    pub after: Option<&'static str>,
}

pub const MUZAFFAR: u32 = crate::norg::RESIDENTS[3].id;
pub const GILGAMESH: u32 = crate::norg::RESIDENTS[0].id;
pub const JAUCRIBAIX: u32 = crate::norg::RESIDENTS[1].id;
pub const COMITIOLUS: u32 = crate::norg::RESIDENTS[2].id;
/// Kazham's single admitted resident (the authored return clerk).
pub const KAZHAM_RESIDENT: u32 = 0x010fa053;
pub const KAZHAM_SCENE: u64 = crate::norg::KAZHAM_SCENE;
/// Upper Delkfutt's Tower.
pub const DELKFUTT_SCENE: u64 = crate::nation_mission::appointment::UPPER;
/// The teleporter pad on the twelfth floor of Upper Delkfutt's Tower, as
/// something to examine: an unnamed, never placed entity of the zone.
pub const DELKFUTT_PAD: u32 = 0x0109_e0b2;

pub const DROP_GATE: u32 = z::RANCOR_INTERACTABLES[0].id;
pub const ORACLES_CIRCLE: u32 = z::ORACLES_INTERACTABLES[0].id;
pub const PEDESTAL_OF_LIGHT: u32 = z::ORACLES_INTERACTABLES[1].id;
pub const MOONGATE: u32 = z::RO_MAEVE_INTERACTABLES[0].id;
pub const CERMET_GRATE: u32 = z::HALL_INTERACTABLES[0].id;
pub const ESHANTARL: u32 = z::HALL_INTERACTABLES[1].id;
pub const HALL_CIRCLE: u32 = z::HALL_INTERACTABLES[2].id;
pub const HALL_SECOND_CIRCLE: u32 = z::HALL_INTERACTABLES[3].id;
pub const RU_AUN_ALDO: u32 = z::RU_AUN_INTERACTABLES[0].id;
pub const RU_AVITAU_GATE: u32 = z::RU_AUN_INTERACTABLES[1].id;
pub const RU_AUN_ZEID: u32 = z::RU_AUN_INTERACTABLES[2].id;
pub const PINCERSTONE: u32 = z::RU_AUN_INTERACTABLES[3].id;
pub const CELESTIAL_GATE: u32 = z::NEXUS_INTERACTABLES[0].id;
pub const NEXUS_ZEID: u32 = z::NEXUS_INTERACTABLES[1].id;
pub const NEXUS_ALDO: u32 = z::NEXUS_INTERACTABLES[2].id;

#[allow(clippy::too_many_arguments)]
const fn text(
    step: u8,
    scene: u64,
    actor: u32,
    prompt: &'static str,
    early: Option<&'static str>,
    dialogue: &'static [&'static str],
    log: &'static str,
    after: Option<&'static str>,
) -> Stage {
    Stage {
        step,
        scene,
        actor,
        prompt,
        early,
        dialogue,
        log,
        fight: None,
        after,
    }
}
#[allow(clippy::too_many_arguments)]
const fn field(
    step: u8,
    scene: u64,
    actor: u32,
    prompt: &'static str,
    early: Option<&'static str>,
    fight: &'static str,
    dialogue: &'static [&'static str],
    log: &'static str,
    after: Option<&'static str>,
) -> Stage {
    Stage {
        step,
        scene,
        actor,
        prompt,
        early,
        dialogue,
        log,
        fight: Some(fight),
        after,
    }
}

pub const STAGES: [Stage; 21] = [
    text(
        0,
        crate::norg::SCENE,
        MUZAFFAR,
        "Another stranger on Norg's dock? Speak up, landlubber.",
        None,
        &[
            "Few find Norg without being led here. The boss keeps an eye on every newcomer.",
            "Take this map so you don't wander into the wrong cave. Then report to Gilgamesh on the dock.",
            "Key item obtained: Map of Norg.",
        ],
        "Muzaffar hands you a map of the pirate town.",
        None,
    ),
    text(
        1,
        crate::norg::SCENE,
        GILGAMESH,
        "Gilgamesh looks you over. \"Muzaffar sent you, did he?\"",
        Some("Gilgamesh ignores you. Someone in Norg must vouch for you first."),
        &[
            "So you're the one carrying our map. Norg doesn't welcome strangers lightly.",
            "The old Zilart ruins are stirring. Kazham's chieftainess may know why.",
            "Go to Kazham and hear what she has to say. Then we'll talk.",
        ],
        "Gilgamesh sends you to Kazham's chieftainess.",
        // re789: he stays talkable on the later steps, where he answers with
        // retail's line for the mission in progress (`zilart_events`).
        Some("Gilgamesh looks up from his charts. \"Back again, matey?\""),
    ),
    text(
        2,
        KAZHAM_SCENE,
        KAZHAM_RESIDENT,
        "\"The chieftainess has heard of you from Norg.\"",
        None,
        &[
            "The chieftainess bids me give you this. She does not hand it to outsiders lightly.",
            "It opens the Sacrificial Chamber in the Temple of Uggalepih.",
            "Key item obtained: Sacrificial Chamber Key.",
        ],
        "The chieftainess entrusts you with a key.",
        None,
    ),
    field(
        3,
        z::RANCOR.scene,
        DROP_GATE,
        "The Drop Gate bars the way to the Sacrificial Chamber. Your key fits its lock. Examine it to enter.",
        Some("The Drop Gate is shut fast. Beyond it lies the Sacrificial Chamber."),
        "You stand in the Sacrificial Chamber (stand-in battlefield: Den of Rancor's southern hall). Defeat the Tonberry Pontifex and the Tonberry Decapitator there to win. Being knocked out or running out of time loses the fight.",
        &[
            "The chamber falls silent. Among the ashes lies a shard of dark crystal.",
            "The Sacrificial Chamber Key crumbles in the lock.",
            "Key item obtained: Dark Fragment.",
            "Take it to Jaucribaix in Norg.",
        ],
        "The Sacrificial Chamber is cleared.",
        Some("The Drop Gate stands open."),
    ),
    text(
        4,
        crate::norg::SCENE,
        JAUCRIBAIX,
        "Jaucribaix studies your dark fragment. \"There are seven more like it.\"",
        None,
        &[
            "The headstones of the seven elements each guard a fragment like yours.",
            "My crew has already walked that pilgrimage. Take what they brought back.",
            "Key item obtained: Earth Fragment.",
            "Key item obtained: Fire Fragment.",
            "Key item obtained: Ice Fragment.",
            "Key item obtained: Light Fragment.",
            "Key item obtained: Lightning Fragment.",
            "Key item obtained: Water Fragment.",
            "Key item obtained: Wind Fragment.",
            "Carry all eight through the Quicksand Caves to the Chamber of Oracles.",
        ],
        "Jaucribaix hands over the seven headstone fragments.",
        None,
    ),
    field(
        5,
        z::ORACLES.scene,
        ORACLES_CIRCLE,
        "The Shimmering Circle flares as you approach. Something waits beyond it. Examine it to enter.",
        Some("A Shimmering Circle glows faintly on the chamber floor."),
        "You stand within the Shimmering Circle's battlefield. Defeat Centurio V-III, Triarius V-VIII and Princeps V-XI to win. Being knocked out or running out of time loses the fight.",
        &[
            "The chamber's guardians fall back into the light.",
            "The way to the oracle pedestals is open.",
        ],
        "The Chamber of Oracles' guardians are defeated.",
        Some("The Shimmering Circle is quiet."),
    ),
    text(
        6,
        z::ORACLES.scene,
        PEDESTAL_OF_LIGHT,
        "The pedestals answer the eight fragments you carry.",
        Some("Eight pedestals ring the chamber. Each waits for a fragment."),
        &[
            "You set the eight fragments on their pedestals. They fuse into a single prismatic shard.",
            "Key item obtained: Prismatic Fragment.",
            "Its light points north, to Delkfutt's Tower.",
        ],
        "The eight fragments fuse at the Chamber of Oracles.",
        Some("The pedestals stand empty."),
    ),
    field(
        7,
        DELKFUTT_SCENE,
        DELKFUTT_PAD,
        "The Prismatic Fragment hums beside the teleporter. It can carry you to the Stellar Fulcrum. Examine it to enter.",
        None,
        "The Stellar Fulcrum is open. Defeat Kam'lanaut there to win. Being knocked out or running out of time loses the fight.",
        &[
            "The Stellar Fulcrum's guardian falls.",
            "The fragment's light now points toward Ro'Maeve.",
        ],
        "The Stellar Fulcrum battle is won.",
        None,
    ),
    text(
        8,
        z::RO_MAEVE.scene,
        MOONGATE,
        "The Moongate shimmers under the moonlight.",
        Some("The Moongate is sealed. It will not open for you yet."),
        &["The Moongate parts. Beyond it the old Zilart road climbs toward the Hall of the Gods."],
        "The Moongate of Ro'Maeve opens.",
        Some("The Moongate stands open."),
    ),
    text(
        9,
        z::HALL_OF_THE_GODS.scene,
        CERMET_GRATE,
        "The Cermet Grate trembles in the Prismatic Fragment's light.",
        Some("The Cermet Grate is cold and still."),
        &[
            "Visions of the Zilart fill the hall: a temple left desolate, its gods long silent.",
            "Someone waits further along the walkway.",
        ],
        "Visions of the Temple of Desolation.",
        Some("The Cermet Grate is still."),
    ),
    text(
        10,
        z::HALL_OF_THE_GODS.scene,
        ESHANTARL,
        "Esha'ntarl turns to face you.",
        Some("Esha'ntarl regards you in silence."),
        &[
            "\"You have come far, carrier of the fragment.\"",
            "\"The Gate of the Gods lies in Ru'Aun Gardens. It will not open without the Cerulean Crystal.\"",
        ],
        "Esha'ntarl points the way to Ru'Aun Gardens.",
        Some("Esha'ntarl waits in silence."),
    ),
    text(
        11,
        z::RU_AUN_GARDENS.scene,
        RU_AUN_ALDO,
        "Aldo is waiting by the tower door.",
        Some("Aldo eyes you warily. \"Not now.\""),
        &[
            "\"A mithra dug this out of the sands. It took some doing to get it back.\"",
            "\"You'll need it more than I do.\"",
            "Key item obtained: Cerulean Crystal.",
        ],
        "Aldo hands over the Cerulean Crystal.",
        Some("Aldo keeps watch on the tower door."),
    ),
    text(
        12,
        z::RU_AUN_GARDENS.scene,
        RU_AVITAU_GATE,
        "The Cerulean Crystal glows in front of the Ru'Avitau Gate.",
        Some("The Ru'Avitau Gate is sealed."),
        &[
            "The gate drinks the crystal's light and opens on the sky of Tu'Lia.",
            "The Ark Angels wait beyond the Hall of the Gods' Shimmering Circle.",
        ],
        "The Gate of the Gods opens.",
        Some("The Ru'Avitau Gate stands open."),
    ),
    field(
        13,
        z::HALL_OF_THE_GODS.scene,
        HALL_CIRCLE,
        "The Shimmering Circle opens on La'Loff Amphitheater. Examine it to enter.",
        Some("The Shimmering Circle is dark."),
        "La'Loff Amphitheater is open. Defeat the five Ark Angels there to win. Being knocked out or running out of time loses the fight.",
        &[
            "The five Ark Angels fall one after another.",
            "Key item obtained: Shard of Apathy.",
            "Key item obtained: Shard of Arrogance.",
            "Key item obtained: Shard of Cowardice.",
            "Key item obtained: Shard of Envy.",
            "Key item obtained: Shard of Rage.",
        ],
        "The Ark Angels are defeated.",
        Some("The Shimmering Circle is quiet."),
    ),
    text(
        14,
        z::RU_AUN_GARDENS.scene,
        RU_AUN_ZEID,
        "Zeid turns. \"You carry the Ark Angels' shards.\"",
        Some("Zeid stands with his back to you."),
        &[
            "\"Five shards for five seals. The shrine will open now.\"",
            "\"Eald'narche waits in the Celestial Nexus. Go.\"",
        ],
        "Zeid opens the Sealed Shrine.",
        Some("Zeid watches the shrine."),
    ),
    field(
        15,
        z::CELESTIAL_NEXUS.scene,
        CELESTIAL_GATE,
        "The Celestial Gate opens on Eald'narche's platform. Examine it to enter.",
        Some("The Celestial Gate does not answer."),
        "You face Eald'narche on the lower platform. Defeat him to win. Being knocked out or running out of time loses the fight.",
        &["Eald'narche falls, and the Celestial Nexus begins to break apart."],
        "Eald'narche is defeated.",
        Some("The Celestial Gate is still."),
    ),
    text(
        16,
        z::CELESTIAL_NEXUS.scene,
        NEXUS_ZEID,
        "Zeid steadies himself on the broken bridge.",
        Some("Zeid is silent."),
        &[
            "\"It is over. The Zilart dream ends here.\"",
            "\"Rest. But listen for the storm.\"",
        ],
        "The Zilart sleep again.",
        Some("Zeid looks out over the ruins."),
    ),
    field(
        17,
        z::HALL_OF_THE_GODS.scene,
        HALL_SECOND_CIRCLE,
        "Wind howls through the second Shimmering Circle. A wyrm's voice answers. Examine it to enter.",
        Some("The second Shimmering Circle is dark."),
        "Riverne - Site #B01 is open. Defeat Bahamut there to win. Being knocked out or running out of time loses the fight.",
        &[
            "The wyrmking yields and speaks of what is to come.",
            "Key item obtained: Whisper of the Wyrmking.",
        ],
        "The wyrmking is defeated.",
        Some("The second Shimmering Circle is quiet."),
    ),
    text(
        18,
        crate::norg::SCENE,
        COMITIOLUS,
        "Comitiolus beckons you over. \"My crew is back from the Promyvion.\"",
        None,
        &[
            "\"Three slivers, one from each of the towers. Don't ask what it cost.\"",
            "Key item obtained: Dem Sliver.",
            "Key item obtained: Holla Sliver.",
            "Key item obtained: Mea Sliver.",
            "\"Take them to the Pincerstone in Ru'Aun Gardens. The Sealed Shrine waits.\"",
        ],
        "Comitiolus hands over three Promyvion slivers.",
        None,
    ),
    field(
        19,
        z::RU_AUN_GARDENS.scene,
        PINCERSTONE,
        "The slivers stir beside the Pincerstone. The Sealed Shrine opens before you. Examine it to enter.",
        Some("The Pincerstone is inert."),
        "You stand in the Sealed Shrine (stand-in battlefield). Examine the Pincerstone again to settle the fight: the victory is an authored outcome, not a simulated battle.",
        &[
            "The slivers burn away as the last threat falls.",
            "Somewhere, a final verse waits to be sung.",
        ],
        "The apocalypse is averted.",
        Some("The Pincerstone is inert."),
    ),
    text(
        20,
        z::CELESTIAL_NEXUS.scene,
        NEXUS_ALDO,
        "Aldo is waiting at the edge of the Nexus.",
        Some("Aldo nods at you and says nothing."),
        &[
            "\"So that's the end of it.\"",
            "\"The Zilart are gone. Go home, adventurer.\"",
        ],
        "The last verse is sung. Rise of the Zilart is complete.",
        Some("Aldo looks out over the Nexus."),
    ),
];

pub fn stage(step: u8) -> Option<&'static Stage> {
    STAGES.iter().find(|s| s.step == step)
}
pub fn for_actor(scene: u64, actor: u32) -> Option<&'static Stage> {
    STAGES.iter().find(|s| s.scene == scene && s.actor == actor)
}
/// The stage the next talk would complete (or, for a battlefield step,
/// enter or settle), if this speaker is its speaker.
pub fn due(progress: Progress, scene: u64, actor: u32) -> Option<&'static Stage> {
    for_actor(scene, actor).filter(|s| s.step == progress.completed())
}

/// What a speaker's pages depend on.
#[derive(Clone, Copy, Debug)]
pub struct Context {
    pub progress: Progress,
    pub keys: KeyItems,
    pub fields: crate::battlefield::Record,
    /// Whether the character may take the line at all.
    pub eligible: bool,
    /// How the Pincerstone plays Apocalypse Nigh (27R); `Authored` for every
    /// catalog without `zilart-paradox.rules`.
    pub nigh: crate::zilart_paradox::Nigh,
}

/// The Pincerstone's pages where the catalog stages Apocalypse Nigh in
/// Empyreal Paradox (27R), while step 19 is current. `None` keeps the 26S
/// pages (no policy, or a save holding the authored record open).
fn nigh_pages(cx: Context) -> Option<Vec<String>> {
    use crate::zilart_paradox::{self as zp, Nigh};
    let line = |l: &str| Some(vec![l.to_owned()]);
    if cx.nigh == Nigh::Authored || zp::index(cx.nigh, cx.fields.active_index()) != zp::FOUGHT {
        return None;
    }
    match cx.fields.active_index() {
        Some(zp::FOUGHT) => {
            let mut v = vec![
                "The Pincerstone hums: the slivers' light still opens on the Empyreal Paradox, where Kam'lanaut and Eald'narche wait together. Defeat them both to win. Being knocked out or running out of time loses the fight.".to_owned(),
            ];
            let standing = cx.fields.remaining();
            if !standing.is_empty() {
                v.push(format!("Still standing: {}.", standing.join(", ")));
            }
            Some(v)
        }
        Some(_) => line("You are already inside another battlefield."),
        None if crate::mission_line::ZILART[usize::from(zp::STEP)]
            .requires
            .iter()
            .any(|k| !cx.keys.has(*k)) =>
        {
            line("The way is sealed. A required key item is missing.")
        }
        None if cx.nigh == Nigh::AwaitingDawn => Some(vec![
            "The slivers stir beside the Pincerstone, but the way they point lies beyond Al'Taieu.".to_owned(),
            "Apocalypse Nigh waits until Chains of Promathia 8-4 Dawn is complete.".to_owned(),
        ]),
        None => Some(vec![
            "The slivers stir beside the Pincerstone. Their light opens on the Empyreal Paradox. Examine it to enter.".to_owned(),
            "Kam'lanaut and Eald'narche wait together on the second arena's floor.".to_owned(),
        ]),
    }
}

/// Pages this speaker says for the Zilart line, if any.
pub fn pages(cx: Context, scene: u64, actor: u32) -> Option<Vec<String>> {
    let s = for_actor(scene, actor)?;
    let done = cx.progress.completed();
    if done == s.step {
        if !cx.eligible {
            return Some(vec![
                "Only a sworn adventurer with a nation's campaign may take this mission.".into(),
            ]);
        }
        let Some(fight) = s.fight else {
            return Some(vec![s.prompt.into()]);
        };
        if s.step == crate::zilart_paradox::STEP {
            if let Some(lines) = nigh_pages(cx) {
                return Some(lines);
            }
        }
        let line = match cx.fields.active_index() {
            Some(i) if Some(i) == crate::battlefield::for_step(s.step) => {
                let standing = cx.fields.remaining();
                if standing.is_empty() {
                    return Some(vec![fight.into()]);
                }
                return Some(vec![
                    fight.into(),
                    format!("Still standing: {}.", standing.join(", ")),
                ]);
            }
            Some(_) => "You are already inside another battlefield.",
            None if crate::mission_line::ZILART[usize::from(s.step)]
                .requires
                .iter()
                .any(|k| !cx.keys.has(*k)) =>
            {
                "The way is sealed. A required key item is missing."
            }
            None => s.prompt,
        };
        Some(vec![line.into()])
    } else if done < s.step {
        s.early.map(|l| vec![l.into()])
    } else if done == s.step + 1 {
        Some(s.dialogue.iter().map(|l| (*l).to_owned()).collect())
    } else {
        s.after.map(|l| vec![l.into()])
    }
}

/// Whether `actor` is an admitted speaker of `scene`: a Norg resident,
/// Kazham's resident, Upper Delkfutt's teleporter pad or an authored Zilart zone
/// interactable.
fn admitted_speaker(scene: u64, actor: u32) -> bool {
    scene == crate::norg::SCENE && crate::norg::RESIDENTS.iter().any(|r| r.id == actor)
        || scene == KAZHAM_SCENE && actor == KAZHAM_RESIDENT
        || scene == DELKFUTT_SCENE && actor == DELKFUTT_PAD
        || z::interactable_in(scene, actor).is_some()
}

/// Authored policy rows checked whenever the capability is enabled.
pub fn validate_definition() -> Result<(), String> {
    if STAGES.len() != crate::mission_line::ZILART.len() {
        return Err("Zilart stages must cover the whole mission line".into());
    }
    for (i, s) in STAGES.iter().enumerate() {
        let step = crate::mission_line::ZILART
            .get(usize::from(s.step))
            .ok_or("Zilart stage beyond the mission line")?;
        if usize::from(s.step) != i
            || s.dialogue.is_empty()
            || s.prompt.is_empty()
            || crate::battlefield::for_step(s.step).is_some() != s.fight.is_some()
            || !admitted_speaker(s.scene, s.actor)
            || STAGES[..i]
                .iter()
                .any(|o| o.scene == s.scene && o.actor == s.actor)
        {
            return Err(format!("Invalid Zilart stage for {}", step.name));
        }
        for k in step.grants {
            let line = format!("Key item obtained: {}.", k.label());
            if !s.dialogue.contains(&line.as_str()) {
                return Err(format!("{} does not announce its key item", step.name));
            }
        }
    }
    let r = crate::norg::RESIDENTS;
    if r[3].name != "Muzaffar"
        || r[0].name != "Gilgamesh"
        || r[1].name != "Jaucribaix"
        || r[2].name != "Comitiolus"
        || crate::kazham::Route::ToJeuno.actor() != KAZHAM_RESIDENT
        || crate::kazham::Route::ToJeuno.source_scene() != KAZHAM_SCENE
        || z::UPPER_DELKFUTT_SCENE != DELKFUTT_SCENE
    {
        return Err("Zilart stage speakers drifted from their admitted residents".into());
    }
    let named = [
        (DROP_GATE, "Drop Gate"),
        (ORACLES_CIRCLE, "Shimmering Circle"),
        (PEDESTAL_OF_LIGHT, "Pedestal of Light"),
        (MOONGATE, "Moongate"),
        (CERMET_GRATE, "Cermet Grate"),
        (ESHANTARL, "Esha'ntarl"),
        (HALL_CIRCLE, "Shimmering Circle"),
        (HALL_SECOND_CIRCLE, "Shimmering Circle"),
        (RU_AUN_ALDO, "Aldo"),
        (RU_AVITAU_GATE, "Ru'Avitau Gate"),
        (RU_AUN_ZEID, "Zeid"),
        (PINCERSTONE, "Pincerstone"),
        (CELESTIAL_GATE, "Celestial Gate"),
        (NEXUS_ZEID, "Zeid"),
        (NEXUS_ALDO, "Aldo"),
    ];
    for (id, name) in named {
        let found = z::ZONES
            .iter()
            .flat_map(|zone| z::interactables(zone.area))
            .find(|i| i.id == id);
        if found.is_none_or(|i| i.name != name) {
            return Err("Zilart stage speakers drifted from their zone interactables".into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn cx(completed: u8) -> Context {
        let mut progress = Progress::default();
        let mut keys = KeyItems::default();
        let mut fields = crate::battlefield::Record::default();
        while progress.completed() < completed {
            if let Some(i) = crate::battlefield::for_step(progress.completed()) {
                assert!(fields.enter(i));
                fields.resolve(crate::battlefield::Outcome::Won);
            }
            assert!(progress.complete(&mut keys, &fields).unwrap());
        }
        Context {
            progress,
            keys,
            fields,
            eligible: true,
            nigh: crate::zilart_paradox::Nigh::Authored,
        }
    }
    #[test]
    fn stages_cover_every_step_in_order() {
        validate_definition().unwrap();
        assert_eq!(STAGES.len(), 21);
        assert_eq!(stage(2).unwrap().actor, KAZHAM_RESIDENT);
        let p = Progress::default();
        assert!(due(p, crate::norg::SCENE, MUZAFFAR).is_some());
        assert!(due(p, crate::norg::SCENE, GILGAMESH).is_none());
        assert!(pages(cx(0), crate::norg::SCENE, GILGAMESH).is_some());
        assert!(pages(cx(0), KAZHAM_SCENE, KAZHAM_RESIDENT).is_none());
        assert!(pages(cx(0), KAZHAM_SCENE, MUZAFFAR).is_none());
        // Battlefield steps are exactly the battlefield-gated ones.
        let fields = STAGES
            .iter()
            .filter(|s| s.fight.is_some())
            .map(|s| s.step)
            .collect::<Vec<_>>();
        // Step 19 is gated by two (27R: the authored outcome and the fight).
        let mut steps = crate::battlefield::ZILART.map(|b| b.step).to_vec();
        steps.dedup();
        assert_eq!(fields, steps);
        // The Stellar Fulcrum is entered from the pad, at no time from the
        // Elevator two floors below.
        let elevator = crate::nation_mission::appointment::ELEVATOR;
        for step in 0..21 {
            assert!(pages(cx(step), DELKFUTT_SCENE, elevator).is_none());
        }
        assert!(pages(cx(6), DELKFUTT_SCENE, DELKFUTT_PAD).is_none());
        assert!(pages(cx(7), DELKFUTT_SCENE, DELKFUTT_PAD).is_some());
    }
    #[test]
    fn battlefield_entrances_speak_prompt_fight_and_missing_key_lines() {
        let mut c = cx(3);
        let gate = |c: Context| pages(c, z::RANCOR.scene, DROP_GATE).unwrap()[0].clone();
        assert!(gate(c).contains("Examine it to enter"));
        assert!(c
            .keys
            .take(crate::key_items::KeyItem::SacrificialChamberKey));
        assert!(gate(c).contains("key item is missing"));
        let mut c = cx(3);
        assert!(c.fields.enter(0));
        assert!(gate(c).contains("Defeat the Tonberry Pontifex"));
        assert_eq!(
            pages(c, z::RANCOR.scene, DROP_GATE).unwrap()[1],
            "Still standing: Tonberry Pontifex, Tonberry Decapitator."
        );
        c.eligible = false;
        assert!(gate(c).contains("sworn adventurer"));
        assert_eq!(
            pages(cx(4), z::RANCOR.scene, DROP_GATE)
                .unwrap()
                .last()
                .unwrap(),
            "Take it to Jaucribaix in Norg."
        );
        assert_eq!(
            pages(cx(9), z::RANCOR.scene, DROP_GATE).unwrap(),
            vec!["The Drop Gate stands open.".to_owned()]
        );
        assert!(pages(cx(2), z::RANCOR.scene, DROP_GATE).unwrap()[0].contains("shut fast"));
    }
}
