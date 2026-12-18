# Format research

How the engine reads the client's files. Every layout here was derived
from bounded reads of owned installs (the PlayOnline Windows install is
the reference; the first layouts were found on a Steam install, whose
layout differs in places and is less tested). The readers are in `crates/formats/src/`; each module's header
comment states what is established and what is still unknown. Unknown
fields are kept raw, never guessed. Provenance rules:
[provenance.md](provenance.md).

## The install

- **Slots.** The client addresses its data by logical slot. `FTABLE.DAT`
  (a `u16` per slot) and `VTABLE.DAT` (a `u8` per slot), 109,401 entries
  each, map slots to files; each expansion folder `ROMn/` has its own
  `FTABLEn.DAT`/`VTABLEn.DAT` pair. `VTABLEn[slot] == n` (1 for the base)
  means that pack owns the slot, and its file id splits as
  `dir = id / 128`, `file = id % 128` into `<ROM|ROMn>/<dir>/<file>.DAT`
  (`formats::ftable`).
- **Containers.** A `.DAT` file is a 0x20-byte header (`[4CC][u32 0x0101]...`)
  followed by chunk records `[4CC][u32 declared][u32 0][u32 0]` and their
  payloads, tiled to the end of the file (`formats::rom`, `formats::chunk`).
  Header tags seen: `d_da` (models and actors), `syst` (zones), `menu`
  (interface).
- **Other files.** `file.txt` (the Steam client's file catalog,
  `formats::filetxt`), music `sound*/win/music/data/musicNNN.bgw`, sound
  effects `sound*/win/se/.../*.spw`.

## Readers

| Area | Modules |
|---|---|
| Zones | `zone` (section index), `mzb` (placements and spatial nodes), `mmb`, `mmb_encoded` (meshes, including version-5 encoded ones), `landscape`, `sub_area`, `zone_line`, `weather` |
| Characters and creatures | `skeleton` (bone tables), `skinned` (meshes), `motion`, `part`, `model`, `joint_reference`, `pc_tables`, `dancer`, `dmb`, `dmp`, `sqle` |
| Textures | `texture` (IMGINFO A1/81, BC-compressed) |
| Effects | `effect` (zone effect command framing and geometry) |
| Events | `event` (script files, message files, the instruction decoder) |
| Text and tables | `message` (`d_msg`), `entity_names`, `battle_message`, `key_item`, `title_names`, `job_names`, `general_item`, `usable_item`, `item_record`, `scroll`, `weapon`, `armor`, `equipment_info`, `spell_catalog`, `spell_records`, `weapon_skill_catalog`, `text_codes` |
| Interface | `menu_layout` (window layouts and sprite sheets), `map`, `status_icon` |
| Sound | `bgw` (music v0), `bgw3` (v3, ATRAC3), `sewave`, `sewave_atrac3`, `oc` |

Item records are 0xC00 bytes, each byte rotated by 5. Entity-name rows are
28-byte NUL-padded names with a `u32` id. Integers are little-endian.

## Specifications

- [equipment-material-classes.md](equipment-material-classes.md): the
  material block of character meshes and how the client's highlight path
  uses it.
- [client-parity.md](client-parity.md): what the original client presents
  from its server's messages, by feature, and what the engine has.
