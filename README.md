<!--
SPDX-FileCopyrightText: 2026 Patrick Pohl
SPDX-License-Identifier: GPL-3.0-only
-->
# Syndicate Redux

**English** · [Deutsch](README.de.md)

> [!IMPORTANT]
> **Unofficial fan project.** *Syndicate Wars*, including its name and trademark rights, belongs to **Electronic Arts Inc.**
> or the respective owners. This project is not affiliated with, endorsed or supported by Electronic Arts or GOG and contains
> no files of the original game. See the [disclaimer](#disclaimer-and-rights-to-the-original-game).

An unofficial modernisation of *Syndicate Wars* (1996) for today's computers, written in Rust with a Tauri launcher. No DOSBox
is needed: the program contains its own small PC that runs the original `MAIN.EXE`, and shows the game in the same window as
the launcher.

![Syndicate Redux in a mission](docs/images/en/mission.jpg)

**The idea:** modernise the game as far as possible without changing the original files on your disk and without shipping any
of them. Graphics, HUD, menus and controls are improved while you play.

**New here?** The [illustrated guide](docs/HOWTO.md) takes you to your first mission and explains everything that is new.

## You need the game from GOG

> [!NOTE]
> **Get it here: [Syndicate Wars on GOG](https://www.gog.com/en/game/syndicate_wars).**
> We have tested the game data **exclusively with the GOG version**, because we have no other version available. The launcher recognises the game by the `MAIN.EXE` of that
> version and does not accept a folder with a different one, for example from the original CD.

This is only a pointer to where you can buy the game legally; the project has no connection to GOG.

## Enhanced or as in 1996

| Enhanced | As in 1996 |
|---|---|
| ![The new graphics engine and HUD](docs/images/en/mission.jpg) | ![The original look](docs/images/en/like-1996.jpg) |

- **Graphics:** an engine of our own on the graphics card, with the resolution of the window, shadows, wide glowing lights, fog and wet streets; each option can be set on its own
- **Widescreen:** up to 2.4:1 in missions, and you can zoom out twice as far
- **Frame rate:** up to 120 frames per second; game speed stays the same
- **HUD:** agents with a heart monitor, weapon list, redrawn scanner, names and pictures of things on the ground
- **Menus:** our own mission, world map, cryo chamber, equipment and research screens, with the films of the original
- **Controls:** every key can be changed, group commands, clicks that hit the ground exactly where the pointer is
- **New abilities:** labels at every target saying what to do, quick save in missions, see-through buildings in front of agents, control persuaded people, see armed
  explosives flash, restart a mission, cheats

| Cryo chamber | Equipment |
|---|---|
| ![Cryo chamber](docs/images/en/cryo.jpg) | ![Equipment](docs/images/en/equipment.jpg) |

![A building in front of the agents turns see-through](docs/images/en/see-through.jpg)

A building that hides your agents turns see-through; only its edges remain.

![A line leads from the target to the label "Eliminate target"](docs/images/en/hints.jpg)

Every target says what to do with it: eliminate, persuade, recover, protect, take to the destination.

Graphics engine, shadows, fog, widescreen, see-through buildings, hints, HUD and menus can each be switched off.

## Getting started

1. Install [Syndicate Wars from GOG](https://www.gog.com/en/game/syndicate_wars).
2. Download the ZIP from the [releases](https://github.com/xen-uistudio/SyndicateRedux/releases) and extract it. The program is not signed, so Windows may show a warning the first
   time. There is no download for macOS yet; build it yourself ([see below](#build-and-run)).
3. Put the extracted folder where it will stay and start `SyndicateRedux.exe`. It looks for the game in the usual places; otherwise
   choose the folder yourself. Click "Copy game data" once, then "Play".

The launcher copies the game data, just under 1 GB, into the folder `gamedata` next to `SyndicateRedux.exe`. Your GOG installation stays
unchanged. Saved games, settings and a log are kept there too. To update, extract the new version over the old one and keep
`gamedata`. Under "Location" you can switch to the application data of your account, `%LOCALAPPDATA%\syndicateredux.launcher` (Windows) or
`~/Library/Application Support/syndicateredux.launcher` (macOS); whatever is there already moves along. That place is also used when the
folder of the program is not writable or you start it straight from the ZIP. The browser cache of the window always stays there.
Saved games from version 0.1.0 move to `gamedata` on their own.

The launcher and our menus are available in English and German, the game itself in every language of the GOG version: English,
German, French, Italian, Spanish and Swedish.

## Status

This is an early version, tested on Windows 11 with the GOG version only.

| | |
|---|---|
| Menus, briefing and start of the first mission in all six languages; saving and loading; saved games of both campaigns | tested |
| HUD, graphics engine, widescreen, in-between frames, quick save, see-through buildings, controlling persuaded people, cheats | tested in one to three missions; rain only simulated |
| Fix for the original: persuaded people who are to be eliminated count as dealt with, also the saboteur in the church campaign | tested in two missions |
| Sound effects, speech, CD music, FM music | produced; levels not yet compared with the original |
| Later missions, whole campaigns | not tested yet |
| macOS | source checked only; not built or run there yet |
| Network and modem games, joystick | not available |

## Build and run

You need [Rust](https://rustup.rs). On Windows also the Visual Studio C++ build tools, on macOS the Xcode command line tools.
Neither npm nor tauri-cli is required.

```
cargo build --release -p syndicateredux
```

The program is then `target/release/SyndicateRedux`. On Windows it uses WebView2, which is part of Windows 11.

Tests that need no game files:

```
cargo test -p swcore
cargo test -p swcore --target i686-pc-windows-msvc
```

The second one also compares the interpreter with the real processor, on millions of random instructions.

To run the game without a window and write pictures, e.g. for checking changes:

```
cargo run --release -p swcore --example headless -- <SWARS folder> <output folder> <seconds> "<input>"
```

## How it works

An interpreter of our own runs the original 32-bit code of `MAIN.EXE` and stands in for DOS, graphics card, sound and CD. At known
addresses the launcher steps in: it reads what the game wants to show, draws it anew and passes your commands back. Rules, prices and
saved games stay those of the original.

| Folder | Content |
|---|---|
| `core` | the PC: processor (`cpu`, `fpu`), program loader (`le`), DOS, video, mouse, CD (`machine`), quick saving (`machine/snapshot`), files (`files`), replacement for the Miles sound library (`ail`), FM music (`fm`), values for the HUD (`hud`), contents of the original menus (`menu`), our own menus outside missions (`desk`), what the window draws itself (`view`), in-between frames (`paint`), native versions of its slowest steps (`quick`), drawings for the graphics card (`record`), their place in the city and the lights (`space`), scanner (`radar`), mission targets (`goal`), cheats (`cheat`) |
| `src-tauri` | the launcher program: settings, finding and copying the game, sound output, the running game |
| `ui` | the interface in plain HTML, CSS and JavaScript; the graphics engine is `engine.js`, the menus outside missions are `desk.js`, the films in them `film.js` |
| `docs` | guide and screenshots |
| `third_party` | licences of the Rust libraries |

## Thanks

Many addresses and names inside the game are known thanks to [syndwarsfx](https://github.com/swfans/syndwarsfx) by **Unavowed,
Gynvael Coldwind, mefistotelis** and the other contributors. We use that project as a reference; no code was taken from it. If you
want a port of the game itself rather than an emulated PC, have a look there.

## Disclaimer and rights to the original game

**Rights.** *Syndicate Wars* was developed by **Bullfrog Productions** and released by **Electronic Arts** in 1996. All rights to
the original game, including the name "Syndicate Wars", trademarks, logos, copyright, graphics, sound, music, videos and program
code, belong to Electronic Arts Inc. or their respective owners. This project claims no rights to any of it. The name of the original is
used only to say which game this program works with.

**No affiliation.** This is an unofficial fan project. It is not affiliated with, endorsed, sponsored or supported by Electronic
Arts, GOG or any other rights holder. All other names and trademarks belong to their owners.

**No game content.** Neither this repository nor any release contains files of the original game. You need your own, legally
acquired copy. Please do not ask for game files here and do not share them.

**Screenshots.** The game graphics visible in the screenshots belong to the rights holders. The screenshots only show how
Syndicate Redux works and are not covered by its licence.

**No warranty.** The program is provided as is, without any warranty, and you use it at your own risk. To the extent permitted
by law, the author is not liable for damage such as lost saved games. The terms of the [GPLv3](LICENSE), sections 15 to 17,
apply.

**For rights holders.** If you believe something here infringes your rights, please open an [issue](../../issues). We will look
into it promptly.

## Licence

Copyright (C) 2026 Patrick Pohl

Syndicate Redux is available under two licences, see [LICENSING.md](LICENSING.md):

- **[GPLv3](LICENSE)** for everyone, free of charge: use it, change it, pass it on. If you pass on a version, its source
  code must be available under the GPLv3 too.
- **[Commercial licence](COMMERCIAL.md)** by agreement, for example for a closed-source release on Steam or GOG.

Neither covers the original game: its files, including `MAIN.EXE` and the CD image `game.gog`, must not be added to this
repository or to a release. If you pass on the compiled program, include `LICENSE`, `LICENSING.md` and the `third_party` folder
and say where the source code is. For contributions see [CONTRIBUTING.md](CONTRIBUTING.md).
