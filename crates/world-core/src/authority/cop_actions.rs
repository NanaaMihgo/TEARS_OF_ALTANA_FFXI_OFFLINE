//! Chains of Promathia missions driven through the ordinary Interact command
//! (`cop_missions`), on the Rise of the Zilart pattern: speaking to the
//! current step's speaker in its scene completes the step once, grants or
//! consumes its key items and logs it. Steps are never skipped and repeat
//! talks never re-grant. The line stops cleanly at a step whose content is not
//! in this build (`cop_missions::UNAVAILABLE`).
//!
//! 1-3 The Mothercrystals (27C) has no speaker: it is three real fights
//! (`battlefield::PROMATHIA`). While it is the current step, examining the
//! Memory Flux of a Promyvion (`cop_missions::SPIRE_ENTRANCES`, session
//! actors added only when the catalog carries the Spires) opens that Spire's
//! battlefield in the BCF2 ledger. Nothing is woken there: the host carries
//! the player into the Spire through its typed passage
//! (`promathia_zones::battlefield_transfer`) and wakes the boss on arrival
//! (`battlefield::wake_line_arena`). Defeating the boss through the ordinary
//! combat round wins that Spire; the third win (any order) completes 1-3 with
//! the three Lights in the same commit, and the host then carries the player
//! on to Lufaise Meadows. Running out of time or being knocked out loses the
//! open Spire (nothing granted; the Memory Flux can be examined again).
//! Leaving by other means (home point, warp) does not forfeit it: the timer
//! keeps running and the Memory Flux carries the player back in.
//!
//! Chapter 2 (27D) adds 2-3 and 2-4 as text stages on residents of
//! Phomiuna Aqueducts and Misareaux Coast, and 2-5 Ancient Vows as a real
//! fight: Riverne - Site #A01's Spatial Displacement opens it while 2-5 is
//! current, the host carries the player into Monarch Linn
//! (`promathia_zones::linn_transfer`) and wakes the three Mammet-19 Epsilon,
//! and the third defeat (any order) wins it and completes 2-5. A loss
//! carries the player back to Riverne A01. All of it needs the trusted
//! chapter 2 capability (`with_cop_chapter_two`).
//!
//! Chapter 3 (27E) adds 3-1, 3-2 and 3-4 as text stages on session speakers
//! (Cid, Esha'ntarl, Prishe), 3-3 The Road Forks as two real fights fought in
//! their own field zones (entering at Carpenters' Landing's "???" or Attohwa
//! Chasm's Loose Sand wakes Overgrown Ivy or Lioumere there, as the Zilart
//! same-zone battlefields do; the second win, either order, completes 3-3),
//! and 3-5 Darkness Named as a real fight: the Tahrongi entrance opens it,
//! the host carries the player into The Shrouded Maw
//! (`promathia_zones::maw_transfer`) and wakes Diabolos, and his defeat
//! completes 3-5. All of it needs the trusted chapter 3 capability
//! (`with_cop_chapter_three`).
//!
//! Chapter 4 (27F) adds 4-1 and 4-4 as text stages (the Safehold's Walnut
//! Door, a session actor; Prishe in Sealion's Den, a resident), 4-2 The
//! Savage as a real fight (Misareaux's Dilapidated Gate opens it, the host
//! carries the player into Monarch Linn, `promathia_zones::savage_transfer`,
//! and wakes Ouryu) and 4-3 The Secrets of Worship as a real same-zone fight
//! (the Sacrarium's "???" wakes Old Professor Mariselle and her two pupils;
//! the third defeat completes it). All of it needs the trusted chapter 4
//! capability (`with_cop_chapter_four`).
//!
//! Chapter 5 (27G) adds 5-1 as a text stage at Pso'Xja's Stone Door (a
//! session actor; Nunyunuwi's fight stays its authored outcome) and 5-2
//! Desires of Emptiness as a real fight: Promyvion - Vahzl's Memory Flux
//! opens it, the host carries the player into the Spire of Vahzl
//! (`promathia_zones::vahzl_transfer`) and wakes Procreator, Cumulator and
//! Agonizer, who show and may be fought only one at a time in that order
//! (`battlefield::Ledger::in_turn`); the third defeat completes 5-2 with the
//! Light of Vahzl. All of it needs the trusted chapter 5 capability
//! (`with_cop_chapter_five`).
//!
//! 5-3 Three Paths (27H) is held open by its paths (COP1 branch bits,
//! `mission_line::THREE_PATHS_DONE`): retail needs Louverance's, Tenzen's and
//! Ulmia's paths, in any order. Louverance's path is played: talking to
//! Louverance in Oldton Movalpolos and then to the Moblin Showman in Newton
//! Movalpolos each set their bit once, in order (`cop_missions::PATH_STAGES`);
//! with the operating lever, Oldton's Rusty Lever opens A Century of Hardship,
//! the host carries the player into Mine Shaft #2716
//! (`promathia_zones::shaft_transfer`) and wakes its five opponents, and the
//! fifth defeat wins it and walks the path in the same commit. The other two
//! paths are not in this world, so 5-3 never completes here and the line
//! stops cleanly. All of it needs the trusted Louverance capability
//! (`with_cop_louverance`).
//!
//! 27H2 admits Tenzen's and Ulmia's paths with the trusted three-paths
//! capability (`with_cop_three_paths`): their talks set their bits in order
//! (Tenzen's fights in Pso'Xja and Delkfutt are authored outcomes in the
//! talks' text), Boneyard Gully's Dark Miasma opens Head Wind once Yoran-Oran
//! has spoken and Bearclaw Pinnacle's Wind Pillar opens Flames for the Dead
//! once Head Wind is won; both are same-zone fights, and the Flames win walks
//! Ulmia's path. Whichever action sets the last of the three paths' bits
//! (a talk or a win) completes 5-3 in the same commit; the line then stops
//! at 6-1 For Whom the Verse is Sung.
//!
//! 27I plays chapters 6 and 7 with the trusted chapters 6 and 7 capability
//! (`with_cop_chapters_six_seven`), in existing zones: 6-1, 6-3, 7-1, 7-2
//! and 7-3 are text stages (the Marble Bridge door, Mathilde, the Walnut
//! Door, the Marble Bridge door again and Cid again); 6-2 A Place to Return
//! (the three Warders on Misareaux Coast), 7-4 Calm Before the Storm
//! (Boggelmann on Misareaux Coast and the Cryptonberries in Carpenters'
//! Landing, either order) and 7-5 The Warrior's Path (Tenzen in Sealion's
//! Den) are same-zone fights woken at their entrances, and 6-4 One to be
//! Feared in Sealion's Den shows its five Mammets, then Omega, then Ultima,
//! a wave at a time (`battlefield::Ledger::in_wave`). The last win of each
//! completes its step; The Warrior's Path grants the Light of Al'Taieu, and
//! the line then stops at 8-1 Garden of Antiquity. From the Cryptonberries
//! on, the ledger writes its wide (BCF3) layout.
//!
//! 27J plays chapter 8 with the trusted chapter 8 capability
//! (`with_cop_chapter_eight`), in Al'Taieu, the Grand Palace of Hu'Xzoi and
//! The Garden of Ru'Hmet: 8-1 Garden of Antiquity is three same-zone fights
//! (a Ru'aern trio at each Rubious Crystal, any order), 8-2 A Fate Decided
//! Ix'ghrah at the Cermet Portal and 8-3 When Angels Fall the four Ix'zdei at
//! a Particle Gate; the last win of each completes its step, and the line
//! then stops at 8-4 Dawn (its Empyreal Paradox battlefield is not accepted).
//! The walks into Al'Taieu, the palace and Ru'Hmet are sealed until 7-5, 8-1
//! and 8-2 are complete (`promathia_zones::chapter_eight_passage_blocker`).
//!
//! 27K settles 8-4 Dawn with the trusted Dawn capability (`with_cop_dawn`,
//! the exact `cop-dawn.rules` policy): a Ru'Hmet Cermet Portal session
//! actor opens the authored-outcome battlefield and a second examine records
//! the win, which completes 8-4 and the line. Without it (the
//! `cop-working-r12` shape) the line keeps the 27J stop at Dawn.
//!
//! 27L adds Dalham, 7-4's third fight, with the trusted Bibiki Bay
//! capability (`with_cop_bibiki`): Bibiki Bay's "???" wakes him in that
//! zone, and 7-4 then completes on the last of its three wins, any order.
//! Without it (the `cop-working-r13` shape) the completion check waives
//! Dalham (`battlefield::Ledger::waive`), so 7-4 completes on Boggelmann and
//! the Cryptonberries as in 27I. A save that completed 7-4 without Dalham
//! stays valid either way (a late battlefield, `mission_line::Line::LATE`).
//!
//! 27O fights 5-1 with the trusted Pso'Xja capability (`with_cop_psoxja`):
//! the catalog carries Pso'Xja's extended shape (its field gargoyles and
//! Nunyunuwi, `promathia_zones::validate_psoxja`), so the Stone Door opens
//! Nunyunuwi's same-zone battlefield instead of completing 5-1 at once, and
//! his defeat completes it. Without it (the `cop-working-r16` shape) the
//! completion check waives Nunyunuwi and the door keeps its 27G authored
//! outcome. A save that completed 5-1 at the door stays valid either way (a
//! late battlefield, `mission_line::Line::LATE`).
//!
//! 27N turns the chapter 8 links into talk-triggered host teleports with
//! the trusted teleport capability (`with_cop_teleports`, the exact
//! `cop-teleports.rules` policy): examining a device
//! (`cop_missions::TELEPORT_DEVICES`, session actors) leaves a one-way
//! `teleport::Request` for its `promathia_zones::ChapterEightPassage` row,
//! which the host takes once the page closes; each way in answers only after
//! the step its 27J walking link waited for, and walking any of the six rows
//! is refused (`promathia_zones::chapter_eight_teleport_blocker`). Without it
//! (the `cop-working-r15` shape) the links stay walking passages.
use super::*;

impl Authority {
    /// Trusted catalog capability; set before creation or restore, like the
    /// other content policies. Never a client command or saved grant. Needs
    /// the Rise of the Zilart policy. Adds the authored session speakers
    /// (`cop_missions::SESSION_ACTORS`) of the loaded area, re-grounded on
    /// its collision floor.
    pub fn with_cop_content(mut self, available: bool) -> Result<Self, String> {
        if self.state.career.main().is_some() {
            return Err("Configure Chains of Promathia before creation or restore".into());
        }
        if available {
            if !self.state.zilart_available {
                return Err(
                    "Chains of Promathia requires the Rise of the Zilart policy; preserve saves"
                        .into(),
                );
            }
            crate::cop_missions::validate_definition()?;
            add_session_actors(&mut self.state, &crate::cop_missions::SESSION_ACTORS)?;
        }
        self.state.cop_available = available;
        self.refresh_task_pages();
        Ok(self)
    }
    /// Trusted catalog capability (27C): the catalog carries the three
    /// Spires with their bosses (`promathia_zones::validate_spires`), so 1-3
    /// is fought there. Adds the loaded Promyvion's Memory Flux entrance.
    /// Without it (the `cop-working-r2` shape) the line keeps its stop at
    /// 1-3. Needs the Chains of Promathia policy; set before creation or
    /// restore.
    pub fn with_cop_spires(mut self, present: bool) -> Result<Self, String> {
        if self.state.career.main().is_some() {
            return Err("Configure the Spires before creation or restore".into());
        }
        if present {
            if !self.state.cop_available {
                return Err(
                    "The Spires require the Chains of Promathia policy; preserve saves".into(),
                );
            }
            add_session_actors(&mut self.state, &crate::cop_missions::SPIRE_ENTRANCES)?;
        }
        self.state.cop_spires = present;
        self.refresh_task_pages();
        Ok(self)
    }
    /// Trusted catalog capability (27D): the catalog carries Misareaux Coast,
    /// Phomiuna Aqueducts, Riverne - Site #A01 and Monarch Linn with their
    /// exact populations (`promathia_zones::validate_chapter_two`), so 2-3 to
    /// 2-5 are played there. Without it (the `cop-working-r3` shape) the line
    /// keeps its stop at 2-3. Needs the Spires; set before creation or
    /// restore.
    pub fn with_cop_chapter_two(mut self, present: bool) -> Result<Self, String> {
        if self.state.career.main().is_some() {
            return Err(
                "Configure Chains of Promathia chapter 2 before creation or restore".into(),
            );
        }
        if present && !(self.state.cop_available && self.state.cop_spires) {
            return Err(
                "Chains of Promathia chapter 2 requires the policy and the Spires; preserve saves"
                    .into(),
            );
        }
        self.state.cop_chapter_two = present;
        self.refresh_task_pages();
        Ok(self)
    }
    /// Trusted catalog capability (27E): the catalog carries Carpenters'
    /// Landing, Attohwa Chasm, Pso'Xja and The Shrouded Maw with their exact
    /// populations (`promathia_zones::validate_chapter_three`) and the areas
    /// of the chapter 3 speakers and the Maw's entrance, so 3-1 to 3-5 are
    /// played. Adds those session actors to the loaded area. Without it (the
    /// `cop-working-r4` shape) the line keeps its stop at 3-1. Needs chapter
    /// 2; set before creation or restore.
    pub fn with_cop_chapter_three(mut self, present: bool) -> Result<Self, String> {
        if self.state.career.main().is_some() {
            return Err(
                "Configure Chains of Promathia chapter 3 before creation or restore".into(),
            );
        }
        if present {
            if !(self.state.cop_available && self.state.cop_spires && self.state.cop_chapter_two) {
                return Err(
                    "Chains of Promathia chapter 3 requires the policy, the Spires and chapter 2; preserve saves"
                        .into(),
                );
            }
            add_session_actors(
                &mut self.state,
                &crate::cop_missions::CHAPTER_THREE_SPEAKERS,
            )?;
            add_session_actors(&mut self.state, &[crate::cop_missions::MAW_ENTRANCE])?;
        }
        self.state.cop_chapter_three = present;
        self.refresh_task_pages();
        Ok(self)
    }
    /// Trusted catalog capability (27F): the catalog carries the Sacrarium and
    /// Sealion's Den with their exact populations and Ouryu in Monarch Linn
    /// (`promathia_zones::validate_chapter_four`), and the areas of the
    /// chapter 4 session actors, so 4-1 to 4-4 are played. Adds the Walnut
    /// Door and the Dilapidated Gate to the loaded area. Without it (the
    /// `cop-working-r5` shape) the line keeps its stop at 4-1. Needs chapter
    /// 3; set before creation or restore.
    pub fn with_cop_chapter_four(mut self, present: bool) -> Result<Self, String> {
        if self.state.career.main().is_some() {
            return Err(
                "Configure Chains of Promathia chapter 4 before creation or restore".into(),
            );
        }
        if present {
            if !(self.state.cop_available
                && self.state.cop_spires
                && self.state.cop_chapter_two
                && self.state.cop_chapter_three)
            {
                return Err(
                    "Chains of Promathia chapter 4 requires the policy, the Spires and chapters 2 and 3; preserve saves"
                        .into(),
                );
            }
            add_session_actors(
                &mut self.state,
                &crate::cop_missions::CHAPTER_FOUR_SESSION_ACTORS,
            )?;
        }
        self.state.cop_chapter_four = present;
        self.refresh_task_pages();
        Ok(self)
    }
    /// Trusted catalog capability (27G): the catalog carries Promyvion - Vahzl
    /// and the Spire of Vahzl with their exact populations
    /// (`promathia_zones::validate_chapter_five`) and Pso'Xja for the 5-1
    /// session actor, so 5-1 and 5-2 are played. Adds the Stone Door to the
    /// loaded area. Without it (the `cop-working-r6` shape) the line keeps
    /// its stop at 5-1. Needs chapter 4; set before creation or restore.
    pub fn with_cop_chapter_five(mut self, present: bool) -> Result<Self, String> {
        if self.state.career.main().is_some() {
            return Err(
                "Configure Chains of Promathia chapter 5 before creation or restore".into(),
            );
        }
        if present {
            if !(self.state.cop_available
                && self.state.cop_spires
                && self.state.cop_chapter_two
                && self.state.cop_chapter_three
                && self.state.cop_chapter_four)
            {
                return Err(
                    "Chains of Promathia chapter 5 requires the policy, the Spires and chapters 2 to 4; preserve saves"
                        .into(),
                );
            }
            add_session_actors(
                &mut self.state,
                &crate::cop_missions::CHAPTER_FIVE_SESSION_ACTORS,
            )?;
        }
        self.state.cop_chapter_five = present;
        self.refresh_task_pages();
        Ok(self)
    }
    /// Trusted catalog capability (27H): the catalog carries Oldton
    /// Movalpolos, Newton Movalpolos and Mine Shaft #2716 with their exact
    /// populations (`promathia_zones::validate_louverance`), so Louverance's
    /// path of 5-3 is played. Its speakers and entrance are residents of
    /// those zones, so no session actor is added. Without it (the
    /// `cop-working-r7` shape) the line keeps its stop at 5-3. Needs chapter
    /// 5; set before creation or restore.
    pub fn with_cop_louverance(mut self, present: bool) -> Result<Self, String> {
        if self.state.career.main().is_some() {
            return Err("Configure Louverance's path before creation or restore".into());
        }
        if present
            && !(self.state.cop_available
                && self.state.cop_spires
                && self.state.cop_chapter_two
                && self.state.cop_chapter_three
                && self.state.cop_chapter_four
                && self.state.cop_chapter_five)
        {
            return Err(
                "Louverance's path requires the policy, the Spires and chapters 2 to 5; preserve saves"
                    .into(),
            );
        }
        self.state.cop_louverance = present;
        self.refresh_task_pages();
        Ok(self)
    }
    /// Trusted catalog capability (27H2): the catalog carries Uleguerand
    /// Range, Bearclaw Pinnacle and Boneyard Gully with their exact
    /// populations (`promathia_zones::validate_ulmia`) and the areas of the
    /// Tenzen's and Ulmia's path session actors, so all three paths of 5-3
    /// are played. Adds those session actors to the loaded area. Without it
    /// (the `cop-working-r8` shape) the line keeps the 27H stop at 5-3.
    /// Needs Louverance's path; set before creation or restore.
    pub fn with_cop_three_paths(mut self, present: bool) -> Result<Self, String> {
        if self.state.career.main().is_some() {
            return Err("Configure the three paths before creation or restore".into());
        }
        if present {
            if !(self.state.cop_available
                && self.state.cop_spires
                && self.state.cop_chapter_two
                && self.state.cop_chapter_three
                && self.state.cop_chapter_four
                && self.state.cop_chapter_five
                && self.state.cop_louverance)
            {
                return Err(
                    "Tenzen's and Ulmia's paths require the policy, the Spires, chapters 2 to 5 and Louverance's path; preserve saves"
                        .into(),
                );
            }
            add_session_actors(
                &mut self.state,
                &crate::cop_missions::THREE_PATHS_SESSION_ACTORS,
            )?;
        }
        self.state.cop_three_paths = present;
        self.refresh_task_pages();
        Ok(self)
    }
    /// Trusted catalog capability (27I): the catalog carries the chapters 6
    /// and 7 extended shapes of Misareaux Coast, Carpenters' Landing and
    /// Sealion's Den (`promathia_zones::validate_late`), Upper Jeuno for the
    /// Marble Bridge door and Selbina with Mathilde, so 6-1 to 7-5 are
    /// played. Adds the Marble Bridge door to the loaded area. Without it
    /// (the `cop-working-r10` shape) the line keeps the 27H2 stop at 6-1.
    /// Needs the three paths; set before creation or restore.
    pub fn with_cop_chapters_six_seven(mut self, present: bool) -> Result<Self, String> {
        if self.state.career.main().is_some() {
            return Err(
                "Configure Chains of Promathia chapters 6 and 7 before creation or restore".into(),
            );
        }
        if present {
            if !(self.state.cop_available
                && self.state.cop_spires
                && self.state.cop_chapter_two
                && self.state.cop_chapter_three
                && self.state.cop_chapter_four
                && self.state.cop_chapter_five
                && self.state.cop_louverance
                && self.state.cop_three_paths)
            {
                return Err(
                    "Chains of Promathia chapters 6 and 7 require the policy, the Spires, chapters 2 to 5 and the three paths; preserve saves"
                        .into(),
                );
            }
            add_session_actors(
                &mut self.state,
                &crate::cop_missions::CHAPTERS_SIX_SEVEN_SESSION_ACTORS,
            )?;
        }
        self.state.cop_chapters_six_seven = present;
        self.refresh_task_pages();
        Ok(self)
    }
    /// Trusted catalog capability (27J): the catalog carries Al'Taieu, the
    /// Grand Palace of Hu'Xzoi and The Garden of Ru'Hmet with their exact
    /// populations (`promathia_zones::validate_chapter_eight`), so 8-1 to 8-3
    /// are played. Their entrances are residents of those zones, so no
    /// session actor is added. Without it (the `cop-working-r11` shape) the
    /// line keeps the 27I stop at 8-1. Needs chapters 6 and 7; set before
    /// creation or restore.
    pub fn with_cop_chapter_eight(mut self, present: bool) -> Result<Self, String> {
        if self.state.career.main().is_some() {
            return Err(
                "Configure Chains of Promathia chapter 8 before creation or restore".into(),
            );
        }
        if present && !reach(&self.state).chapters_six_seven() {
            return Err(
                "Chains of Promathia chapter 8 requires the policy, the Spires, chapters 2 to 7 and the three paths; preserve saves"
                    .into(),
            );
        }
        if present && !self.state.cop_available {
            return Err(
                "Chains of Promathia chapter 8 requires the Chains of Promathia policy; preserve saves"
                    .into(),
            );
        }
        self.state.cop_chapter_eight = present;
        self.refresh_task_pages();
        Ok(self)
    }
    /// Trusted catalog capability (27K): the catalog carries the exact
    /// `cop-dawn.rules` policy beside chapter 8, so 8-4 Dawn is settled as
    /// an authored outcome. Adds Ru'Hmet's Cermet Portal
    /// (`cop_missions::DAWN_ENTRANCE`) to the loaded area. Without it (the
    /// `cop-working-r12` shape) the line keeps the 27J stop at Dawn. Needs
    /// chapter 8; set before creation or restore.
    pub fn with_cop_dawn(mut self, present: bool) -> Result<Self, String> {
        if self.state.career.main().is_some() {
            return Err("Configure Chains of Promathia 8-4 Dawn before creation or restore".into());
        }
        if present {
            if !self.state.cop_available || !reach(&self.state).chapter_eight() {
                return Err(
                    "Chains of Promathia 8-4 Dawn requires the policy and chapters 1 to 8; preserve saves"
                        .into(),
                );
            }
            add_session_actors(&mut self.state, &[crate::cop_missions::DAWN_ENTRANCE])?;
        }
        self.state.cop_dawn = present;
        self.refresh_task_pages();
        Ok(self)
    }
}

impl Authority {
    /// Trusted catalog capability (27L): the catalog carries Bibiki Bay with
    /// its exact population (`promathia_zones::validate_bibiki`) and
    /// Buburimu Peninsula (its way in), so 7-4 also needs Dalham, fought at
    /// Bibiki Bay's "???" (a resident, so no session actor is added).
    /// Without it (the `cop-working-r13` shape) 7-4 keeps the 27I rule.
    /// Needs chapters 6 and 7; set before creation or restore.
    pub fn with_cop_bibiki(mut self, present: bool) -> Result<Self, String> {
        if self.state.career.main().is_some() {
            return Err("Configure Bibiki Bay before creation or restore".into());
        }
        if present && !(self.state.cop_available && reach(&self.state).chapters_six_seven()) {
            return Err(
                "Bibiki Bay's Dalham requires the policy and Chains of Promathia chapters 1 to 7; preserve saves"
                    .into(),
            );
        }
        self.state.cop_bibiki = present;
        self.refresh_task_pages();
        Ok(self)
    }
}

impl Authority {
    /// Trusted catalog capability (27Q): the exact `cop-paradox.rules`
    /// policy beside a catalog carrying Empyreal Paradox with exactly
    /// Promathia (`promathia_zones::validate_paradox`) and the 27K Dawn
    /// policy, so 8-4 Dawn is fought there: the Ru'Hmet Cermet Portal opens
    /// `battlefield::PROMATHIA[26]` and the host carries the player through
    /// `promathia_zones::ParadoxPassage`. Without it (the `cop-working-r18`
    /// shape) Dawn keeps its 27K authored outcome. Needs the Dawn capability;
    /// set before creation or restore, after `with_cop_dawn`.
    pub fn with_cop_paradox(mut self, present: bool) -> Result<Self, String> {
        if self.state.career.main().is_some() {
            return Err("Configure Empyreal Paradox before creation or restore".into());
        }
        if present && !(self.state.cop_available && reach(&self.state).dawn()) {
            return Err(
                "Empyreal Paradox requires the policy, chapters 1 to 8 and the Dawn policy; preserve saves"
                    .into(),
            );
        }
        self.state.cop_paradox = present;
        self.refresh_task_pages();
        Ok(self)
    }
}

impl Authority {
    /// Trusted catalog capability (27O): the catalog carries Pso'Xja in its
    /// extended shape (`promathia_zones::validate_psoxja`: its 27E field
    /// hostiles, four gargoyles and Nunyunuwi), so 5-1 is fought against
    /// Nunyunuwi at the Stone Door (the 27G session actor). Without it (the
    /// `cop-working-r16` shape) 5-1 keeps its 27G authored outcome. Needs
    /// chapter 5; set before creation or restore.
    pub fn with_cop_psoxja(mut self, present: bool) -> Result<Self, String> {
        if self.state.career.main().is_some() {
            return Err("Configure Pso'Xja before creation or restore".into());
        }
        if present && !(self.state.cop_available && self.state.cop_chapter_five) {
            return Err(
                "Pso'Xja's Nunyunuwi requires the policy and Chains of Promathia chapter 5; preserve saves"
                    .into(),
            );
        }
        self.state.cop_psoxja = present;
        self.refresh_task_pages();
        Ok(self)
    }
}

impl Authority {
    /// Trusted catalog capability (27N): the catalog carries the exact
    /// `cop-teleports.rules` policy beside chapter 8, so the chapter 8
    /// passages are talk-triggered host teleports. Adds the devices
    /// (`cop_missions::TELEPORT_DEVICES`) of the loaded area. Walking the
    /// passages is then refused (`promathia_zones::chapter_eight_teleport_blocker`).
    /// Without it (the `cop-working-r15` shape) they stay walking links.
    /// Needs chapter 8; set before creation or restore.
    pub fn with_cop_teleports(mut self, present: bool) -> Result<Self, String> {
        if self.state.career.main().is_some() {
            return Err(
                "Configure the Chains of Promathia teleports before creation or restore".into(),
            );
        }
        if present {
            if !self.state.cop_available || !reach(&self.state).chapter_eight() {
                return Err(
                    "The Chains of Promathia teleports require the policy and chapters 1 to 8; preserve saves"
                        .into(),
                );
            }
            crate::cop_missions::validate_teleports()?;
            add_session_actors(&mut self.state, &crate::cop_missions::TELEPORT_DEVICES)?;
        }
        self.state.cop_teleports = present;
        self.refresh_task_pages();
        Ok(self)
    }
}

/// Examining a chapter 8 teleport device (27N): an open one leaves the
/// host a one-way teleport request; a sealed one only speaks. `Ok(true)`
/// when a request was left.
fn teleport(state: &mut State, scene: u64, actor: u32) -> Option<bool> {
    let passage =
        crate::cop_missions::teleport_passage(scene, actor).filter(|_| reach(state).teleports())?;
    // The palace and the garden are entered on foot where the client's own
    // zone lines are walked; their gates are the missions' then.
    if state.sea_on_foot() && passage.walked() {
        return None;
    }
    if crate::cop_missions::teleport_blocker(passage, state.sea_progress()).is_some() {
        state.teleport = None;
        return Some(false);
    }
    let home = state.npcs.iter().find(|n| n.id == actor)?.position;
    state.teleport = Some(crate::promathia_zones::chapter_eight_teleport(
        passage, actor, home,
    ));
    Some(true)
}

/// The record a step's completion is decided on: the saved one, or, where
/// the catalog cannot stage Dalham (no Bibiki Bay, 27L) or Nunyunuwi (no
/// extended Pso'Xja, 27O), a view that waives him, so 7-4 completes on its
/// 27I wins and 5-1 at the Stone Door's authored outcome. Never persisted.
pub(super) fn completion_fields(
    state: &State,
    fields: &crate::battlefield::Ledger<crate::mission_line::Promathia>,
) -> crate::battlefield::Ledger<crate::mission_line::Promathia> {
    let reach = reach(state);
    let mut view = *fields;
    if !reach.bibiki() {
        view = view.waive(crate::cop_missions::DALHAM_BATTLEFIELD);
    }
    if !reach.psoxja() {
        view = view.waive(crate::cop_missions::NUNYUNUWI_BATTLEFIELD);
    }
    // 8-4 Dawn (27Q): either of its two battlefields completes it. Without
    // Empyreal Paradox, or for a save holding the authored record, the
    // fight is waived; otherwise the authored outcome is.
    let authored = crate::cop_missions::DAWN_BATTLEFIELD;
    if !reach.paradox() || fields.won(authored) || fields.active_index() == Some(authored) {
        view = view.waive(crate::cop_missions::PARADOX_BATTLEFIELD);
    } else {
        view = view.waive(authored);
    }
    view
}

/// What the catalog carries for the line.
pub(super) fn reach(state: &State) -> crate::cop_missions::Reach {
    crate::cop_missions::Reach {
        spires: state.cop_spires,
        chapter_two: state.cop_chapter_two,
        chapter_three: state.cop_chapter_three,
        chapter_four: state.cop_chapter_four,
        chapter_five: state.cop_chapter_five,
        louverance: state.cop_louverance,
        three_paths: state.cop_three_paths,
        chapters_six_seven: state.cop_chapters_six_seven,
        chapter_eight: state.cop_chapter_eight,
        dawn: state.cop_dawn,
        bibiki: state.cop_bibiki,
        teleports: state.cop_teleports,
        psoxja: state.cop_psoxja,
        paradox: state.cop_paradox,
    }
}

/// Monberaux and Pherimociel (or a Memory Flux) stand in the loaded area only
/// while the policy is on, outside the population identity (see
/// `cop_missions`). A population that already holds the identity keeps its
/// own actor.
pub(super) fn add_session_actors(
    state: &mut State,
    list: &[crate::cop_missions::SessionActor],
) -> Result<(), String> {
    let Some(area) = state.area.clone() else {
        return Ok(());
    };
    let binding = area.binding();
    for a in list
        .iter()
        .filter(|a| a.scene == binding.scene && a.area == binding.area_ordinal)
    {
        if area.actor(a.id).is_some() || state.npcs.iter().any(|n| n.id == a.id) {
            continue;
        }
        let ground = state
            .collision
            .ground(a.home.xz(), a.home.y + 0.6)
            .filter(|g| (g.height - a.home.y).abs() <= 0.6)
            .ok_or_else(|| format!("{} has no supported floor; preserve saves", a.name))?;
        let position = a.home.with_y(ground.height);
        if !state.collision.can_stand(position, 0.3) {
            return Err(format!("{} cannot stand here; preserve saves", a.name));
        }
        state.npcs.push(Npc {
            id: a.id,
            name: a.name.into(),
            position,
            pages: Vec::new(),
        });
    }
    Ok(())
}

/// A character may take the line once it has a nation campaign career, as
/// for Rise of the Zilart (whose policy this line requires).
pub(super) fn eligible(state: &State) -> bool {
    state.zilart_available && state.career.campaign().is_some()
}

/// Complete the stage due at `actor` in the current scene, or open the Spire
/// battlefield whose Memory Flux `actor` is. `Ok(true)` when a step
/// completed or a battlefield opened.
pub(super) fn talk(state: &mut State, actor: u32) -> Result<bool, String> {
    if !state.cop_available || !eligible(state) {
        return Ok(false);
    }
    let Some(scene) = state.area.as_ref().map(|a| a.binding().scene) else {
        return Ok(false);
    };
    if let Some(left) = teleport(state, scene, actor) {
        return Ok(left);
    }
    // The mission's beats are played instead (`story_beat_actions`); a fight
    // of an authored outcome that a save holds open is still settled here.
    if story_beat_actions::covers(state, crate::story_beats::Line::Promathia)
        && state.cop_battlefields.active_index() != Some(crate::cop_missions::DAWN_BATTLEFIELD)
    {
        return Ok(false);
    }
    // An entrance the catalog cannot stage opens nothing; the Stone Door
    // then keeps its 27G stage (27O).
    // 8-4 Dawn's portal opens the Empyreal Paradox fight where the catalog
    // carries it (27Q), and still settles an authored record a save holds.
    let dawn = |i: usize| {
        if i == crate::cop_missions::DAWN_BATTLEFIELD {
            crate::cop_missions::dawn_index(reach(state), state.cop_battlefields.active_index())
        } else {
            i
        }
    };
    if let Some(index) = crate::cop_missions::entrance_battlefield(scene, actor)
        .map(dawn)
        .filter(|i| reach(state).battlefield(*i))
    {
        if state.cop_battlefields.active_index() == Some(index)
            && !crate::battlefield::PROMATHIA[index].fought()
        {
            return settle_authored(state, index);
        }
        return enter(state, index);
    }
    if let Some(path) = crate::cop_missions::path_due(state.cop, scene, actor)
        .filter(|s| crate::cop_missions::path_reachable(reach(state), s.path))
    {
        let mut progress = state.cop;
        if !progress.mark(path.bit)? {
            return Ok(false);
        }
        // The talk walking the last path completes 5-3 in the same commit
        // (27H2); otherwise the step stays held.
        let mut keys = state.key_items;
        let completes = progress.complete(
            &mut keys,
            &completion_fields(state, &state.cop_battlefields),
        )?;
        state.cop = progress;
        state.key_items = keys;
        state.battle.push(
            state.clock.ticks(),
            crate::battle::Kind::PromathiaPath(path.bit),
        );
        if completes {
            state.battle.push(
                state.clock.ticks(),
                crate::battle::Kind::PromathiaMission(crate::cop_missions::THREE_PATHS),
            );
        }
        return Ok(true);
    }
    let Some(stage) = crate::cop_missions::due(state.cop, scene, actor)
        .filter(|s| crate::cop_missions::stage_reachable(reach(state), s))
    else {
        return Ok(false);
    };
    let mut progress = state.cop;
    let mut keys = state.key_items;
    if !progress.complete(
        &mut keys,
        &completion_fields(state, &state.cop_battlefields),
    )? {
        return Ok(false);
    }
    state.cop = progress;
    state.key_items = keys;
    state.battle.push(
        state.clock.ticks(),
        crate::battle::Kind::PromathiaMission(stage.step),
    );
    // The completed step's owned event, if retail plays one there.
    if let Some(cue) = crate::promathia_events::completed(stage.step, who(state)) {
        sandoria_event_actions::play(state, cue);
    }
    Ok(true)
}

/// What the Promathia events take from the player (`promathia_events::Who`).
pub(super) fn who(state: &State) -> crate::promathia_events::Who {
    crate::promathia_events::Who::of(state.career.campaign(), state.nation_mission)
}

/// Open Promathia battlefield `index`: only with its zones in the catalog,
/// while its step is current, for one not yet won and with nothing open. A
/// battlefield without an arena (The Road Forks) wakes its opponents in the
/// entrance's own zone at once; an arena's are woken on arrival.
pub(super) fn enter(state: &mut State, index: usize) -> Result<bool, String> {
    let Some(b) = crate::battlefield::PROMATHIA.get(index) else {
        return Ok(false);
    };
    let Some(step) = state.cop.current() else {
        return Ok(false);
    };
    let mut fields = state.cop_battlefields;
    // A Century of Hardship needs the shaft's operating lever (27H); Head
    // Wind Yoran-Oran's word and Flames for the Dead the Head Wind win (27H2).
    let ready = crate::cop_missions::battlefield_ready(state.cop, &fields, index);
    if !reach(state).battlefield(index)
        || state.cop.completed() != b.step
        || step.requires.iter().any(|k| !state.key_items.has(*k))
        || !ready
        || !fields.enter(index)
    {
        return Ok(false);
    }
    if !b.remote() {
        wake_opponents(state, index)?;
    }
    state.cop_battlefields = fields;
    push_battlefield(state, index, crate::battlefield::Event::Entered);
    // An entrance's owned pre-battle event (an arena's on arrival).
    if let Some(cue) = crate::promathia_events::entered(index) {
        sandoria_event_actions::play(state, cue);
    }
    Ok(true)
}

/// The second examine of an open battlefield without opponents (8-4 Dawn,
/// 27K) records its **authored** win and completes its step in the same
/// commit, as Zilart's Apocalypse Nigh does. Only with its capability, in
/// its step, with nothing else open.
fn settle_authored(state: &mut State, index: usize) -> Result<bool, String> {
    let b = &crate::battlefield::PROMATHIA[index];
    if b.fought()
        || !reach(state).battlefield(index)
        || state.cop.completed() != b.step
        || state.cop_battlefields.active_index() != Some(index)
    {
        return Ok(false);
    }
    let mut fields = state.cop_battlefields;
    fields.resolve(crate::battlefield::Outcome::Won);
    let mut progress = state.cop;
    let mut keys = state.key_items;
    let view = completion_fields(state, &fields);
    if !view.step_won(b.step) || !progress.complete(&mut keys, &view)? {
        return Err(
            "The authored Promathia outcome could not complete its step; preserve save".into(),
        );
    }
    state.cop = progress;
    state.key_items = keys;
    state.cop_battlefields = fields;
    push_battlefield(state, index, crate::battlefield::Event::Won);
    state.battle.push(
        state.clock.ticks(),
        crate::battle::Kind::PromathiaMission(b.step),
    );
    Ok(true)
}

/// Entry into a same-zone battlefield wakes each opponent as a fresh instance
/// at its home, as the Zilart same-zone battlefields do (`zilart_actions`).
fn wake_opponents(state: &mut State, index: usize) -> Result<(), String> {
    let area = state.area.clone().ok_or("Battlefield area missing")?;
    let opponents = crate::battlefield::PROMATHIA[index].opponents;
    // A settled earlier fight against an opponent is cleared, as its own
    // respawn would, so it cannot re-apply that opponent's recovery.
    if state
        .practice
        .is_some_and(|r| !r.active() && opponents.iter().any(|o| o.id == r.opponent.npc_id()))
    {
        state.practice = None;
    }
    for o in opponents {
        let actor = area.actor(o.id).ok_or("Battlefield opponent missing")?;
        state.area_combat.prepare_trial_actor(o.id)?;
        state.area_motion.prepare_trial_actor(actor)?;
        if let Some(npc) = state.npcs.iter_mut().find(|n| n.id == o.id) {
            npc.position = actor.home;
        }
    }
    Ok(())
}

fn push_battlefield(state: &mut State, index: usize, event: crate::battlefield::Event) {
    state.battle.push(
        state.clock.ticks(),
        crate::battle::Kind::PromathiaBattlefield {
            index: index as u8,
            event,
        },
    );
}

/// Whether `actor` is a Promathia battlefield opponent (a Spire boss, an
/// Ancient Vows Mammet, a Road Forks NM, Diabolos, Ouryu, Mariselle's class
/// or a Desires of Emptiness Empty) that may be seen and fought: hidden
/// before its battlefield opens, after its defeat and once the battlefield
/// closes. Desires of Emptiness shows its Empty one at a time, in order
/// (Procreator, Cumulator, Agonizer). A master's called pet among the
/// opponents (Head Wind's Shikaree Z's Wyvern and Shikaree X's Rabbit,
/// `crate::monster_pets`) shows only while its battlefield is open and its
/// master's call holds it up, or while it fights. `None` when `actor` is no
/// Promathia opponent of the current area.
pub(super) fn opponent_visible(state: &State, actor: u32) -> Option<bool> {
    let area = state.area.as_ref()?;
    let fields = &state.cop_battlefields;
    let one_at_a_time = fields.active_index() == Some(crate::cop_missions::DESIRES_BATTLEFIELD);
    // One to be Feared (27I) shows its five Mammets, then Omega, then Ultima.
    let waves = fields.active_index() == Some(crate::cop_missions::FEARED_BATTLEFIELD);
    crate::promathia_zones::arena_opponents(area.binding().area_ordinal)
        .any(|o| o.id == actor)
        .then(|| {
            state.cop_available
                && if crate::monster_pets::called(actor) {
                    fields
                        .active()
                        .is_some_and(|(b, _)| b.opponent(actor).is_some())
                        && (state.monster_pets.up(actor)
                            || state.round_for_actor(actor).is_some_and(|r| r.active()))
                } else if one_at_a_time {
                    fields.in_turn(actor)
                } else if waves {
                    fields.in_wave(actor, &crate::promathia_zones::FEARED_WAVES)
                } else {
                    fields.standing(actor)
                }
        })
}

/// The shared victory path reports each actual win here. Defeating the last
/// standing opponent of the open battlefield wins it; the third Spire won
/// completes 1-3 with its key items in the same commit, and the Ancient Vows
/// win completes 2-5. Any other victory is ignored.
pub(super) fn defeat(state: &mut State, actor: u32) -> Result<(), String> {
    if !state.cop_available || opponent_visible(state, actor) != Some(true) {
        return Ok(());
    }
    let index = state
        .cop_battlefields
        .active_index()
        .ok_or("Promathia opponent without a battlefield")?;
    let mut fields = state.cop_battlefields;
    if fields.defeat(actor) != Some(true) {
        state.cop_battlefields = fields;
        return Ok(());
    }
    win(state, fields, index)
}

/// A record saved before Head Wind's pets were called (they were then
/// opponents that had to fall) may hold the battlefield open with its three
/// Shikaree down and a pet standing. Every such record still loads; at the
/// next tick its battlefield is won as the last Shikaree's fall would win it
/// now (`battlefield::Ledger::settled`).
pub(super) fn settle_won(state: &mut State) -> Result<(), String> {
    if !state.cop_available || !state.cop_battlefields.settled() {
        return Ok(());
    }
    let index = state
        .cop_battlefields
        .active_index()
        .ok_or("Promathia battlefield record without a battlefield")?;
    win(state, state.cop_battlefields, index)
}

const WIN_EXPERIENCE: &str = "The battlefield is won: you gain experience points.";

/// The open battlefield `index` is won (`fields` its record with every
/// opponent that must fall down): it closes, and its mission step completes
/// when its wins and paths allow, in one commit.
fn win(
    state: &mut State,
    mut fields: crate::battlefield::Ledger<crate::mission_line::Promathia>,
    index: usize,
) -> Result<(), String> {
    fields.resolve(crate::battlefield::Outcome::Won);
    let step = crate::battlefield::PROMATHIA[index].step;
    let mut progress = state.cop;
    let mut keys = state.key_items;
    if progress.completed() != step {
        return Err("Promathia battlefield win outside its mission step; preserve save".into());
    }
    let exp = crate::cop_missions::win_experience(index);
    if exp > 0 {
        super::soa_actions::award_exp(state, exp, WIN_EXPERIENCE);
    }
    // The mission goes on, or ends here (`crate::story_beats`): its paths are
    // walked by the talks after their fights.
    if story_beat_actions::covers(state, crate::story_beats::Line::Promathia) {
        state.cop_battlefields = fields;
        push_battlefield(state, index, crate::battlefield::Event::Won);
        story_beat_actions::won(state, crate::story_beats::Line::Promathia, index)?;
        // The last of a mission's fights shows its closing scene.
        let last = !(0..crate::battlefield::PROMATHIA.len()).any(|i| {
            crate::battlefield::PROMATHIA[i].step == step && !state.cop_battlefields.won(i)
        });
        if let Some(cue) = crate::promathia_events::won(index, last, who(state)) {
            sandoria_event_actions::play(state, cue);
        }
        return super::monster_pet_actions::settle_closed(state);
    }
    // The A Century of Hardship win walks Louverance's path in the same
    // commit (27H); a step held open by its paths completes only once every
    // path is walked.
    if crate::cop_missions::needs_louverance(index) {
        progress.mark(crate::mission_line::LOUVERANCE_PATH)?;
    }
    // The Flames for the Dead win walks Ulmia's path (27H2).
    if index == crate::cop_missions::FLAMES_BATTLEFIELD {
        progress.mark(crate::mission_line::ULMIA_PATH)?;
    }
    use crate::mission_line::Line as _;
    let held = crate::mission_line::Promathia::HELD
        .iter()
        .any(|(s, need)| *s == step && !progress.has(*need));
    // Where Bibiki Bay is absent, 7-4 completes without Dalham (27L).
    let view = completion_fields(state, &fields);
    let completes = view.step_won(step) && !held;
    if completes && !progress.complete(&mut keys, &view)? {
        return Err("The Promathia mission step could not complete; preserve save".into());
    }
    state.cop = progress;
    state.key_items = keys;
    state.cop_battlefields = fields;
    push_battlefield(state, index, crate::battlefield::Event::Won);
    if completes {
        state.battle.push(
            state.clock.ticks(),
            if index == crate::cop_missions::PARADOX_BATTLEFIELD {
                crate::battle::Kind::PromathiaDawnFought
            } else {
                crate::battle::Kind::PromathiaMission(step)
            },
        );
    }
    // The won battlefield's owned event, if retail plays one there.
    if let Some(cue) = crate::promathia_events::won(index, completes, who(state)) {
        sandoria_event_actions::play(state, cue);
    }
    // The opponents' pets leave with the closed battlefield
    // (`crate::monster_pets`).
    super::monster_pet_actions::settle_closed(state)
}

/// A lost battlefield stops the player's fight against its opponents (as the
/// Zilart battlefields do), so a hidden opponent is never left engaged.
pub(super) fn stop_opponent_fight(state: &mut State, index: usize) {
    let fought = |id: u32| {
        crate::battlefield::PROMATHIA[index]
            .opponents
            .iter()
            .any(|o| o.id == id)
    };
    let Some(round) = state
        .practice
        .as_mut()
        .filter(|r| r.active() && fought(r.opponent.npc_id()))
    else {
        return;
    };
    round.finish(if state.health.hp == 0 {
        crate::practice::Outcome::Lost
    } else {
        crate::practice::Outcome::Stopped
    });
    state.auto_attack = None;
    state.party_battle.cancel_actions();
    state.magic.interrupt();
    state.real_magic.interrupt();
    state.summoner.cancel_summon();
    state.dark_knight.clear_sealed_cast();
    state.brace.cancel();
    state.area_combat.resolve(state.practice);
    state
        .area_motion
        .resolve(state.area.as_deref(), &state.area_combat, state.practice);
    state.poison.reconcile(state.practice);
}

/// One 60 Hz tick of an open Promathia battlefield: being knocked out or the
/// authored time limit running out loses it. `true` when it closed.
pub(super) fn tick_battlefield(state: &mut State) -> bool {
    let Some(index) = state.cop_battlefields.active_index() else {
        return false;
    };
    let event = if state.health.hp == 0 {
        state
            .cop_battlefields
            .resolve(crate::battlefield::Outcome::Lost);
        crate::battlefield::Event::Fell
    } else if state.cop_battlefields.tick().is_some() {
        crate::battlefield::Event::TimedOut
    } else {
        return false;
    };
    stop_opponent_fight(state, index);
    // The opponents' pets leave with it (`crate::monster_pets`); should a
    // pet's fight fail to end here, the next tick's answer to its closed
    // battlefield ends it and reports the failure.
    let _ = super::monster_pet_actions::settle_closed(state);
    push_battlefield(state, index, event);
    true
}

/// What the Promathia pages depend on; a change refreshes them.
pub(super) fn view(
    state: &State,
) -> (
    crate::mission_line::PromathiaProgress,
    crate::key_items::KeyItems,
    crate::battlefield::Ledger<crate::mission_line::Promathia>,
) {
    (state.cop, state.key_items, state.cop_battlefields)
}

/// Promathia pages for one speaker or entrance (they always speak while the
/// policy is on).
pub(super) fn refresh_pages(
    cx: crate::cop_missions::Context,
    area: &crate::area::Definition,
    npc: &mut Npc,
) {
    if let Some(lines) = crate::cop_missions::pages(cx, area.binding().scene, npc.id) {
        npc.pages = lines;
    }
}

/// Saved Promathia progress, battlefields or key items require the policy;
/// progress and records must also be canonical and agree.
pub(super) fn validate_checkpoint(
    cp: &Checkpoint,
    available: bool,
    reach: crate::cop_missions::Reach,
) -> Result<(), String> {
    let spires = reach.spires;
    cp.cop.validate()?;
    cp.cop_battlefields.validate()?;
    cp.cop_battlefields.consistent_with(cp.cop.completed())?;
    if (cp.cop.used() || cp.cop_battlefields.used() || cp.key_items.promathia_used()) && !available
    {
        return Err(
            "Saved Chains of Promathia progress requires the Chains of Promathia policy; preserve save"
                .into(),
        );
    }
    // A Spire record (a win or an open fight) exists only where the Spires
    // do; a catalog without them could never resolve it.
    if cp.cop_battlefields.used() && !spires {
        return Err(
            "Saved Spire battlefields require a catalog with the Spires; preserve save".into(),
        );
    }
    // Progress past Distant Beliefs or an Ancient Vows record (a win or an
    // open fight) exists only where the chapter 2 zones do (27D); a catalog
    // without them could never have reached or resolve it.
    let vows = crate::cop_missions::ANCIENT_VOWS_BATTLEFIELD;
    if !reach.chapter_two
        && (cp.cop.completed() > crate::cop_missions::DISTANT_BELIEFS
            || cp.cop_battlefields.won(vows)
            || cp.cop_battlefields.active_index() == Some(vows))
    {
        return Err(
            "Saved Chains of Promathia chapter 2 progress requires a catalog with its zones; preserve save"
                .into(),
        );
    }
    // Progress past The Call of the Wyrmking or a chapter 3 record (a win or
    // an open fight) exists only where the chapter 3 zones do (27E).
    let three = |i: usize| crate::cop_missions::needs_chapter_three(i);
    if !reach.chapter_three
        && (cp.cop.completed() > crate::cop_missions::CALL_OF_THE_WYRMKING
            || (0..crate::battlefield::PROMATHIA.len())
                .any(|i| three(i) && cp.cop_battlefields.won(i))
            || cp.cop_battlefields.active_index().is_some_and(three))
    {
        return Err(
            "Saved Chains of Promathia chapter 3 progress requires a catalog with its zones; preserve save"
                .into(),
        );
    }
    // Progress past Sheltering Doubt or a chapter 4 record (a win or an open
    // fight) exists only where the chapter 4 zones do (27F).
    let four = |i: usize| crate::cop_missions::needs_chapter_four(i);
    if !reach.chapter_four
        && (cp.cop.completed() > crate::cop_missions::SHELTERING_DOUBT
            || (0..crate::battlefield::PROMATHIA.len())
                .any(|i| four(i) && cp.cop_battlefields.won(i))
            || cp.cop_battlefields.active_index().is_some_and(four))
    {
        return Err(
            "Saved Chains of Promathia chapter 4 progress requires a catalog with its zones; preserve save"
                .into(),
        );
    }
    // Progress past The Enduring Tumult of War or a chapter 5 record (a win
    // or an open fight) exists only where the chapter 5 zones do (27G).
    let five = |i: usize| crate::cop_missions::needs_chapter_five(i);
    if !reach.chapter_five
        && (cp.cop.completed() > crate::cop_missions::ENDURING_TUMULT
            || (0..crate::battlefield::PROMATHIA.len())
                .any(|i| five(i) && cp.cop_battlefields.won(i))
            || cp.cop_battlefields.active_index().is_some_and(five))
    {
        return Err(
            "Saved Chains of Promathia chapter 5 progress requires a catalog with its zones; preserve save"
                .into(),
        );
    }
    // 5-3's path bits or an A Century of Hardship record (a win or an open
    // fight) exist only where Louverance's zones do (27H); and the path's
    // bits must agree with each other and with the battlefield.
    use crate::mission_line::{LOUVERANCE_LEVER, LOUVERANCE_MET, LOUVERANCE_PATH};
    let century = crate::cop_missions::CENTURY_BATTLEFIELD;
    let open = cp.cop_battlefields.active_index() == Some(century);
    if !reach.louverance && (cp.cop.branches() != 0 || cp.cop_battlefields.won(century) || open) {
        return Err(
            "Saved Louverance's path progress requires a catalog with its zones; preserve save"
                .into(),
        );
    }
    let has = |bit| cp.cop.has(bit);
    // The path ends with the report to Cid, some steps after its win
    // (`crate::story_beats`).
    if (has(LOUVERANCE_LEVER) && !has(LOUVERANCE_MET))
        || (has(LOUVERANCE_PATH) && !cp.cop_battlefields.won(century))
        || ((open || cp.cop_battlefields.won(century)) && !has(LOUVERANCE_LEVER))
    {
        return Err("Saved Louverance's path disagrees with its battlefield; preserve save".into());
    }
    // Tenzen's and Ulmia's paths (27H2): their bits, a Head Wind or Flames
    // for the Dead record (a win or an open fight) and progress past 5-3
    // exist only where the three-paths capability does; and the bits must
    // be in talk order and agree with Ulmia's battlefields.
    use crate::cop_missions::{FLAMES_BATTLEFIELD, HEAD_WIND_BATTLEFIELD, THREE_PATHS};
    use crate::mission_line::{TENZEN_BITS, ULMIA_BITS, ULMIA_PATH, ULMIA_YORAN};
    let ulmia = |i: usize| crate::cop_missions::needs_ulmia(i);
    if !reach.three_paths
        && (cp.cop.branches() & (TENZEN_BITS | ULMIA_BITS) != 0
            || cp.cop.completed() > THREE_PATHS
            || (0..crate::battlefield::PROMATHIA.len())
                .any(|i| ulmia(i) && cp.cop_battlefields.won(i))
            || cp.cop_battlefields.active_index().is_some_and(ulmia))
    {
        return Err(
            "Saved Tenzen's or Ulmia's path progress requires a catalog with the three paths; preserve save"
                .into(),
        );
    }
    // Chapters 6 and 7 (27I): progress past 6-1 or a chapter 6 or 7 record
    // (a win or an open fight) exists only where their capability does.
    let late = |i: usize| crate::cop_missions::needs_chapters_six_seven(i);
    if !reach.chapters_six_seven
        && (cp.cop.completed() > crate::cop_missions::FOR_WHOM_THE_VERSE
            || (0..crate::battlefield::PROMATHIA.len())
                .any(|i| late(i) && cp.cop_battlefields.won(i))
            || cp.cop_battlefields.active_index().is_some_and(late))
    {
        return Err(
            "Saved Chains of Promathia chapter 6 or 7 progress requires a catalog with them; preserve save"
                .into(),
        );
    }
    // Chapter 8 (27J): progress past 8-1 or a chapter 8 record (a win or an
    // open fight) exists only where its capability does.
    let eight = |i: usize| crate::cop_missions::needs_chapter_eight(i);
    if !reach.chapter_eight
        && (cp.cop.completed() > crate::cop_missions::GARDEN_OF_ANTIQUITY
            || (0..crate::battlefield::PROMATHIA.len())
                .any(|i| eight(i) && cp.cop_battlefields.won(i))
            || cp.cop_battlefields.active_index().is_some_and(eight))
    {
        return Err(
            "Saved Chains of Promathia chapter 8 progress requires a catalog with its zones; preserve save"
                .into(),
        );
    }
    // 8-4 Dawn (27K): its completion or its authored-outcome record (a win
    // or an open record) exists only where the Dawn capability does.
    let dawn = crate::cop_missions::DAWN_BATTLEFIELD;
    if !reach.dawn
        && (cp.cop.completed() > crate::cop_missions::DAWN
            || cp.cop_battlefields.won(dawn)
            || cp.cop_battlefields.active_index() == Some(dawn))
    {
        return Err(
            "Saved Chains of Promathia 8-4 Dawn progress requires a catalog with the Dawn policy; preserve save"
                .into(),
        );
    }
    // 7-4's Dalham (27L): a Dalham record (a win or an open fight) exists
    // only where Bibiki Bay does; and without it a save still at 7-4 with
    // both 27I wins could never complete (r13 completes 7-4 on the second),
    // so it is refused too. A save past 7-4 without Dalham's win is valid
    // everywhere.
    let dalham = crate::cop_missions::DALHAM_BATTLEFIELD;
    let calm = crate::mission_line::CALM_BEFORE_THE_STORM;
    let fields = &cp.cop_battlefields;
    if !reach.bibiki()
        && (fields.won(dalham)
            || fields.active_index() == Some(dalham)
            || (cp.cop.completed() == calm
                && fields.won(crate::cop_missions::BOGGELMANN_BATTLEFIELD)
                && fields.won(crate::cop_missions::CRYPTONBERRY_BATTLEFIELD)))
    {
        return Err(
            "Saved Chains of Promathia 7-4 Dalham progress requires a catalog with Bibiki Bay; preserve save"
                .into(),
        );
    }
    // 5-1's Nunyunuwi (27O): a Nunyunuwi record (a win or an open fight)
    // exists only where Pso'Xja's extended shape does. A save past 5-1
    // without his win is valid everywhere; one still at 5-1 never holds it.
    let nunyunuwi = crate::cop_missions::NUNYUNUWI_BATTLEFIELD;
    if !reach.psoxja() && (fields.won(nunyunuwi) || fields.active_index() == Some(nunyunuwi)) {
        return Err(
            "Saved Chains of Promathia 5-1 Nunyunuwi progress requires a catalog with Pso'Xja's extended shape; preserve save"
                .into(),
        );
    }
    // 8-4 Dawn's fight (27Q): its record (a win or an open fight) exists
    // only where Empyreal Paradox does. A completed Dawn holds exactly one
    // of its two wins (both are late battlefields), and an open fight is
    // never beside an authored win. Dawn goes on after its win
    // (`crate::story_beats`), which may be held while it does.
    let paradox = crate::cop_missions::PARADOX_BATTLEFIELD;
    if !reach.paradox() && (fields.won(paradox) || fields.active_index() == Some(paradox)) {
        return Err(
            "Saved Chains of Promathia 8-4 Dawn fight progress requires a catalog with Empyreal Paradox; preserve save"
                .into(),
        );
    }
    let dawn_wins = usize::from(fields.won(dawn)) + usize::from(fields.won(paradox));
    if (cp.cop.completed() > crate::cop_missions::DAWN && dawn_wins != 1)
        || (cp.cop.completed() == crate::cop_missions::DAWN && dawn_wins > 1)
        || (cp.cop.completed() < crate::cop_missions::DAWN && dawn_wins != 0)
    {
        return Err("Saved 8-4 Dawn wins disagree with its completion; preserve save".into());
    }
    let touched = |i| fields.won(i) || fields.active_index() == Some(i);
    if !crate::cop_missions::path_bits_in_order(cp.cop.branches())
        || (touched(HEAD_WIND_BATTLEFIELD) && !has(ULMIA_YORAN))
        || (touched(FLAMES_BATTLEFIELD) && !fields.won(HEAD_WIND_BATTLEFIELD))
        // The path ends with the report to Cid after its last win.
        || (has(ULMIA_PATH) && !fields.won(FLAMES_BATTLEFIELD))
    {
        return Err(
            "Saved three paths disagree with their talks or battlefields; preserve save".into(),
        );
    }
    Ok(())
}
