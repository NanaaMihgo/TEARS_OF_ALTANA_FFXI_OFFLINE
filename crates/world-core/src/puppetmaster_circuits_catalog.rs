//! PCT selected numbers are authored policy; linked sources qualify era limits.
use crate::puppetmaster_circuits::Clock;
pub const SOURCE: &str = include_str!("../content/campaign/puppetmaster_circuits.txt");
pub const BASH: u16 = 469;
pub const RECASTS: [u16; 7] = [1800, 2700, 10800, 10800, 10800, 3600, 10800];
pub const WINDUP: u16 = 15;
pub const RECOVERY: u16 = 60;
pub const PULSE_INTERVAL: u16 = 180;
pub const PULSES: u8 = 10;
pub const FLASH_DURATION: u16 = 300;
pub const SLOW_DURATION: u16 = 600;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Timed {
    pub action: u16,
    pub name: &'static str,
    pub clock: Clock,
    pub attachment: Option<u16>,
}
pub const TIMED: [Timed; 7] = [
    Timed {
        action: 460,
        name: "Provoke",
        clock: Clock::Strobe,
        attachment: Some(2238),
    },
    Timed {
        action: 461,
        name: "Flash",
        clock: Clock::Flash,
        attachment: Some(2263),
    },
    Timed {
        action: 462,
        name: "Shock Absorber",
        clock: Clock::Shield,
        attachment: Some(2250),
    },
    Timed {
        action: BASH,
        name: "Shield Bash",
        clock: Clock::Bash,
        attachment: None,
    },
    Timed {
        action: 464,
        name: "Mana Converter",
        clock: Clock::Converter,
        attachment: Some(2267),
    },
    Timed {
        action: 463,
        name: "Eraser",
        clock: Clock::Erase,
        attachment: Some(2328),
    },
    Timed {
        action: 465,
        name: "Economizer",
        clock: Clock::Economizer,
        attachment: Some(2354),
    },
];
pub fn timed(action: u16) -> Option<&'static Timed> {
    TIMED.iter().find(|r| r.action == action)
}
pub fn conserve_chance(dark: u8, optic: u8) -> u8 {
    ([10u16, 20, 30, 40][usize::from(dark.min(3))] * u16::from(optic)).min(80) as u8
}
pub fn slow_chance(earth: u8) -> u8 {
    earth.min(3) * 25
}
pub fn slow_power(earth: u8, optic: u8) -> u16 {
    ((10 + 5 * u16::from(earth)) * u16::from(optic)).min(40)
}
pub fn bash_power(level: u8, hammermill: bool, optic: u8) -> u16 {
    let base = 20 + u16::from(level);
    if hammermill {
        base * 150 / 100 * u16::from(optic)
    } else {
        base
    }
}
pub fn identity() -> u64 {
    let mut b = SOURCE.as_bytes().to_vec();
    for r in TIMED {
        b.extend(r.action.to_le_bytes());
        b.push(r.clock as u8);
        b.extend(r.attachment.unwrap_or(0).to_le_bytes());
        b.extend(r.name.as_bytes());
        b.push(0);
    }
    for n in RECASTS.into_iter().chain([
        WINDUP,
        RECOVERY,
        PULSE_INTERVAL,
        FLASH_DURATION,
        SLOW_DURATION,
    ]) {
        b.extend(n.to_le_bytes());
    }
    b.push(PULSES);
    for n in 0..=3 {
        for o in 1..=2 {
            b.extend([conserve_chance(n, o), slow_chance(n)]);
            b.extend(slow_power(n, o).to_le_bytes());
        }
    }
    crate::area::fingerprint(&b)
}
pub fn validate_definition() -> Result<(), String> {
    if !SOURCE.starts_with("FFXI_PUPPETMASTER_CIRCUITS 1\n")
        || !SOURCE.contains("authored-coefficients-not-preJune2010-formula-proof")
        || !SOURCE.contains("xorshift64-left13-right7-left17")
        || TIMED.iter().enumerate().any(|(i, r)| r.clock.index() != i)
    {
        return Err("PCT policy/catalog mismatch".into());
    }
    Ok(())
}
