# Effect scheduler commands: what remains (survey)

The roadmap says some effect operations remain. This survey names them,
using the client as a behavioural reference for which commands exist and
a count over an owned install for which ones occur.

- **Commands the client ignores.** The client's scheduler interpreter
  covers opcodes 0x02 to 0xC3. It has no code for 0x31, 0x33 to 0x3A,
  0x3E, 0x4B to 0x50, 0x61, 0x63, 0x66, 0x68, 0x69, 0x6C, 0x6D, 0x74 and
  0xA2 (nor 0xC5). Two of these occur in owned files, 0x50 often: they do
  nothing in the original, so the engine can skip them safely.
- **Commands the engine's sources never mention.** Of the opcodes that do
  occur in owned files and that the client does implement, 27 never
  appear in the engine's scheduler code or notes: 0x85, 0xA3, 0xBA, 0xB0,
  0xA5, 0x5E, 0x8E, 0x92, 0x93, 0x95, 0xBE, 0x71, 0xB7, 0x8A, 0x6E, 0xBF,
  0x9E, 0x9F, 0xA7, 0xAD, 0xAC, 0xB2, 0xB6, 0xBC, 0xAB, 0xBD and 0xC2,
  most frequent first. Together they are well under one percent of all
  scheduler commands. What each does has not been read.

This is a lower bound: a command that the sources mention is not
necessarily carried out. A fuller answer needs each interpreter's own
list of what it skips.
