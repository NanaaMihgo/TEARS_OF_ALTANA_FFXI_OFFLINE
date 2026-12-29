//! re875: the Party window's companion equipment screen.
//!
//! The Party window (main menu Party, or N) lists the party: the authored
//! companions, the Trust alter egos and the character companions (the
//! saves folder's other characters, re823). On a character companion, E
//! (or the pad's X, which stands for Backspace in a window) or the
//! Equipment button opens that character's equipment screen: the player's
//! own equipment screen (the same slots, windows, keys and pointer, Classic
//! or Modern) drawn from the companion's own save: its bag, its job, level
//! and race. A change is written into that character's own save by the
//! host (`world_host::alter_egos::equip`) and the seat fights and looks as
//! the companion now does. A Trust alter ego keeps its own equipment: the
//! window shows it and says so, with no equipment screen. Escape (or I)
//! returns to the Party window.
use super::*;
use world_core::{
    inventory::{Bag, Item},
    loadout::Slot,
    party::Member,
    trust::Kind,
};

/// The companion whose equipment the screen shows.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct CompanionGear {
    /// The party seat it holds (the Party window returns to it).
    pub(crate) member: Member,
    pub(crate) companion: world_host::alter_egos::Companion,
}

/// What the Party window offers for its selected member.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum PartyGear {
    /// A character companion: its equipment screen (its roster row).
    Companion(u8),
    /// A Trust alter ego: its equipment is its own.
    Trust,
    /// Anyone else (an authored companion, an empty seat).
    None,
}

impl PlayState {
    /// re875: the selected party member's equipment offer.
    pub(super) fn party_gear(&self, m: Member) -> PartyGear {
        let seat = self.trust.seat(m);
        match seat.kind {
            Kind::Trust(_) => PartyGear::Trust,
            Kind::AlterEgo => {
                let name = seat.name();
                self.hud_nav
                    .trust_companions
                    .iter()
                    .find(|c| c.profile.name.eq_ignore_ascii_case(&name))
                    .map_or(PartyGear::None, |c| PartyGear::Companion(c.row))
            }
            Kind::None => PartyGear::None,
        }
    }

    /// re875: the Party window's Equipment button (None: not offered).
    pub(super) fn party_equipment(&self, m: Member) -> Option<ui::game::PartyEquipment> {
        let seat = self.trust.seat(m);
        let name = seat.name();
        match self.party_gear(m) {
            PartyGear::Companion(_) => Some(ui::game::PartyEquipment {
                enabled: self.online() && self.trust_equip_blocker().is_none(),
                note: format!("E: {name}'s equipment, from {name}'s own save."),
            }),
            PartyGear::Trust => Some(ui::game::PartyEquipment {
                enabled: false,
                note: format!("{name} is a Trust alter ego: its equipment is its own."),
            }),
            PartyGear::None => None,
        }
    }

    /// re875: open member `m`'s equipment screen (a character companion).
    pub(super) fn open_companion_gear(&mut self, m: Member) -> Result<(), &'static str> {
        let PartyGear::Companion(row) = self.party_gear(m) else {
            return Err(if self.party_gear(m) == PartyGear::Trust {
                "Alter egos keep their own equipment"
            } else {
                "Only character companions' equipment can be changed here"
            });
        };
        if let Some(reason) = self.trust_equip_blocker() {
            return Err(reason);
        }
        // As the Party window read it when it opened (`open_party_window`).
        let companion = self
            .hud_nav
            .trust_companions
            .iter()
            .find(|c| c.row == row)
            .cloned()
            .ok_or("That character's save cannot be read")?;
        if companion.gear.is_none() {
            return Err("That character's save cannot be read");
        }
        self.companion_gear = Some(CompanionGear {
            member: m,
            companion,
        });
        self.party_choice = None;
        self.inventory_open = true;
        self.items = None;
        self.storage_menu = None;
        self.gear_list = false;
        self.gear_help_open = false;
        self.gear_slot = Slot::Main;
        self.equipment_choice = self.gear_bag().equipped(Slot::Main);
        self.notice = None;
        Ok(())
    }

    /// re875: the Party window opens: read the saves folder's other
    /// characters once (its character companions' rows and gear).
    pub(super) fn open_party_window(&mut self, selected: u8) {
        self.party_choice = Some(selected);
        if self.trust.called() > 0 {
            self.hud_nav.trust_companions = self.trust_companions();
        }
    }

    /// re875: close the equipment screen (a companion's returns to the
    /// Party window on its seat).
    pub(super) fn close_gear(&mut self) {
        self.gear_list = false;
        self.gear_help_open = false;
        self.inventory_open = false;
        if let Some(c) = self.companion_gear.take() {
            self.party_choice = Some(c.member as u8);
            self.equipment_choice = None;
        }
    }

    /// re875: the bag the equipment screen shows: the companion's own, else
    /// the player's.
    pub(super) fn gear_bag(&self) -> Bag {
        self.companion_gear
            .as_ref()
            .and_then(|c| c.companion.gear.map(|g| g.1))
            .unwrap_or(self.inventory)
    }

    /// How many of `item` the screen's owner can wear: the inventory's and the
    /// Mog Wardrobes'.
    pub(super) fn gear_count(&self, item: Item) -> u16 {
        let wardrobes = self
            .companion_gear
            .as_ref()
            .map_or(&self.mog_room.bags, |c| &c.companion.bags)
            .wardrobe_count(item);
        self.gear_bag().count(item).saturating_add(wardrobes)
    }
    /// Whether the player would wear `item` in `slot` from a wardrobe: the
    /// inventory has no copy of it left to wear.
    fn worn_from_wardrobe(&self, slot: Slot, item: Item) -> bool {
        self.inventory.equipped(slot) != Some(item)
            && self.inventory.count(item) <= self.inventory.equipped_count(item)
            && self.mog_room.bags.wardrobe_count(item) > 0
    }

    /// re875: the equipment screen's owner caption (`None`: the player's).
    pub(super) fn gear_owner(&self) -> Option<String> {
        self.companion_gear.as_ref().map(|c| {
            let ego = c.companion.ego.as_ref().ok();
            format!(
                "{}{}",
                c.companion.profile.name,
                ego.map_or(String::new(), |e| format!(
                    " ({} Lv{})",
                    e.job.label(),
                    e.level
                ))
            )
        })
    }

    /// re875: why the equipment screen cannot put `item` into `slot` now:
    /// the companion's own rules (`alter_egos::equip_blocker`, its race and
    /// sex from the owned item record) and the player's context, else the
    /// player's own equipment rules.
    pub(super) fn gear_blocker(&self, slot: Slot, item: Option<Item>) -> Option<&'static str> {
        let Some(c) = &self.companion_gear else {
            return match item.filter(|i| self.worn_from_wardrobe(slot, *i)) {
                Some(i) => self.wardrobe_blocker(slot, i),
                None => self.slot_equipment_blocker(slot, item),
            };
        };
        if let Some(reason) = self.trust_equip_blocker() {
            return Some(reason);
        }
        if let Some(reason) = world_host::alter_egos::equip_blocker(&c.companion, slot, item) {
            return Some(reason);
        }
        let races = item
            .and_then(|i| self.item_art.as_ref().and_then(|a| a.get(i as u32)))
            .map_or(0, |e| e.races);
        if !world_host::alter_egos::race_allows(c.companion.profile.appearance, races) {
            return Some("This character's race cannot wear that");
        }
        None
    }

    /// re875: put `item` into `slot`: the player's own `Command::EquipSlot`,
    /// or the companion's change in its own save (then read back).
    pub(super) fn gear_equip(&mut self, slot: Slot, item: Option<Item>) -> bool {
        let Some(c) = &self.companion_gear else {
            return self.command(match item.filter(|i| self.worn_from_wardrobe(slot, *i)) {
                Some(item) => {
                    Command::MogHouse(world_core::authority::MogHouseCommand::Wear { slot, item })
                }
                None => Command::EquipSlot { slot, item },
            });
        };
        let row = c.companion.row;
        let changed = self.command(Command::Trust(
            world_core::authority::TrustIntent::EquipCharacter { row, slot, item },
        ));
        if changed {
            self.refresh_companion_gear();
        }
        changed
    }

    /// re875: the notice after an equipment change.
    pub(super) fn gear_changed_notice(&self, changed: bool) -> String {
        match (&self.companion_gear, changed) {
            (Some(c), true) => format!(
                "{}'s equipment changed (saved to {}'s own save).",
                c.companion.profile.name, c.companion.profile.name
            ),
            (Some(_), false) => "Equipment unchanged (the log says why).".into(),
            (None, true) => "Equipment changed. F5 saves.".into(),
            (None, false) => "Equipment unchanged.".into(),
        }
    }

    /// re875: read the companion back from its save (its look and the
    /// Trust list's row follow).
    fn refresh_companion_gear(&mut self) {
        let Some(row) = self.companion_gear.as_ref().map(|c| c.companion.row) else {
            return;
        };
        let Some(fresh) = self.trust_companions().into_iter().find(|c| c.row == row) else {
            return;
        };
        self.hud_nav.trust_companions.retain(|c| c.row != row);
        self.hud_nav.trust_companions.push(fresh.clone());
        self.hud_nav.trust_companions.sort_by_key(|c| c.row);
        if let Some(c) = self.companion_gear.as_mut() {
            c.companion = fresh;
        }
        self.companion_looks = self.companion_looks.wrapping_add(1);
    }

    /// re875: a key for a seated character companion's look, which changes
    /// when its equipment does (the field redresses the seat's body).
    pub fn companion_look_key(&self, name: &str) -> String {
        format!("ego:{name}:{}", self.companion_looks)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use world_core::{jobs::Job, trust};

    fn warrior(level: u8) -> world_core::jobs::Career {
        let mut c = world_core::jobs::Career::start_campaign_encounters(
            Job::Warrior,
            world_core::campaign::Campaign::SanDoria,
        )
        .unwrap();
        let rules = world_core::job_content::rules_for(c).unwrap();
        c.award(
            world_core::campaign::progression()
                .unwrap()
                .threshold(level)
                .unwrap(),
            rules,
        )
        .unwrap();
        c
    }

    /// Ayla (a character companion, Hume female Warrior) in the Guardian's
    /// seat and Kupipi (a Trust) in the Healer's, with Ayla's own bag.
    fn party() -> PlayState {
        let mut play = super::super::tests::campaign_play(Job::Warrior, |cp| {
            let mut record = trust::Record::verification_seed().unwrap();
            record.seats[Member::SanDoriaGuardian as usize - 1] = trust::Seat {
                kind: Kind::AlterEgo,
                job: Some(Job::Warrior),
                level: 12,
                name: trust::name_bytes("Ayla").unwrap(),
                ..trust::Seat::default()
            };
            record.seats[Member::SanDoriaHealer as usize - 1] = trust::Seat {
                kind: Kind::Trust(898),
                job: Some(Job::WhiteMage),
                ..trust::Seat::default()
            };
            cp.data_mut().trust = record;
        });
        let career = warrior(12);
        let mut bag = Bag::default();
        bag.enable_loadout(career, world_core::journey::Journey::Available)
            .unwrap();
        for i in [Item::BronzeHarness, Item::LeatherVest, Item::Robe] {
            assert!(bag.add(i, 1));
        }
        let profile = world_host::identity::Profile::with_appearance(
            "Ayla".into(),
            world_core::appearance::Appearance::HumeFemale,
        )
        .unwrap();
        play.hud_nav.trust_companions = vec![world_host::alter_egos::Companion {
            row: 1,
            profile,
            ego: Ok(trust::AlterEgo {
                name: "Ayla".into(),
                job: Job::Warrior,
                sub: None,
                level: 12,
                preset: world_core::gambit::Preset::Auto,
            }),
            outfit: [None; 8],
            gear: Some((career, bag)),
            bags: Default::default(),
            locked: None,
        }];
        play
    }

    #[test]
    fn party_window_offers_a_companions_equipment_and_shows_trusts_read_only() {
        let mut play = party();
        assert!(
            play.trust.seat(Member::SanDoriaGuardian).is_bound(),
            "seated"
        );
        let guardian = Member::SanDoriaGuardian as u8;
        let healer = Member::SanDoriaHealer as u8;
        play.party_choice = Some(guardian);
        let Some(ui::game::Modal::Party {
            rows, equipment, ..
        }) = play.game_modal()
        else {
            panic!("the Party window");
        };
        assert!(rows
            .iter()
            .any(|r| r.id == guardian && r.status == "Lv12 Companion"));
        assert!(rows
            .iter()
            .any(|r| r.id == healer && r.label.contains("Trust")));
        let e = equipment.expect("Ayla's equipment is offered");
        assert!(e.enabled && e.note.contains("Ayla's own save"), "{e:?}");
        // The Trust: shown, not editable.
        play.party_choice = Some(healer);
        let Some(ui::game::Modal::Party { equipment, .. }) = play.game_modal() else {
            panic!("the Party window");
        };
        let e = equipment.unwrap();
        assert!(!e.enabled && e.note.contains("its equipment is its own"));
        play.key(KeyCode::KeyE, false);
        assert!(play.companion_gear.is_none() && play.party_choice == Some(healer));
        assert!(play.notice.as_deref().unwrap().contains("own equipment"));
        // An authored companion seat: no offer.
        play.party_choice = Some(Member::SanDoriaMage as u8);
        assert!(matches!(
            play.game_modal(),
            Some(ui::game::Modal::Party {
                equipment: None,
                ..
            })
        ));
    }

    #[test]
    fn companion_equipment_screen_uses_its_own_bag_rules_and_returns_to_the_party() {
        let mut play = party();
        play.party_choice = Some(Member::SanDoriaGuardian as u8);
        // The pad's X (Backspace in a window) opens it, as E does.
        play.key(KeyCode::Backspace, false);
        assert!(play.companion_gear.is_some() && play.inventory_open);
        assert_eq!(play.party_choice, None);
        play.gear_slot = Slot::Body;
        play.equipment_choice = None;
        let Some(ui::game::Modal::Equipment { owner, choices, .. }) = play.game_modal() else {
            panic!("the equipment screen");
        };
        assert_eq!(owner.as_deref(), Some("Ayla (Warrior Lv12)"));
        let ids: Vec<_> = choices.iter().map(|c| c.id).collect();
        assert!(ids.contains(&Some(Item::BronzeHarness as u32)));
        assert!(
            ids.contains(&Some(Item::Robe as u32)),
            "owned, shown dimmed"
        );
        assert_eq!(
            play.inventory.count(Item::BronzeHarness),
            0,
            "not the player's"
        );
        // Her own rules: job and level.
        assert_eq!(
            play.gear_blocker(Slot::Body, Some(Item::BronzeHarness)),
            None
        );
        assert!(play
            .gear_blocker(Slot::Body, Some(Item::Robe))
            .is_some_and(|r| r.contains("job")));
        // Race and sex from the owned item record: a Galka-only harness.
        let mut entries = std::collections::HashMap::new();
        entries.insert(
            Item::BronzeHarness as u32,
            ui::items::ItemEntry {
                owned: 12576,
                kind: ui::items::ItemKind::Armor,
                name: "Bronze Harness".into(),
                description: String::new(),
                rare: false,
                ex: false,
                stack: 1,
                level: 1,
                slots: 0x20,
                races: 0x0100,
                jobs: 0,
                skill: 0,
                icon: ui::layout::Image {
                    width: 32,
                    height: 32,
                    rgba: vec![0; 32 * 32 * 4],
                },
            },
        );
        play.set_item_art(Some(std::sync::Arc::new(
            ui::items::ItemArt::new(entries).unwrap(),
        )));
        assert!(play
            .gear_blocker(Slot::Body, Some(Item::BronzeHarness))
            .is_some_and(|r| r.contains("race")));
        play.set_item_art(None);
        // No item list or storage from a companion's screen.
        play.key(KeyCode::KeyO, false);
        play.key(KeyCode::KeyZ, false);
        assert!(play.items.is_none() && play.storage_menu.is_none());
        // Without the host's write the authority changes nothing.
        play.equipment_choice = Some(Item::BronzeHarness);
        play.key(KeyCode::Enter, false);
        assert!(play
            .notice
            .as_deref()
            .is_some_and(|n| n.contains("unchanged")));
        // Escape returns to the Party window on her seat.
        play.key(KeyCode::Escape, false);
        assert!(play.companion_gear.is_none() && !play.inventory_open);
        assert_eq!(play.party_choice, Some(Member::SanDoriaGuardian as u8));
        assert!(matches!(
            play.game_modal(),
            Some(ui::game::Modal::Party { .. })
        ));
        // The Equipment button (pointer) opens it again; I closes it.
        let shown = play.game_modal().unwrap();
        assert!(play.modal_input(&shown, ui::game::Hit::PartyEquipment));
        assert!(play.companion_gear.is_some());
        play.key(KeyCode::KeyI, false);
        assert_eq!(play.party_choice, Some(Member::SanDoriaGuardian as u8));
    }

    #[test]
    fn a_seated_companions_look_key_changes_with_its_equipment() {
        let mut play = party();
        let before = play.companion_look_key("Ayla");
        play.companion_looks += 1;
        assert_ne!(play.companion_look_key("Ayla"), before);
        assert!(before.starts_with("ego:Ayla"));
    }
}
