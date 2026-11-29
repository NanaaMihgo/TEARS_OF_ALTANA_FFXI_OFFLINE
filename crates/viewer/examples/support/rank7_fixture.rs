//! Private earned nation history; never used by normal creation or runtime.
use world_core::nation_mission;
pub fn history() -> Result<(nation_mission::Progress, nation_mission::royal::Progress), String> {
    let mut b = [0; 32];
    b[..8].copy_from_slice(b"FFXIMISS");
    b[8..12].copy_from_slice(&11u32.to_le_bytes());
    b[12..16].copy_from_slice(&0xfffu32.to_le_bytes());
    b[18..20].copy_from_slice(&12u16.to_le_bytes());
    b[23] = 1;
    b[26] = 1;
    b[27..29].copy_from_slice(&1663u16.to_le_bytes());
    b[29] = 7;
    b[30] = 3;
    let previous = nation_mission::Progress::decode(&b)?;
    let mut b = [0; 64];
    b[..4].copy_from_slice(b"RYL1");
    b[4..8].copy_from_slice(&1u32.to_le_bytes());
    b[8..16].copy_from_slice(&nation_mission::royal::identity().to_le_bytes());
    b[16] = 3;
    b[20] = 2;
    let royal = nation_mission::royal::Progress::decode(&b)?;
    royal.validate_previous(previous)?;
    Ok((previous, royal))
}
