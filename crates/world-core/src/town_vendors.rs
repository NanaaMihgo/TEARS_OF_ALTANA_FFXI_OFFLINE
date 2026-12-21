//! Town shopkeepers (re705, re707): owned zone entities that keep the
//! towns' shops, added by the authority to their zone's areas outside the
//! area's population identity (like `nation_events::area_npcs`), each with a
//! session shop.
//!
//! The table is `content/npc/town-shops.tsv`. Identity is owned data: each
//! row's entity id and name are a row of the zone's owned entity-name table
//! (checked by `asset_cache::area`'s owned test). Which entity keeps which
//! shop is cited per row: the shopkeeper's own owned event or message where
//! one exists (re705), the owned shop door entity of the building
//! (`Door:Helbort's Blades`), and otherwise general knowledge of the
//! original game (`lore:`), as the look table does.
//!
//! Placement is ENGINE-AUTHORED server data, not carried by the client files
//! (re707, re710): a standing point, facing and customer spot per
//! shopkeeper, behind a counter of the shop it keeps. The walkable collision
//! has no counters; the zone's drawn mesh does (the shop interiors are the
//! zone's sub-area models), so the spots were chosen on both
//! (`town_shop_survey behind`, `shops`) and are checked against both
//! (`asset_cache::area` owned test: standable floor, the customer spot in
//! talk range and sight on the zone's walkable network, a level drawn
//! counter between them, neither body inside a drawn shape). The authority
//! still checks each point on the loaded area's collision. re750: a
//! shopkeeper with a LandSandBoat row (`lsb_npcs`) stands at that retail
//! spot first, facing its retail way, when it stands on the collision; the
//! authored counter spot is the fallback. A row without a
//! point, or whose point does not stand there, falls back to the
//! spawn-relative "market ring" (re705). The talk/buy range stays the
//! engine's 2.5 m (`shop_range_blocker`; re750: 6.0 for the shopkeepers at
//! their retail spots, `lsb_npcs::talk_reach`): the client files do not carry the
//! server's range, and every counter fits within it.
//!
//! Stock and prices are never new: a shopkeeper sells the subset of the
//! area's published supplier stock (`area_shop`) in its category, or, where
//! the area has no published supplier rows of that category, the same
//! category of the engine's existing authored catalogs (medicine remedies,
//! progression armor and weapons, the complete magic scroll catalog). A
//! shopkeeper LandSandBoat gives a stock of its own (`lsb_shops`) sells that
//! too, where the engine has the item. The existing catalog gates of `shop_trade_blocker` (magic upgrades, gear
//! rules, medicine) still decide what may be bought. The session shop is not
//! saved; trades change only the saved bag and wallet.
use crate::area_shop::Offer;
use crate::inventory::Item;
use glam::Vec3;
use std::sync::OnceLock;

/// The authored table (`content/npc/town-shops.tsv`).
pub const SOURCE: &str = include_str!("../content/npc/town-shops.tsv");

/// What a shopkeeper sells.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stock {
    /// Weapons and ammunition (item ids 16384-19999).
    Weapons,
    /// Armor (item ids 10240-16383).
    Armor,
    /// Headgear only.
    Hats,
    /// Medicine and other non-equipment supplies, never scrolls.
    Sundries,
    /// White and black magic scrolls (a shop selling both).
    Magic,
    /// White magic scrolls (spells 1-143: item ids 4609-4751).
    WhiteMagic,
    /// Black magic scrolls (spells 144-287: item ids 4752-4895).
    BlackMagic,
}

/// An engine-authored standing point and facing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    /// Feet position (world frame).
    pub position: Vec3,
    /// Facing heading in radians (`atan2(dx, dz)` of the facing direction,
    /// as the viewer's NPC transform reads it).
    pub heading: f32,
    /// re710: the shopkeeper stands behind a drawn counter (`counter`), the
    /// customer on its far side; else (`open`) at an open shop front.
    pub behind_counter: bool,
    /// re710: where a customer stands to talk and buy (x, z on the
    /// shopkeeper's floor), checked by `asset_cache::area`'s owned test.
    pub customer: glam::Vec2,
}

/// One town shopkeeper.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vendor {
    /// Zone (area ordinal).
    pub zone: u16,
    /// Owned entity id `0x01000000 | zone << 12 | index`.
    pub id: u32,
    /// The owned entity name.
    pub name: &'static str,
    pub stock: Stock,
    /// The shop it keeps (an owned door name where there is one).
    pub shop: &'static str,
    /// Engine-authored counter spot; `None` stands on the market ring.
    pub spot: Option<Spot>,
    /// The evidence that this entity keeps the shop.
    pub evidence: &'static str,
}

impl Stock {
    fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "weapons" => Self::Weapons,
            "armor" => Self::Armor,
            "hats" => Self::Hats,
            "sundries" => Self::Sundries,
            "magic" => Self::Magic,
            "white-magic" => Self::WhiteMagic,
            "black-magic" => Self::BlackMagic,
            _ => return None,
        })
    }
}

fn parse_row(line: &'static str) -> Result<Vendor, String> {
    let f: Vec<&'static str> = line.split('\t').collect();
    let [zone, index, name, stock, shop, x, y, z, heading, stand, cx, cz, evidence] = f[..] else {
        return Err(format!("town-shops row needs 13 columns: {line}"));
    };
    let zone: u16 = zone.parse().map_err(|_| format!("zone: {line}"))?;
    let index = u32::from_str_radix(index, 16).map_err(|_| format!("index: {line}"))?;
    if index == 0 || index > 0xfff || name.is_empty() || evidence.is_empty() || shop.is_empty() {
        return Err(format!("town-shops row: {line}"));
    }
    let stock = Stock::parse(stock).ok_or(format!("stock: {line}"))?;
    let spot = if [x, y, z, heading, stand, cx, cz] == ["-"; 7] {
        None
    } else {
        let behind_counter = match stand {
            "counter" => true,
            "open" => false,
            _ => return Err(format!("stand: {line}")),
        };
        let n = |s: &str| {
            s.parse::<f32>()
                .ok()
                .filter(|v| v.is_finite())
                .ok_or(format!("spot: {line}"))
        };
        let degrees = n(heading)?;
        if !(-180.0..=180.0).contains(&degrees) {
            return Err(format!("heading: {line}"));
        }
        Some(Spot {
            position: Vec3::new(n(x)?, n(y)?, n(z)?),
            heading: degrees.to_radians(),
            behind_counter,
            customer: glam::Vec2::new(n(cx)?, n(cz)?),
        })
    };
    Ok(Vendor {
        zone,
        id: 0x0100_0000 | u32::from(zone) << 12 | index,
        name,
        stock,
        shop,
        spot,
        evidence,
    })
}

/// Parse the authored table (comments and blank lines skipped).
pub fn parse(source: &'static str) -> Result<Vec<Vendor>, String> {
    let rows: Vec<Vendor> = source
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
        .map(parse_row)
        .collect::<Result<_, _>>()?;
    for (i, v) in rows.iter().enumerate() {
        if rows[..i].iter().any(|w| w.id == v.id) {
            return Err(format!("duplicate town shopkeeper {}", v.name));
        }
    }
    Ok(rows)
}

/// Every town shopkeeper the engine adds, in table order.
pub fn vendors() -> &'static [Vendor] {
    static TABLE: OnceLock<Vec<Vendor>> = OnceLock::new();
    TABLE.get_or_init(|| parse(SOURCE).expect("authored town-shops.tsv"))
}

/// The shopkeepers of one zone, in table order.
pub fn area_vendors(zone: u16) -> impl Iterator<Item = &'static Vendor> {
    vendors().iter().filter(move |v| v.zone == zone)
}

/// The shopkeeper with this entity id.
pub fn vendor_for(id: u32) -> Option<&'static Vendor> {
    vendors().iter().find(|v| v.id == id)
}

fn is_head(item: Item) -> bool {
    crate::loadout::definition(item)
        .is_some_and(|a| a.slots & (1 << crate::loadout::Slot::Head as u8) != 0)
}

impl Stock {
    /// Whether an offered item belongs to this category.
    pub fn sells(self, item: Item) -> bool {
        let id = item as u32;
        let weapon = (16384..=19999).contains(&id);
        let armor = (10240..=16383).contains(&id);
        let scroll = item.real_scroll().is_some();
        match self {
            Self::Weapons => weapon,
            Self::Armor => armor,
            Self::Hats => armor && is_head(item),
            Self::Sundries => !weapon && !armor && !scroll,
            Self::Magic => scroll && (4609..=4895).contains(&id),
            Self::WhiteMagic => scroll && (4609..=4751).contains(&id),
            Self::BlackMagic => scroll && (4752..=4895).contains(&id),
        }
    }
    /// Short page and menu wording.
    pub fn label(self) -> &'static str {
        match self {
            Self::Weapons => "Weapons",
            Self::Armor => "Armor",
            Self::Hats => "Hats",
            Self::Sundries => "Sundries",
            Self::Magic => "Magic",
            Self::WhiteMagic => "White Magic",
            Self::BlackMagic => "Black Magic",
        }
    }
}

/// The engine's existing authored catalog of a category, for an area with no
/// published supplier rows of it.
fn fallback(stock: Stock) -> Vec<Offer> {
    match stock {
        Stock::Sundries => {
            let mut out: Vec<Offer> = crate::medicine::DAMAGE_ITEMS
                .iter()
                .map(|i| crate::medicine::remedy_offer(*i))
                .collect();
            out.push(crate::medicine::offer());
            out
        }
        Stock::Armor | Stock::Hats => crate::progression_armor::offers().unwrap_or_default(),
        Stock::Weapons => crate::progression_weapons::offers().unwrap_or_default(),
        Stock::Magic | Stock::WhiteMagic | Stock::BlackMagic => crate::complete_magic::offers(),
    }
}

/// A shopkeeper's offers: the category's buyable rows of the area's
/// published supplier stock, else of the engine's authored catalog. Resale
/// prices stay exactly as published.
pub fn offers(stock: Stock, supplier: Option<&crate::area_shop::Definition>) -> Vec<Offer> {
    let pick = |offers: &[Offer]| -> Vec<Offer> {
        offers
            .iter()
            .copied()
            .filter(|o| o.buy > 0 && stock.sells(o.item))
            .collect()
    };
    let published = supplier.map(|s| pick(s.offers())).unwrap_or_default();
    if published.is_empty() {
        pick(&fallback(stock))
    } else {
        published
    }
}

/// Whether an authored spot stands on this collision: ground within 0.3 m of
/// its height (nothing over it within 1.6 m), standable for a body.
pub fn spot_stands(collision: &crate::collision::CollisionWorld, spot: &Spot) -> bool {
    let p = spot.position;
    collision
        .ground(glam::Vec2::new(p.x, p.z), p.y + 0.3)
        .is_some_and(|g| (g.height - p.y).abs() <= 0.3 && g.normal.y > 0.85)
        && collision.can_stand(p, 0.3)
        && collision
            .segment_hit(p + Vec3::Y * 0.4, p + Vec3::Y * 1.6)
            .is_none()
}

/// The drawn-shape world (re710): every triangle of the zone's drawn mesh,
/// both ways up, so `ground` finds a drawn surface whatever its winding. The
/// shop counters stand only in the drawn mesh; the collision has none.
pub fn drawn_world(
    triangles: impl IntoIterator<Item = [[f32; 3]; 3]>,
) -> crate::collision::CollisionWorld {
    crate::collision::CollisionWorld::new(
        triangles
            .into_iter()
            .flat_map(|[a, b, c]| [[a, b, c], [a, c, b]]),
    )
}

/// How far above these feet the highest drawn surface within body height
/// (0.25-1.9 m) stands, or `None` when nothing drawn is there.
pub fn drawn_rise(drawn: &crate::collision::CollisionWorld, feet: Vec3) -> Option<f32> {
    drawn
        .ground(glam::Vec2::new(feet.x, feet.z), feet.y + 1.9)
        .map(|g| g.height - feet.y)
        .filter(|rise| *rise > 0.25)
}

/// The rise of a drawn shop counter's top over the floor.
pub const COUNTER_RISE: std::ops::RangeInclusive<f32> = 0.6..=1.5;

/// Whether a body standing here (`radius` around the feet) is clear of every
/// drawn shape within body height: not inside a counter, shelf or crate.
pub fn drawn_clear(drawn: &crate::collision::CollisionWorld, feet: Vec3, radius: f32) -> bool {
    std::iter::once(Vec3::ZERO)
        .chain((0..8).map(|k| {
            let a = std::f32::consts::TAU * k as f32 / 8.;
            Vec3::new(a.cos(), 0., a.sin()) * radius
        }))
        .all(|d| drawn_rise(drawn, feet + d).is_none())
}

/// Whether a drawn counter stands between a shopkeeper and a customer: along
/// the line between them (sampled every 0.1 m) the drawn floor is either clear
/// or a level counter top (`COUNTER_RISE` over the shopkeeper's floor, all
/// within 0.2 m of one height: not a ramp), with at least 0.2 m of counter,
/// and nothing else drawn in the way.
pub fn across_counter(
    drawn: &crate::collision::CollisionWorld,
    keeper: Vec3,
    customer: Vec3,
) -> bool {
    let span = customer - keeper;
    let n = (span.length() / 0.1).ceil() as usize;
    let (mut low, mut high) = (f32::MAX, f32::MIN);
    let mut tops = Vec::new();
    for k in 1..n {
        let p = keeper + span * (k as f32 / n as f32);
        let feet = Vec3::new(p.x, keeper.y, p.z);
        match drawn_rise(drawn, feet) {
            None => {}
            Some(rise) if COUNTER_RISE.contains(&rise) => {
                (low, high) = (low.min(rise), high.max(rise));
                tops.push((feet, rise));
            }
            Some(_) => return false,
        }
    }
    if tops.len() < 2 || high - low > 0.2 {
        return false;
    }
    // A counter, not a crate or stool: its top runs on at the same height at
    // least 1.2 m across the line, through the middle of the crossing.
    let (mid, top) = tops[tops.len() / 2];
    let across = Vec3::new(-span.z, 0., span.x).normalize_or_zero();
    let run = |sign: f32| {
        (1..=10)
            .take_while(|k| {
                drawn_rise(drawn, mid + across * (sign * 0.1 * *k as f32))
                    .is_some_and(|r| (r - top).abs() <= 0.2)
            })
            .count()
    };
    run(1.) + run(-1.) + 1 >= 12
}

/// The shopkeeper's counter spot on this collision, when its authored point
/// stands there and keeps 0.8 m from every taken position.
pub fn counter(
    collision: &crate::collision::CollisionWorld,
    v: &Vendor,
    taken: &[Vec3],
) -> Option<Vec3> {
    let spot = v.spot?;
    (spot_stands(collision, &spot) && taken.iter().all(|t| t.distance(spot.position) >= 0.8))
        .then_some(spot.position)
}

/// The spawn-relative market ring: 7-10.5 m from the arrival point, on ground
/// within 0.5 m of its height (never a ledge or wall top), in sight of it and at least 1.5 m from every
/// taken position. `None` when no ring point fits.
pub fn placement(
    collision: &crate::collision::CollisionWorld,
    spawn: glam::Vec3,
    slot: usize,
    taken: &[glam::Vec3],
) -> Option<glam::Vec3> {
    for radius in [8.0f32, 9.5, 7.0, 10.5] {
        for k in 0..24 {
            let a = std::f32::consts::TAU * ((slot % 8) as f32 / 8. + k as f32 / 24.) + 1.1;
            let xz = glam::Vec2::new(spawn.x + radius * a.cos(), spawn.z + radius * a.sin());
            let Some(hit) = collision.ground(xz, spawn.y + 0.5) else {
                continue;
            };
            if (hit.height - spawn.y).abs() > 0.5 {
                continue;
            }
            let p = glam::Vec3::new(xz.x, hit.height, xz.y);
            let up = glam::Vec3::Y;
            if collision.segment_hit(spawn + up, p + up).is_some()
                || taken.iter().any(|t| t.distance(p) < 1.5)
            {
                continue;
            }
            return Some(p);
        }
    }
    None
}

/// The heading a shopkeeper standing at `position` faces: its authored
/// facing when it stands at its counter spot.
pub fn heading_at(id: u32, position: Vec3) -> Option<f32> {
    vendor_for(id)
        .and_then(|v| v.spot)
        .filter(|s| s.position.distance(position) < 0.05)
        .map(|s| s.heading)
}

/// The shopkeeper's conversation page.
pub fn pages(v: &Vendor) -> Vec<String> {
    vec![format!(
        "Welcome to {}! {} for sale. Choose Shop to buy, or to sell what you no longer need.",
        v.shop,
        v.stock.label()
    )]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vendors_are_unique_rows_with_evidence() {
        let all = vendors();
        for (i, v) in all.iter().enumerate() {
            assert_eq!(v.id >> 12, 0x1000 | u32::from(v.zone), "{}", v.name);
            assert!(!v.evidence.is_empty() && !v.name.is_empty());
            assert!(all[..i].iter().all(|w| w.id != v.id), "{}", v.name);
            // A shopkeeper is never also a mission NPC the authority adds.
            assert!(
                crate::nation_events::area_npcs(v.zone)
                    .iter()
                    .all(|n| n.id != v.id),
                "{}",
                v.name
            );
            // Every shopkeeper sells something from the existing catalogs.
            assert!(!offers(v.stock, None).is_empty(), "{}", v.name);
            // Every shopkeeper has a look row.
            assert!(
                crate::npc_look::look(v.id).is_some(),
                "{} has no look",
                v.name
            );
        }
        assert_eq!(vendor_for(0x010e_6039).unwrap().name, "Helbort");
        // The re705 eight keep their owned evidence.
        for (id, name) in [
            (0x010e_6039, "Helbort"),
            (0x010e_6037, "Ostalie"),
            (0x010e_605a, "Rosel"),
            (0x010e_6035, "Taumila"),
            (0x010e_6036, "Lusiane"),
            (0x010e_800f, "Croumangue"),
            (0x010e_8008, "Altiret"),
            (0x010e_e044, "Baren-Moren"),
        ] {
            assert_eq!(vendor_for(id).map(|v| v.name), Some(name));
        }
    }

    #[test]
    fn rows_parse_strictly() {
        let ok =
            "230\t039\tHelbort\tweapons\tHelbort's Blades\t1\t2\t3\t90\tcounter\t2.5\t3\tlore\n";
        let v = parse(ok).unwrap();
        assert_eq!(v[0].id, 0x010e_6039);
        let spot = v[0].spot.unwrap();
        assert_eq!(spot.position, Vec3::new(1., 2., 3.));
        assert!((spot.heading - std::f32::consts::FRAC_PI_2).abs() < 1e-6);
        assert!(spot.behind_counter);
        assert_eq!(spot.customer, glam::Vec2::new(2.5, 3.));
        let open = "230\t039\tHelbort\tweapons\tShop\t1\t2\t3\t90\topen\t2.5\t3\tlore\n";
        assert!(!parse(open).unwrap()[0].spot.unwrap().behind_counter);
        let ring = "230\t039\tHelbort\tweapons\tShop\t-\t-\t-\t-\t-\t-\t-\tlore\n";
        assert_eq!(parse(ring).unwrap()[0].spot, None);
        for bad in [
            "230\t039\tHelbort\tfood\tShop\t-\t-\t-\t-\t-\t-\t-\tlore\n",
            "230\t000\tHelbort\tweapons\tShop\t-\t-\t-\t-\t-\t-\t-\tlore\n",
            "230\t039\tHelbort\tweapons\tShop\t1\t-\t-\t-\t-\t-\t-\tlore\n",
            "230\t039\tHelbort\tweapons\tShop\t1\t2\t3\t400\tcounter\t1\t1\tlore\n",
            "230\t039\tHelbort\tweapons\tShop\t1\t2\t3\t90\tbehind\t1\t1\tlore\n",
            "230\t039\tHelbort\tweapons\tShop\t1\t2\t3\t90\tcounter\t-\t-\tlore\n",
            "230\t039\tHelbort\tweapons\tShop\t-\t-\t-\t-\t-\t-\t-\t\n",
            "230\t039\tHelbort\tweapons\tShop\t-\t-\t-\t-\tlore\n",
            "230\t039\tHelbort\tweapons\n",
        ] {
            assert!(parse(bad).is_err(), "{bad}");
        }
        let twice = format!("{ok}{ok}");
        assert!(parse(Box::leak(twice.into_boxed_str())).is_err());
    }

    #[test]
    fn categories_split_published_stock_without_new_prices() {
        assert!(Stock::Weapons.sells(Item::decode(16465).unwrap()));
        assert!(!Stock::Weapons.sells(Item::decode(12289).unwrap()));
        assert!(Stock::Armor.sells(Item::decode(12289).unwrap()));
        assert!(Stock::Sundries.sells(Item::Antidote));
        assert!(!Stock::Sundries.sells(Item::HasteScroll));
        assert!(Stock::WhiteMagic.sells(Item::HasteScroll));
        assert!(!Stock::BlackMagic.sells(Item::HasteScroll));
        assert!(Stock::BlackMagic.sells(Item::StoneScroll));
        assert!(!Stock::WhiteMagic.sells(Item::Antidote));
        for stock in [
            Stock::Weapons,
            Stock::Armor,
            Stock::Hats,
            Stock::Sundries,
            Stock::Magic,
            Stock::WhiteMagic,
            Stock::BlackMagic,
        ] {
            let rows = offers(stock, None);
            assert!(!rows.is_empty(), "{stock:?}");
            assert!(rows.iter().all(|o| o.buy > 0 && stock.sells(o.item)));
            // Every price is one an existing catalog already publishes.
            for o in &rows {
                assert!(fallback(stock).contains(o), "{o:?}");
            }
        }
        assert!(offers(Stock::Hats, None).iter().all(|o| is_head(o.item)));
    }

    /// A drawn flat top (two triangles) at height `y` over x0..x1, z0..z1,
    /// wound downward: `drawn_world` finds it whatever its winding.
    fn top(x0: f32, x1: f32, z0: f32, z1: f32, y: f32) -> [[[f32; 3]; 3]; 2] {
        [
            [[x0, y, z0], [x1, y, z0], [x1, y, z1]],
            [[x0, y, z0], [x1, y, z1], [x0, y, z1]],
        ]
    }

    #[test]
    fn a_counter_is_a_long_level_drawn_top_between_keeper_and_customer() {
        let keeper = Vec3::ZERO;
        let customer = Vec3::new(2., 0., 0.);
        let world = |tops: Vec<[[[f32; 3]; 3]; 2]>| {
            drawn_world(tops.into_iter().flatten().chain(top(-9., 9., -9., 9., 0.)))
        };
        // A 4 m counter 1 m high, 0.6 m deep, between them.
        let counter = world(vec![top(0.7, 1.3, -2., 2., 1.)]);
        assert!(across_counter(&counter, keeper, customer));
        assert!(drawn_clear(&counter, keeper, 0.3) && drawn_clear(&counter, customer, 0.3));
        assert!(!drawn_clear(&counter, Vec3::new(1., 0., 0.), 0.3));
        assert_eq!(drawn_rise(&counter, keeper), None);
        // Not across it: both on one side.
        assert!(!across_counter(&counter, keeper, Vec3::new(0., 0., 1.5)));
        // A crate (0.4 m wide), a stool (too low), a wall (too tall).
        for shape in [
            top(0.7, 1.3, -0.2, 0.2, 1.),
            top(0.7, 1.3, -2., 2., 0.4),
            top(0.7, 1.3, -2., 2., 1.8),
        ] {
            assert!(!across_counter(&world(vec![shape]), keeper, customer));
        }
        // A ramp is not level.
        let ramp = drawn_world(
            [
                [[0.5, 0.6, -2.], [1.5, 1.2, -2.], [1.5, 1.2, 2.]],
                [[0.5, 0.6, -2.], [1.5, 1.2, 2.], [0.5, 0.6, 2.]],
            ]
            .into_iter()
            .chain(top(-9., 9., -9., 9., 0.)),
        );
        assert!(!across_counter(&ramp, keeper, customer));
    }

    #[test]
    fn counter_spots_need_standable_ground_else_the_ring() {
        let floor = crate::collision::CollisionWorld::new([
            [[-20., 0., -20.], [20., 0., 20.], [20., 0., -20.]],
            [[-20., 0., -20.], [-20., 0., 20.], [20., 0., 20.]],
        ]);
        let mut v = *vendor_for(0x010e_6039).unwrap();
        v.spot = Some(Spot {
            position: Vec3::new(3., 0., 4.),
            heading: 0.,
            behind_counter: false,
            customer: glam::Vec2::new(3., 5.5),
        });
        assert_eq!(counter(&floor, &v, &[]), Some(Vec3::new(3., 0., 4.)));
        assert_eq!(counter(&floor, &v, &[Vec3::new(3.5, 0., 4.)]), None);
        v.spot = Some(Spot {
            position: Vec3::new(3., 2., 4.),
            heading: 0.,
            behind_counter: false,
            customer: glam::Vec2::new(3., 5.5),
        });
        assert_eq!(counter(&floor, &v, &[]), None);
        v.spot = Some(Spot {
            position: Vec3::new(30., 0., 4.),
            heading: 0.,
            behind_counter: false,
            customer: glam::Vec2::new(3., 5.5),
        });
        assert_eq!(counter(&floor, &v, &[]), None);
        v.spot = None;
        assert_eq!(counter(&floor, &v, &[]), None);
    }
}
