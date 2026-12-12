# Contributing

Issues and pull requests are welcome. Changes reach `main` through pull
requests, each from its own branch.

## AI tools are fine; untested changes are not

Much of this project was written with AI coding assistants, and you may
use them too. Nobody will ask how a change was written. What is asked of
every change, whoever or whatever wrote it, is that **you tested it and
say how**.

A change that only compiles is not tested. Read what you send, run it, and
check that it does what you say it does.

## The least a change needs

1. **Run the checks** (the same ones CI runs):

   ```sh
   python3 scripts/check-public-tree.py
   cargo fmt --all --check
   cargo clippy --workspace --all-targets -- -D warnings
   cargo test --workspace --all-targets --no-fail-fast
   python3 scripts/test-dev-tools.py
   python3 scripts/test-build-game.py
   ```

   `world-core` alone has about 3,300 tests and takes a few minutes; filter
   by name while you work (`cargo test -p world-core some_name`) and run
   everything before you send.

2. **Add a test with what you add.** A new content table gets a test that
   parses it and checks a few known rows. A new rule gets a test that plays
   it: the command goes in, the state and the log line come out. A bug fix
   gets a test that failed before the fix.

3. **Test content against the real game data when it touches it.** The
   tests that read an install only run with `FFXI_DATA_DIR` set, so a green
   run without it says nothing about readers, bakes, models or cutscenes:

   ```sh
   FFXI_DATA_DIR="/path/to/FINAL FANTASY XI" cargo test --workspace --all-targets --no-fail-fast
   ```

   Set only `FFXI_DATA_DIR`; never set `FFXI_CAMPAIGN` for `cargo test`.

4. **Try it in the game when it can be seen or played.** For example:

   | You changed | Try at least |
   |---|---|
   | An area, its monsters or its links | Bake it (`scripts/build-game.py --only world:<bundle>,world:<area>`), run `./play.sh --check-catalog` and `./play.sh --check-content`, then walk in and out |
   | A mission or quest step | Play the step, or run the viewer's `--verify-mission` / `--verify-event` on its scenes |
   | A job ability, spell, item or monster move | Use it in a fight and read the battle log |
   | Saves or anything a save stores | Load a save made before your change |
   | The interface | Look at it in both the Classic and the Modern style |

   The full game build takes about 35 minutes and 45 GB; `--only STEP,...`
   rebuilds single steps. [docs/TOOLS.md](docs/TOOLS.md) lists the tools.

   When what you changed sits behind progress (a level, a key item, a
   learned spell, a far area), the developer-only `/debug` chat commands
   give a test character what it needs:
   [Testing in play with debug commands](docs/DEVELOPMENT.md#testing-in-play-with-debug-commands).
   Use a save folder kept for testing.

5. **Say what you tested, and what you did not**, in the pull request. "All
   tests pass; baked the area and walked through it; did not test on
   Windows" is a good description. If you could not test something (no
   install at hand, no Windows machine), say so plainly rather than leave
   it out. An honest "untested" is welcome; a silent one is not.

## Rules every change follows

These are spelled out in [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md) and
[docs/research/provenance.md](docs/research/provenance.md):

- **No game data in the repository.** Nothing read from an install is
  committed: no assets, dialogue, baked caches or saves. Tables name ids
  and the engine resolves them from the player's own install.
- **Nothing private.** No local paths, user names, e-mail addresses or
  keys. The leak check refuses them.
- **Clean room.** Engine code is written for this project. Server-emulator
  code is a reference for behaviour only and is never copied or
  transliterated. LandSandBoat *data tables* may be copied with the source
  and licence header that [docs/content-authoring.md](docs/content-authoring.md)
  shows.
- **Label what the engine invents.** Where neither the install nor
  LandSandBoat holds a behaviour or a value, mark yours `ENGINE` or
  `ENGINE-AUTHORED`. Do not present an invented value as the original's.
  This matters most with AI tools, which will produce plausible numbers
  and names on request: check each one against its source, or label it.
- **Saves stay compatible.** A change to something a save stores needs an
  upgrade path, and a test for it.
- **Keep the documents true.** When a change adds or removes a feature, a
  setting, a tool or a gap, update the matching file in `docs/` in the same
  change, and write only what you checked.

## Commit messages

A short area prefix and a plain summary, for example
`fix(launcher): long pages scroll` or `docs: the save folder on Windows`.
