//! re799: the owned job point menu text (`job_points.ui`, `FFXI_UI_JOB_POINTS`).
//!
//! Three English tables of the install hold it:
//! - **slot 55694** (`d_msg`, 2,114 one-string rows): each job's name and
//!   help at rows `2 + 2(j - 1)` and `3 + 2(j - 1)` ("Warrior" / "Adjust
//!   various abilities for WAR lv. 99 or above."), and each job point type's
//!   name and help at rows `2 id` and `2 id + 1`, where `id` is the type id
//!   `0x20 j + index` ("Mighty Strikes Effect");
//! - **slot 55674** (11,264 rows): the gifts, 512 rows a job (job `j` from
//!   row `512 (j - 1)`), a name and its help per gift in the client's order
//!   ("Physical Defense Bonus" / "Increases physical defense by 10."), with
//!   "." rows for retired gifts. The client lists an attack or accuracy gift
//!   once for melee and ranged together, LandSandBoat as two rows (ATT and
//!   RATT at the same threshold): both rows take the client's entry. Each
//!   LandSandBoat gift takes the first unused client entry of its job, from
//!   a few entries before the previous match, whose name is LandSandBoat's
//!   description ("Superior 2"), or whose help names the gift's value and
//!   whose name shares a word with the description; a gift without one
//!   keeps its LandSandBoat description in the viewer;
//! - **slot 55651** rows 799 and 800: the menu's help ("Displays the list of
//!   jobs to which you may apply job points." / "Select the job for which
//!   you wish to expend job points.").
//!
//! Text keeps printable ASCII and line breaks; any other byte becomes a space.
use std::path::Path;
use world_core::area::fingerprint;
use world_core::job_points as jp;

pub const TYPE_SLOT: usize = 55694;
pub const GIFT_SLOT: usize = 55674;
pub const MENU_SLOT: usize = 55651;
const MENU_ROWS: [usize; 2] = [799, 800];
const GIFT_ROWS_PER_JOB: usize = 512;
const MAGIC: &[u8; 8] = b"FFXIJPTX";
const VERSION: u32 = 1;
const MAX_BYTES: usize = 1 << 20;
const MAX_TEXT: usize = 512;

fn rules() -> u64 {
    fingerprint(
        &[
            b"owned-job-point-text-v1:exact-name-first:slot55694:job-row-2+2j-type-row-2id-help+1:slot55651-rows799-800:slot55674-512-a-job-in-order-value-and-word-match-att-ratt-acc-racc-merged:ascii-and-newlines\0"
                .as_slice(),
            &jp::identity().to_le_bytes(),
        ]
        .concat(),
    )
}

/// One name and its help text (both empty: no owned row).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub help: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JobPointText {
    /// The menu's two help lines.
    pub menu: [String; 2],
    /// By job (1..=22 at 0..22).
    pub jobs: Vec<Entry>,
    /// By `job_points` type, job-major.
    pub types: Vec<Entry>,
    /// By `job_points` gift row.
    pub gifts: Vec<Entry>,
}

fn clean(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|&b| match b {
            b'\n' => '\n',
            0x20..=0x7e => b as char,
            _ => ' ',
        })
        .collect::<String>()
        .trim()
        .to_string()
}

fn table(
    install: &Path,
    tables: &formats::ftable::FileTables,
    slot: usize,
) -> Result<formats::message::MessageTable, String> {
    let file = tables
        .resolve(slot)
        .ok_or_else(|| format!("The job point table slot {slot} is not owned"))?;
    let bytes = std::fs::read(formats::ftable::FileTables::path_for(install, &file))
        .map_err(|e| format!("Read job point table {slot}: {e}"))?;
    formats::message::MessageTable::decode(&bytes).map_err(|e| e.to_string())
}

fn words(s: &str) -> Vec<String> {
    s.split(|c: char| !c.is_ascii_alphabetic())
        .map(str::to_ascii_lowercase)
        .filter(|w| {
            w.len() > 2
                && ![
                    "bonus",
                    "effect",
                    "enhances",
                    "the",
                    "and",
                    "increases",
                    "chance",
                ]
                .contains(&w.as_str())
        })
        .collect()
}

/// Whether `help` names the number `value` (not as part of a larger number).
fn names_value(help: &str, value: i16) -> bool {
    let v = value.unsigned_abs().to_string();
    let b = help.as_bytes();
    help.match_indices(&v).any(|(at, _)| {
        let before = at.checked_sub(1).map(|i| b[i]);
        let after = b.get(at + v.len()).copied();
        !before.is_some_and(|c| c.is_ascii_digit()) && !after.is_some_and(|c| c.is_ascii_digit())
    })
}

/// LandSandBoat's melee/ranged pairs the client shows as one gift.
fn paired(a: &jp::Gift, b: &jp::Gift) -> bool {
    use jp::modifier as m;
    a.job == b.job
        && a.spent == b.spent
        && a.value == b.value
        && matches!(
            (a.modifier, b.modifier),
            (m::ATTACK, m::RANGED_ATTACK) | (m::ACCURACY, m::RANGED_ACCURACY)
        )
}

/// Match LandSandBoat's gift rows to the client's entries of each job.
pub fn match_gifts(client: &[Vec<Entry>]) -> Vec<Option<(usize, usize)>> {
    let c = jp::catalog();
    let mut out: Vec<Option<(usize, usize)>> = vec![None; c.gifts.len()];
    let mut used = vec![Vec::new(); client.len()];
    let mut cursor = vec![0usize; client.len()];
    for (i, g) in c.gifts.iter().enumerate() {
        let j = g.job as usize - 1;
        if i > 0 && paired(&c.gifts[i - 1], g) {
            out[i] = out[i - 1];
            continue;
        }
        let want = words(&g.description);
        let entries = &client[j];
        let found = (cursor[j]..entries.len()).find(|k| {
            let e = &entries[*k];
            !used[j].contains(k)
                && (e.name.eq_ignore_ascii_case(&g.description)
                    || names_value(&e.help, g.value)
                        && words(&e.name).iter().any(|w| want.contains(w)))
        });
        if let Some(k) = found {
            used[j].push(k);
            // The client lists a threshold's gifts in its own order: the
            // next search starts a few entries back.
            cursor[j] = k.saturating_sub(3);
            out[i] = Some((j, k));
        }
    }
    out
}

/// Read the owned rows of the install's job point tables.
pub fn bake(install: &Path) -> Result<JobPointText, String> {
    let tables = formats::ftable::FileTables::open(install).map_err(|e| e.to_string())?;
    let row = |t: &formats::message::MessageTable, i: usize| -> Result<String, String> {
        let s = t
            .strings(i)
            .and_then(|s| s.first().copied())
            .ok_or_else(|| format!("Job point table row {i} is not a string row"))?;
        Ok(clean(s))
    };
    let types_table = table(install, &tables, TYPE_SLOT)?;
    let gift_table = table(install, &tables, GIFT_SLOT)?;
    let menu_table = table(install, &tables, MENU_SLOT)?;
    let entry = |t: &formats::message::MessageTable, i: usize| -> Result<Entry, String> {
        Ok(Entry {
            name: row(t, i)?,
            help: row(t, i + 1)?,
        })
    };
    let jobs = (0..jp::JOBS)
        .map(|j| entry(&types_table, 2 + 2 * j))
        .collect::<Result<Vec<_>, _>>()?;
    let types = jp::catalog()
        .categories
        .iter()
        .map(|c| entry(&types_table, c.text_row()))
        .collect::<Result<Vec<_>, _>>()?;
    let client = (0..jp::JOBS)
        .map(|j| {
            let mut v = Vec::new();
            for k in 0..GIFT_ROWS_PER_JOB / 2 {
                let e = entry(&gift_table, j * GIFT_ROWS_PER_JOB + 2 * k)?;
                if e.name.is_empty() {
                    break;
                }
                v.push(if e.name == "." { Entry::default() } else { e });
            }
            Ok(v)
        })
        .collect::<Result<Vec<_>, String>>()?;
    let gifts = match_gifts(&client)
        .into_iter()
        .map(|m| m.map_or_else(Entry::default, |(j, k)| client[j][k].clone()))
        .collect();
    let text = JobPointText {
        menu: [
            row(&menu_table, MENU_ROWS[0])?,
            row(&menu_table, MENU_ROWS[1])?,
        ],
        jobs,
        types,
        gifts,
    };
    check(&text)?;
    Ok(text)
}

fn check(t: &JobPointText) -> Result<(), String> {
    let c = jp::catalog();
    let all = || {
        t.jobs
            .iter()
            .chain(&t.types)
            .chain(&t.gifts)
            .flat_map(|e| [&e.name, &e.help])
            .chain(&t.menu)
    };
    if t.jobs.len() != jp::JOBS
        || t.types.len() != c.categories.len()
        || t.gifts.len() != c.gifts.len()
        || all().any(|s| s.len() > MAX_TEXT)
        || t.jobs.iter().any(|e| e.name.is_empty())
    {
        return Err("Job point text does not match the job point table".into());
    }
    Ok(())
}

pub fn encode(t: &JobPointText) -> Result<Vec<u8>, String> {
    check(t)?;
    let mut b = Vec::new();
    b.extend(MAGIC);
    b.extend(VERSION.to_le_bytes());
    b.extend(rules().to_le_bytes());
    let mut put = |s: &String| {
        b.extend((s.len() as u16).to_le_bytes());
        b.extend(s.as_bytes());
    };
    for s in &t.menu {
        put(s);
    }
    for e in t.jobs.iter().chain(&t.types).chain(&t.gifts) {
        put(&e.name);
        put(&e.help);
    }
    b.extend(fingerprint(&b).to_le_bytes());
    Ok(b)
}

pub fn decode(b: &[u8]) -> Result<JobPointText, String> {
    if b.len() < 28 || b.len() > MAX_BYTES {
        return Err("Job point text cache size".into());
    }
    let (body, sum) = b.split_at(b.len() - 8);
    if fingerprint(body).to_le_bytes() != sum
        || &body[..8] != MAGIC
        || body[8..12] != VERSION.to_le_bytes()
        || body[12..20] != rules().to_le_bytes()
    {
        return Err("Unknown or changed job point text cache".into());
    }
    let mut at = 20;
    let mut next = || -> Result<String, String> {
        let n = u16::from_le_bytes(
            body.get(at..at + 2)
                .ok_or("Truncated job point text")?
                .try_into()
                .unwrap(),
        ) as usize;
        let s = body
            .get(at + 2..at + 2 + n)
            .ok_or("Truncated job point text")?;
        at += 2 + n;
        String::from_utf8(s.to_vec()).map_err(|_| "Job point text is not text".to_string())
    };
    let menu = [next()?, next()?];
    let c = jp::catalog();
    let mut entries = |n: usize| -> Result<Vec<Entry>, String> {
        (0..n)
            .map(|_| {
                Ok(Entry {
                    name: next()?,
                    help: next()?,
                })
            })
            .collect()
    };
    let jobs = entries(jp::JOBS)?;
    let types = entries(c.categories.len())?;
    let gifts = entries(c.gifts.len())?;
    let t = JobPointText {
        menu,
        jobs,
        types,
        gifts,
    };
    check(&t)?;
    if encode(&t)? != b {
        return Err("Noncanonical job point text cache".into());
    }
    Ok(t)
}

pub fn read(path: &Path) -> Result<JobPointText, String> {
    let b = std::fs::read(path).map_err(|e| format!("Read job point text cache: {e}"))?;
    decode(&b)
}

#[cfg(test)]
mod tests {
    use super::*;
    use world_core::jobs::Job;

    fn sample() -> JobPointText {
        let c = jp::catalog();
        JobPointText {
            menu: ["jobs".into(), "choose".into()],
            jobs: (1..=22)
                .map(|j| Entry {
                    name: Job::decode(j).unwrap().label().into(),
                    help: String::new(),
                })
                .collect(),
            types: c
                .categories
                .iter()
                .map(|k| Entry {
                    name: k.fallback_name(),
                    help: "help".into(),
                })
                .collect(),
            gifts: vec![Entry::default(); c.gifts.len()],
        }
    }

    #[test]
    fn the_cache_round_trips_and_refuses_changes() {
        let t = sample();
        let b = encode(&t).unwrap();
        assert_eq!(decode(&b).unwrap(), t);
        let mut bad = b.clone();
        bad[30] ^= 1;
        assert!(decode(&bad).is_err());
    }

    #[test]
    fn gifts_match_by_value_and_word_and_pairs_share_an_entry() {
        let e = |n: &str, h: &str| Entry {
            name: n.into(),
            help: h.into(),
        };
        let mut client = vec![Vec::new(); jp::JOBS];
        client[0] = vec![
            e(
                "Physical Defense Bonus",
                "Increases physical defense by 10.",
            ),
            e(
                "Capacity Point Bonus",
                "Increases acquired capacity points by 5%.",
            ),
            e(
                "Physical Attack Bonus",
                "Increases physical and ranged attack by 10.",
            ),
        ];
        let m = match_gifts(&client);
        let war: Vec<_> = jp::catalog()
            .gifts
            .iter()
            .enumerate()
            .filter(|(_, g)| g.job == Job::Warrior)
            .map(|(i, _)| m[i])
            .take(4)
            .collect();
        assert_eq!(
            war,
            [Some((0, 0)), Some((0, 1)), Some((0, 2)), Some((0, 2))]
        );
        assert!(names_value("by 15.", 15) && !names_value("by 150.", 15));
    }

    /// Owned data (FFXI_DATA_DIR): the install's names are the retail ones.
    #[test]
    fn owned_job_point_text_names_every_job_and_type() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let t = bake(Path::new(&root)).unwrap();
        assert_eq!(t.jobs[0].name, "Warrior");
        assert_eq!(t.jobs[21].name, "Rune Fencer");
        let name = |job: Job, i: usize| {
            let at = (job as usize - 1) * jp::PER_JOB + i;
            t.types[at].name.as_str()
        };
        assert_eq!(name(Job::Warrior, 0), "Mighty Strikes Effect");
        assert_eq!(name(Job::Warrior, 1), "Berserk Effect");
        assert_eq!(name(Job::DarkKnight, 0), "Blood Weapon Effect");
        assert!(t.types.iter().all(|e| !e.name.is_empty()));
        assert!(t.menu[0].starts_with("Displays the list of jobs"));
        let war = jp::catalog()
            .gifts
            .iter()
            .position(|g| g.job == Job::Warrior)
            .unwrap();
        assert_eq!(t.gifts[war].name, "Physical Defense Bonus");
        let matched = t.gifts.iter().filter(|e| !e.name.is_empty()).count();
        println!("owned gift text: {matched} of {}", t.gifts.len());
        // The 22 "1 Hour Delay" gifts and six others have no client entry.
        assert_eq!(matched, 1_427);
        assert_eq!(decode(&encode(&t).unwrap()).unwrap(), t);
    }
}
