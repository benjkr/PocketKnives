# Adding a blade

Read before starting a new blade or importing an existing tool as one. A new blade is Rust,
`no_std` on the shared `crates/pk`, in the Cargo workspace at the root
([decisions](decisions.md)); QuickTooth shows the whole path, including a core that also runs in a
browser simulator. Every blade gets a page with its icon in the [settings window](../specs/runner.md).

## Folder layout

```text
blades/<name>/              one lower-case word: the folder and exe name
  AGENTS.md                 what's specific to this blade (rules, budget, checks, routing)
  README.md                 for people: what it does, how to use and build it
  assets/icon.svg           its logo, shown in the root README
  docs/specs/<area>.md      what each area does now
  docs/working/<topic>.md   only the blade-specific working rules it needs
  Cargo.toml, build.rs      its crate (a member of the root workspace; build.rs calls
                            `pk_build::exe()`, and `pk_build::resources` for an icon)
  src/main.rs               `#![no_std]`, `#![no_main]`, `pk::entry!(main)`
```

## What a blade provides

- **One program and one build command** with zero warnings, which an agent can point at a scratch
  folder without touching the user's installed copy (QuickTooth: `cargo build --release -p quicktooth --target-dir <dir>`;
  SnipSnap: `build.bat <dir>`).
- **One instance per user session**, found by its window class or mutex, so a second start exits
  and a command reaches the running copy.
- **A command line**: its one-shot actions, a way to stop the running copy, help text, and exit
  codes. Its spec lists them; scripts and launchers depend on them ("log lines are behaviour").
- **A budget** in its `AGENTS.md` (exe size, background memory, the latency of its main action),
  and how to measure each one.
- **Its checks**: what to run for which change, and what each check proves.
- **A preview**: how a change is shown to the user before it ships.
- **A place in the PocketKnives installer** ([installer](../specs/installer.md)): its exe, a Start
  menu entry, how it starts with Windows and its stop command, listed in
  [live testing](live-testing.md), and its version in the release notes.
- **A row in Settings**: give the runner the blade's name, description, ICO version of the
  blade icon, exe, single-instance mutex, stop command (the tray menu's Exit runs it), its settings
  commands and its existing sign-in setting.
- **Its settings page**: the blade prints and changes its own settings through the
  [blade settings](../specs/blade-settings.md) contract, preview mode included.

## Checklist

1. Work on a branch (`t3/<name>-blade`). Create the folder layout above.
2. Write the blade's `AGENTS.md` in the shape of the others: one paragraph on what it is, then
   a link to the root `AGENTS.md`, its own rules, budget, checks, and tables for its working rules
   and specs. Nothing that the root already says.
3. Write its README and lean specs (each says what the area does now).
4. Add the blade to the root: a row in the blades table in `AGENTS.md`, a section in `README.md`
   (icon, one line, link to its README) and, once it's installed, a row in
   [live testing](live-testing.md).
5. Build it into a scratch folder with zero warnings and run its checks.
6. Importing an existing repo: clone the one branch into a scratch folder, rewrite it with
   `git filter-repo --to-subdirectory-filter blades/<name>`, fetch it and merge with
   `--allow-unrelated-histories`. Check that `HEAD:blades/<name>` has the same tree hash as the
   source branch and that `git log --follow` shows a file's old commits. Leave the original repo
   as it is, and say in the README where the history came from.
