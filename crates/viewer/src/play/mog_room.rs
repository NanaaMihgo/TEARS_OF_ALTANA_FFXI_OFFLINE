//! The pages of the room moogle's menu that see to the room itself: the
//! furniture, the flowerpots and the delivery box (`world_core::mog_room`).
//! The host holds the rules; this module asks and shows.
//!
//! A piece is set up where the player looks: it stands on the floor in front
//! of them (a small one on the table there, a wall piece on the wall they
//! face), its front to the player.
use super::*;
use ui::game::ServiceChoice;
use world_core::authority::{Care, MogHouseCommand};
use world_core::crafting::item_name;
use world_core::gardening::{self, Plant, Stage};
use world_core::mog_room::{furnishing, Place};

/// Rows one page shows at most (a row's id is a byte).
const MAX_ROWS: usize = 250;
/// How far in front of the player's feet a piece's near edge stands, cm.
const AHEAD: f32 = 60.;
/// ENGINE: how high the middle of a piece on a wall hangs, m (the longest
/// banner then ends just over the floor).
const HANGS: f32 = 2.3;
/// How far a wall may be to hang a piece on it, m.
const TO_WALL: f32 = 12.;

/// The open page.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    Moogle,
    Furniture,
    /// What is held, to set up.
    SetUp,
    /// The piece set up at this index.
    Piece(u8),
    Pots,
    Pot(u8),
    Delivery,
    /// Choose what to send to this person.
    Send(u8),
    /// How many of the item (0: gil).
    Count(u8, u16),
}
impl Page {
    fn parent(self) -> Self {
        match self {
            Self::Moogle | Self::Furniture | Self::Pots | Self::Delivery => Self::Moogle,
            Self::SetUp | Self::Piece(_) => Self::Furniture,
            Self::Pot(_) => Self::Pots,
            Self::Send(_) => Self::Delivery,
            Self::Count(to, _) => Self::Send(to),
        }
    }
}

/// What a row does.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Act {
    Open(Page),
    SetUp(u16),
    MoveHere(u8),
    Turn(u8),
    PutAway(u8),
    Garden(u8, Care),
    Send(u8, u16, u32),
    Take(u8, u32),
    Recall(u32),
}

/// A number with commas.
fn grouped(n: u32) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

fn goods(item: u16, count: u32) -> String {
    match (item, count) {
        (0, n) => format!("{} gil", grouped(n)),
        (item, 1) => item_name(item),
        (item, n) => format!("{n} {}", item_name(item)),
    }
}

/// The quarter turn whose front (+z) looks along `yaw`.
fn quarter(yaw: f32) -> u8 {
    (yaw / std::f32::consts::FRAC_PI_2).round().rem_euclid(4.) as u8 % 4
}

/// A play time in words.
fn soon(ticks: u64) -> String {
    match ticks / 3600 {
        0 => "less than a minute".into(),
        1 => "a minute".into(),
        n @ 2..=90 => format!("{n} minutes"),
        n => format!("{} hours", (n + 30) / 60),
    }
}

impl PlayState {
    /// Where the piece `item` would stand before the player: cm and quarter
    /// turns.
    fn furniture_spot(&self, item: u16) -> Option<([i16; 3], u8)> {
        let room = self.room()?;
        let f = furnishing(item)?;
        let ahead = Vec3::new(room.heading.sin(), 0., room.heading.cos());
        // Its front looks back at the player.
        let turn = quarter(room.heading + std::f32::consts::PI);
        let cm = |v: f32| (v * 100.).round() as i16;
        if f.place == Place::Wall {
            let from = room.position + Vec3::Y * 1.2;
            let at = room.collision.segment_hit(from, from + ahead * TO_WALL)? * TO_WALL;
            let p = room.position + ahead * (at - 0.02).max(0.) + Vec3::Y * HANGS;
            return Some(([cm(p.x), cm(p.y), cm(p.z)], turn));
        }
        let deep = f32::from(f.size.0.max(f.size.1)) * 25.;
        let p = room.position + ahead * ((AHEAD + deep) / 100.);
        let floor = room
            .collision
            .ground(Vec2::new(p.x, p.z), room.position.y + 0.6)?;
        let mut at = [cm(p.x), cm(floor.height), cm(p.z)];
        if f.place == Place::Table {
            if let Some(top) = self.mog_room.surface(at[0], at[2]) {
                at[1] = top;
            }
        }
        Some((at, turn))
    }
    /// The rows of the page, each with what it does.
    fn page_rows(&self, page: Page) -> Vec<(String, Option<&'static str>, Act)> {
        let no_room = "The room is not drawn";
        match page {
            Page::Moogle => Vec::new(),
            Page::Furniture => std::iter::once((
                "Set up furniture".to_owned(),
                self.furniture_held()
                    .is_empty()
                    .then_some("You hold no furniture"),
                Act::Open(Page::SetUp),
            ))
            .chain(
                self.mog_room
                    .placed
                    .iter()
                    .enumerate()
                    .map(|(i, p)| (item_name(p.item), None, Act::Open(Page::Piece(i as u8)))),
            )
            .collect(),
            Page::SetUp => self
                .furniture_held()
                .into_iter()
                .map(|(item, n)| {
                    let blocker = match self.furniture_spot(item) {
                        None if self.room().is_none() => Some(no_room),
                        None => Some("There is no place for it there"),
                        Some((at, turn)) => self.furnish_blocker(item, at, turn),
                    };
                    (goods(item, n.into()), blocker, Act::SetUp(item))
                })
                .collect(),
            Page::Piece(i) => {
                let Some(piece) = self.mog_room.placed.get(usize::from(i)) else {
                    return Vec::new();
                };
                let at = usize::from(i);
                let check = |spot: Option<([i16; 3], u8)>| match spot {
                    None => Some("There is no place for it there"),
                    Some((at_, turn)) => self.mog_room.blocker(
                        &world_core::mog_room::Placed {
                            at: at_,
                            turn,
                            ..*piece
                        },
                        Some(at),
                    ),
                };
                let mut rows = vec![
                    (
                        "Move it here".to_owned(),
                        check(self.furniture_spot(piece.item)),
                        Act::MoveHere(i),
                    ),
                    (
                        "Turn it".to_owned(),
                        check(Some((piece.at, (piece.turn + 1) % 4))),
                        Act::Turn(i),
                    ),
                    (
                        "Put it away".to_owned(),
                        piece.pot.is_some().then_some("Something grows in it"),
                        Act::PutAway(i),
                    ),
                ];
                if furnishing(piece.item).is_some_and(|f| f.pot()) {
                    rows.push(("See to the plant".into(), None, Act::Open(Page::Pot(i))));
                }
                rows
            }
            Page::Pots => self
                .mog_room
                .placed
                .iter()
                .enumerate()
                .filter(|(_, p)| furnishing(p.item).is_some_and(|f| f.pot()))
                .map(|(i, p)| {
                    let state = match p.pot {
                        None => "empty",
                        Some(pot) if pot.stage == Stage::Ripe => "ripe",
                        Some(pot) if pot.stage == Stage::Wilted => "wilted",
                        Some(pot) if pot.takes_crystal() => "could use a crystal",
                        Some(_) => "growing",
                    };
                    (
                        format!("{} ({state})", item_name(p.item)),
                        None,
                        Act::Open(Page::Pot(i as u8)),
                    )
                })
                .collect(),
            Page::Pot(i) => {
                let Some(piece) = self.mog_room.placed.get(usize::from(i)) else {
                    return Vec::new();
                };
                let row = |label: String, care| {
                    (label, self.garden_blocker(i, care), Act::Garden(i, care))
                };
                match piece.pot {
                    None => (0..=u16::MAX)
                        .filter(|id| Plant::of_seed(*id).is_some() && self.fish_held(*id) > 0)
                        .map(|id| row(format!("Plant {}", item_name(id)), Care::Give(id)))
                        .collect(),
                    Some(pot) => {
                        let mut rows = vec![row("Look at the plant".into(), Care::Examine)];
                        if pot.takes_crystal() {
                            rows.extend(
                                (4096..4104).filter(|id| self.fish_held(*id) > 0).map(|id| {
                                    row(format!("Give {}", item_name(id)), Care::Give(id))
                                }),
                            );
                        }
                        rows.push(row("Harvest".into(), Care::Harvest));
                        rows.push(row("Throw the plant away".into(), Care::Clear));
                        rows
                    }
                }
            }
            Page::Delivery => {
                let post = self.post.clone();
                let mut rows: Vec<_> = self
                    .mog_room
                    .waiting(&post)
                    .filter_map(|(who, p)| {
                        let from = post.people.iter().position(|q| q == who)?;
                        Some((
                            format!("Take {} from {}", goods(p.item, p.count), who.name),
                            None,
                            Act::Take(from as u8, p.id),
                        ))
                    })
                    .collect();
                rows.extend(post.people.iter().enumerate().map(|(i, who)| {
                    (
                        format!("Send to {}", who.name),
                        (self.mog_room.sent.len() >= world_core::mog_room::MAX_SENT)
                            .then_some("The delivery box is full"),
                        Act::Open(Page::Send(i as u8)),
                    )
                }));
                rows.extend(self.mog_room.sent.iter().map(|s| {
                    let to = post
                        .people
                        .iter()
                        .find(|q| q.profile == s.to)
                        .map_or("someone gone", |q| q.name.as_str());
                    (
                        format!("Take back {} for {to}", goods(s.item, s.count)),
                        None,
                        Act::Recall(s.id),
                    )
                }));
                rows
            }
            Page::Send(to) => std::iter::once((
                format!("Gil ({})", grouped(self.wallet.gil())),
                (self.wallet.gil() == 0).then_some("You have no gil"),
                Act::Open(Page::Count(to, 0)),
            ))
            .chain(self.sendable().into_iter().map(|(item, n)| {
                (
                    goods(item, n.into()),
                    world_core::mog_room::undeliverable(item),
                    Act::Open(Page::Count(to, item)),
                )
            }))
            .collect(),
            Page::Count(to, item) => {
                let (held, steps): (u32, &[u32]) = match item {
                    0 => (self.wallet.gil(), &[100, 1000, 10_000, 100_000, 1_000_000]),
                    item => (self.fish_held(item).into(), &[1, 12, 99]),
                };
                let mut counts: Vec<u32> = steps.iter().copied().filter(|n| *n < held).collect();
                counts.push(held);
                counts
                    .into_iter()
                    .map(|n| {
                        (
                            goods(item, n),
                            self.parcel_blocker(to, item, n),
                            Act::Send(to, item, n),
                        )
                    })
                    .collect()
            }
        }
    }
    /// What the character holds, for the delivery box: item id and count,
    /// equipped copies left out.
    fn sendable(&self) -> Vec<(u16, u16)> {
        let mut ids: Vec<u16> = self
            .inventory
            .stacks
            .iter()
            .filter_map(|s| s.item)
            .filter_map(|i| u16::try_from(i as u32).ok())
            .chain(self.crafts.satchel_held().into_iter().map(|(id, _)| id))
            .collect();
        ids.sort_unstable();
        ids.dedup();
        ids.into_iter()
            .map(|id| (id, self.fish_held(id)))
            .filter(|(_, n)| *n > 0)
            .take(MAX_ROWS - 1)
            .collect()
    }
    /// The rows the menu shows.
    pub(super) fn page_choices(&self, page: Page) -> Vec<ServiceChoice> {
        self.page_rows(page)
            .into_iter()
            .take(MAX_ROWS)
            .enumerate()
            .map(|(i, (label, blocker, _))| ServiceChoice {
                item: None,
                id: i as u8,
                label,
                blocker: blocker.map(str::to_owned),
            })
            .collect()
    }
    /// The page's title and lines.
    pub(super) fn page_text(&self, page: Page) -> (&'static str, Vec<String>) {
        let now = self.clock.ticks();
        let person = |to: u8| {
            self.post
                .people
                .get(usize::from(to))
                .map_or_else(String::new, |p| p.name.clone())
        };
        match page {
            Page::Moogle => ("Moogle", Vec::new()),
            Page::Furniture => (
                "Furniture",
                vec![format!(
                    "{} of {} pieces set up.",
                    self.mog_room.placed.len(),
                    world_core::mog_room::MAX_PLACED
                )],
            ),
            Page::SetUp => (
                "Set up furniture",
                vec!["It will stand right in front of you.".into()],
            ),
            Page::Piece(i) => (
                "Furniture",
                self.mog_room
                    .placed
                    .get(usize::from(i))
                    .map(|p| item_name(p.item))
                    .into_iter()
                    .collect(),
            ),
            Page::Pots => (
                "Flowerpots",
                vec![if self.page_rows(Page::Pots).is_empty() {
                    "No flowerpot is set up. Furniture sets one up.".into()
                } else {
                    "Which plant shall we see to, kupo?".into()
                }],
            ),
            Page::Pot(i) => (
                "Flowerpot",
                match self.mog_room.placed.get(usize::from(i)).and_then(|p| p.pot) {
                    None => vec!["The flowerpot is empty. It takes seeds.".into()],
                    Some(pot) => std::iter::once(pot.line())
                        .chain(
                            pot.plain_time_left(now)
                                .map(|t| format!("It changes again in {}.", soon(t))),
                        )
                        .collect(),
                },
            ),
            Page::Delivery => (
                "Delivery box",
                vec![if self.post.people.is_empty() {
                    "You have no other character to send to.".into()
                } else {
                    "Parcels travel between your own characters.".into()
                }],
            ),
            Page::Send(to) => (
                "Delivery box",
                vec![format!("Send what to {}?", person(to))],
            ),
            Page::Count(to, _) => (
                "Delivery box",
                vec![format!("How much for {}?", person(to))],
            ),
        }
    }
    /// Go back a page; `false`: this was the first one.
    pub(super) fn page_back(&mut self) -> bool {
        if self.room_page == Page::Moogle {
            return false;
        }
        self.room_page = self.room_page.parent();
        self.room_menu = Some(0);
        true
    }
    pub(super) fn open_page(&mut self, page: Page) {
        self.room_page = page;
        self.room_menu = Some(0);
    }
    /// Do what row `index` of the page says.
    pub(super) fn page_action(&mut self, page: Page, index: usize) -> bool {
        let Some((_, blocker, act)) = self.page_rows(page).get(index).cloned() else {
            return false;
        };
        if let Some(reason) = blocker {
            self.set_notice(Some(reason.into()));
            return false;
        }
        let ask = |intent| Command::MogHouse(intent);
        let (command, said, next) = match act {
            Act::Open(page) => {
                self.notice = None;
                self.open_page(page);
                return true;
            }
            Act::SetUp(item) => {
                let Some((at, turn)) = self.furniture_spot(item) else {
                    return false;
                };
                (
                    MogHouseCommand::Furnish { item, at, turn },
                    format!("You set up: {}.", item_name(item)),
                    Page::Furniture,
                )
            }
            Act::MoveHere(piece) => {
                let Some((at, turn)) = self
                    .mog_room
                    .placed
                    .get(usize::from(piece))
                    .and_then(|p| self.furniture_spot(p.item))
                else {
                    return false;
                };
                (
                    MogHouseCommand::Rearrange { piece, at, turn },
                    "Moved.".into(),
                    page,
                )
            }
            Act::Turn(piece) => {
                let Some(p) = self.mog_room.placed.get(usize::from(piece)) else {
                    return false;
                };
                (
                    MogHouseCommand::Rearrange {
                        piece,
                        at: p.at,
                        turn: (p.turn + 1) % 4,
                    },
                    "Turned.".into(),
                    page,
                )
            }
            Act::PutAway(piece) => (
                MogHouseCommand::PutAway(piece),
                "You put it away.".into(),
                Page::Furniture,
            ),
            Act::Garden(piece, care) => {
                let pot = self.mog_room.placed.get(usize::from(piece));
                let said = match care {
                    Care::Examine => "You look the plant over.".to_owned(),
                    Care::Give(item) if gardening::crystal_element(item).is_some() => {
                        format!("The moogle gives the plant: {}.", item_name(item))
                    }
                    Care::Give(item) => format!("The moogle plants: {}.", item_name(item)),
                    Care::Harvest => pot
                        .and_then(|p| p.pot?.harvest())
                        .map_or_else(String::new, |(item, n)| {
                            format!("Harvested: {}.", goods(item, n.into()))
                        }),
                    Care::Clear => "The plant is thrown away.".into(),
                };
                (MogHouseCommand::Garden { piece, care }, said, page)
            }
            Act::Send(to, item, count) => (
                MogHouseCommand::SendParcel { to, item, count },
                format!("Sent: {}.", goods(item, count)),
                Page::Delivery,
            ),
            Act::Take(from, id) => (
                MogHouseCommand::TakeParcel { from, id },
                "The parcel is yours.".into(),
                page,
            ),
            Act::Recall(id) => (
                MogHouseCommand::RecallParcel(id),
                "The parcel comes back to you.".into(),
                page,
            ),
        };
        let done = self.command(ask(command));
        if done {
            if matches!(
                command,
                MogHouseCommand::Furnish { .. }
                    | MogHouseCommand::Garden {
                        care: Care::Harvest,
                        ..
                    }
            ) {
                self.moogle_cue.set(Some(asset_cache::mog_moogle::JOY));
            }
            self.open_page(next);
            self.set_notice(Some(said));
        } else {
            self.set_notice(Some("There is no room for that.".into()));
        }
        done
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_turns_and_times_read_well() {
        assert_eq!(grouped(1_234_567), "1,234,567");
        assert_eq!(grouped(100), "100");
        assert_eq!(goods(0, 1000), "1,000 gil");
        use std::f32::consts::PI;
        assert_eq!(
            [0., PI / 2., PI, -PI / 2., 2. * PI].map(quarter),
            [0, 1, 2, 3, 0]
        );
        assert_eq!(soon(100), "less than a minute");
        assert_eq!(soon(3600 * 45), "45 minutes");
        assert_eq!(soon(3600 * 150), "3 hours");
    }

    #[test]
    fn every_page_leads_back_to_the_moogle() {
        for page in [
            Page::SetUp,
            Page::Piece(3),
            Page::Pot(1),
            Page::Count(0, 5),
            Page::Delivery,
        ] {
            let mut at = page;
            let mut steps = 0;
            while at != Page::Moogle {
                at = at.parent();
                steps += 1;
            }
            assert!(steps <= 3);
        }
    }
}
