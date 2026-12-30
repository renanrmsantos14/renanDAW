# AGENTS.md: guide for AI agents and contributors

renanDAW is an open-source, native, pattern-based DAW written in **Rust only**: Patterns, a Piano
Roll, a Playlist and a Mixer, all of them open to an AI over MCP. It is a modified version of the
Suhina DAW (`NOTICE` says which). The product name is always written **renanDAW** in user-facing text;
machine names stay lowercase (`renandaw-*` crates, binaries, file names). This file holds the rules
every task needs; the rest is one link away (§ 2), read only when the task needs it.

**Ask for documentation, do not read the index:** `python scripts/docs.py find WORDS` lists the
documents about something, best first, and `python scripts/docs.py covers PATH` the documents that
describe a file. Read only the ones that match your task.

## 1. Golden rules

1. **Clean-room (outranks everything).** Never disassemble or decompile proprietary binaries,
   never use leaked code, never commit content copied from a proprietary product (samples,
   presets, Packs, impulse responses, wavetables, demo projects, artwork, icons or the look of its
   interface); knowledge comes from observation, self-authored files and public documentation,
   written down in `docs/spec/` before it is implemented. Open-source code, other DAWs' included,
   is a licence question (rule 10), not a clean-room one: its values and solutions may be taken
   when its own provenance is clean, with the notices CONTRIBUTING asks for. So are facts and
   descriptive data from other sources, such as color names, scales, tunings and published
   standards, when they were not taken from disassembled, decompiled or leaked material: their
   licence decides, not this rule. The rules and their one exception (the
   VeSTige header, [ADR 0022](docs/decisions/0022-vst2-interface-description.md)) are in
   [CONTRIBUTING.md › Clean-room](CONTRIBUTING.md#clean-room).
2. **Never crash.** Non-test code never panics (no `unwrap()`, `expect()`, `panic!`,
   `unreachable!`, `todo!`, `unimplemented!`): return the crate's error type, and treat
   input-derived numbers as hostile (`get()`, `checked_*`, allocations capped). No `unsafe`, except
   small, tested blocks with a `// SAFETY:` comment behind a safe API in `crates/ipc`,
   `crates/plugin-host` ([ADR 0006](docs/decisions/0006-plug-in-hosting.md)), `crates/mp3`
   ([ADR 0029](docs/decisions/0029-mp3-encoder.md)) and `crates/mac-open`
   ([ADR 0042](docs/decisions/0042-installers.md)).
3. **Real-time safety.** Code reachable from the audio callback never allocates, frees, locks,
   logs or does I/O, and blocks only to wait for a plug-in host's answer within the block's
   deadline (ADR 0006 › 4). Hand it data through lock-free queues (`rtrb`) and swap whole graphs.
4. **One render path.** Offline rendering and real-time playback run the same engine code, so
   offline renders are the test oracle for the engine.
5. **Plug-ins run sandboxed, out of process.** A crashing or hanging plug-in never takes down the
   engine or loses the project. The boundary is IPC from the first line of plug-in code, with no
   in-process shortcut ([ADR 0006](docs/decisions/0006-plug-in-hosting.md)).
6. **Everything is a command.** User-visible behaviour is a command in the engine with an id,
   params and tests; the UI, CLI and MCP all dispatch the same commands.
7. **Tests are the gate.** Every change comes with tests: round-trip and malformed-input tests for
   formats, golden-file renders for DSP and engine behaviour. A test never depends on timing: no
   `sleep` to give a thread time, no wall-clock deadline or elapsed-time bound, no polling loop
   that waits for another thread, no result that depends on the order threads run in, no file
   time that must move between two writes (set it with `File::set_modified`). CI runners
   are slow and uneven, and such a test fails there once in a while and teaches everyone to
   re-run the job. Render a fixed number of frames with `process`, use a fake clock, or wait
   on an explicit signal (a barrier such as `Session::sync_recording`, a channel, a join).
8. **Build every device's panel on the SDK, and its DSP from shared blocks.** Built-in effects,
   instruments and MIDI effects are native code, never `.sd` graphs, with a panel from the
   `device-sdk` UI system: the generated parameter list or a layout
   ([ADR 0021](docs/decisions/0021-device-graph-files.md) › Amendment: device panels). Their DSP
   comes from `crates/dsp`, where missing DSP is added so each block exists once. The
   bowed-string devices are the exception: their Spectral engine is the vendored
   LGPL-2.1-or-later synth adapted by `crates/strings-fft` ([ADR 0004](docs/decisions/0004-built-in-devices.md) ›
   Amendment: bowed-string engine crates).
9. **Other DAWs are named only where a format is handled:** format crates (`crates/als`), their
   tests, `docs/spec/`, `docs/decisions/` and the design brief. Comparisons with another product
   (how much of it renanDAW covers, which of its features are missing) are not kept in this
   repository ([ADR 0016](docs/decisions/0016-scope.md) › 5). ROADMAP, README, the model, engine, CLI and UI describe renanDAW's own features under
   their own names and neutral words, and other DAWs' product terms are not used as generic words
   ("drum sampler", not "drum rack"). User-facing text may name a format it imports or exports.
   The one comparison kept is the README's opening line, which says whose workflow renanDAW's is
   comparable to so people looking for one find it; it stays that one line, never a list of
   features matched or missing.
   The notices of code taken from an open-source project name that project wherever its licence
   asks (the file's header, `NOTICE`, `ATTRIBUTION.md`).
   The rule is about other DAWs and music software, not makers of hardware (amplifiers, speakers,
   microphones, synthesizers): content licensed for redistribution, such as an amp model or an
   impulse response, may keep a name that says which hardware it was recorded from, with a note
   that there is no affiliation, and never suggests endorsement
   ([CONTRIBUTING.md › Clean-room](CONTRIBUTING.md#clean-room)). Built-in effects and
   instruments, branch names and pull request titles get names of renanDAW's own: a single generic
   word that says what a device does stays allowed ("Compressor", "Saturator"), a distinctive
   name people recognise as one product's device does not.
10. **GPL-compatible dependencies only** (MIT, Apache-2.0, BSD, ISC, Zlib, MPL-2.0, LGPL,
    GPL-3.0, AGPL-3.0; not GPL-2.0-only or non-commercial). Run `cargo deny check` before adding or updating one
    ([CONTRIBUTING.md › Dependencies](CONTRIBUTING.md#dependencies)).
11. **Shipped content carries its licence record** ([ADR 0036](docs/decisions/0036-library-and-shipped-content.md)
    › 1, [CONTRIBUTING.md › Shipped content](CONTRIBUTING.md#shipped-content)). Content that
    rides renanDAW (the starter pack, the library's kept files, the presets) ships under a
    publisher's licence that is GPL-3.0-compatible, with its author, source and licence recorded
    beside it; a file from a commercial product's library, or one whose terms forbid
    redistribution (NC, ND, a service's terms that forbid passing files on, a download with no
    licence), never rides the pack — no exception is negotiated in a pull request's comments.
    Collected files keep their owners' filenames; renanDAW's own content is CC0-1.0; the
    provenance lives in the `README.md` beside the files, with a publisher's licence text
    carried beside the files it covers.
12. **renanDAW's own widgets, not egui's.** The UI avoids native egui widgets (`Button`,
    `Slider`, `ComboBox`, `TextEdit`, `Checkbox` and the like, through `ui.button(…)`,
    `ui.add(egui::…)` or their helpers) and uses renanDAW's custom widgets instead
    (`crates/ui/src/kit`, and `device-sdk`'s UI system for device panels), so every control
    follows the layout and theme system. A kit wrapper may take an egui builder at its boundary:
    `text_input` and `text_input_at` take a `TextEdit`, `combo_box` takes a `ComboBox`. A view
    builds that `TextEdit` or `ComboBox` only to hand it to the wrapper, and never shows it
    itself (`ui.add`, `ui.put`, `.show_ui`). A control the kit lacks is added to the kit, not
    drawn with an egui widget in a view
    ([docs/design/components.md](docs/design/components.md),
    [docs/guide/theme-authoring.md](docs/guide/theme-authoring.md)).
13. **Code is written in US English.** Identifiers, file, crate and command names, style sheet
    elements, attributes, properties and values, comments and test names use US spelling
    (`color`, `center`, `behavior`, `normalize`, `gray`, `license`). Existing British names are
    renamed in pull requests of their own, not in passing. renanDAW is pre-alpha: a rename of
    something a theme, a project file or a script reads (a theme element, a setting's key, a
    command's id) keeps no alias for the old name.

## 2. Where to read more

| When | Read |
|---|---|
| Where code goes, what a crate does, adding a crate or a source file | [`docs/architecture.md`](docs/architecture.md): layers, the crate table, crate names, the licence header |
| Branches, pull requests, which documents a change updates | [`docs/workflow.md`](docs/workflow.md) |
| A common change: a command, a device parameter, a setting, an engine or UI test | the area skills in `.claude/skills/` (`working-on-renandaw` lists them) |
| CI, the Windows and Linux builds | [`docs/releasing.md`](docs/releasing.md) |
| Writing or changing a document | [`docs/README.md`](docs/README.md) |

## 3. Before you finish a task

When the task changed code (a review changes nothing and runs nothing):

```sh
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --no-fail-fast   # every test binary runs, past a failing one
cargo deny check             # when Cargo.lock changed
python scripts/docs.py check
```

Keep the tree building at every step. Report each check as passed, failed (with the output) or not
run (and why). `docs/INDEX.md` and `docs/commands.md` are generated: rebuild them with
`python scripts/docs.py index --write` and the command [`docs/workflow.md`](docs/workflow.md) names,
never by hand.
