<img src="assets/icon.png" width="96" alt="">

# NPC Studio

Restyle Skyrim SE's people without starting the game.

![NPC Studio with Lydia open](docs/npc-studio.jpg)

NPC Studio is a Windows program that you run from Mod Organizer 2. Pick anyone in your load order, see their face in 3D, and change it. Your changes are saved as a mod of their own, `NPC Studio Output`, with one ESL-flagged plugin, `NPC Studio.esp`. Your other mods are not changed.

## What it does
- **Edit faces:** hair, beards, eyebrows, eyes, scars, war paint, dirt, skin tone, makeup and face shape, with previews on the person.
- **Choose between replacers:** see every face your mods have for someone side by side, and use the one you click.
- **RaceMenu presets:** put a preset on any NPC it fits.
- **Restyle a group:** get suggestions for a whole town, hold or mod, and approve them person by person.
- **Fix mismatched faces:** find replacer faces that another plugin partly hides, and repair them.

| Choose a face | Restyle a group |
| --- | --- |
| ![Three faces for Jenassa](docs/choose-a-face.jpg) | ![New looks for Grand Solitude](docs/restyle-a-group.jpg) |

## Install
1. Download NPC Studio from [Nexus Mods](https://www.nexusmods.com/skyrimspecialedition/mods/205970) and extract it to a folder of its own. It is a program, not a mod.
2. Add `NPC Studio.exe` to Mod Organizer 2's executables and run it from there.
3. After the first save, press F5 in MO2, tick `NPC Studio Output` and `NPC Studio.esp`, and keep `NPC Studio.esp` at the bottom of the plugin list.

NPC Studio needs Skyrim Special Edition or Anniversary Edition and a graphics driver with OpenGL 3.3. It is tested with Mod Organizer 2 and the Steam version of the game. A user has also confirmed that it works with Vortex when added as a tool. Without MO2 it saves into Skyrim's Data folder, and finding mismatched faces only works with MO2. The GOG, Epic and Microsoft versions have not been tried on a real installation yet.

If something goes wrong, open an issue with the person's name, the mod their face comes from, and `NPC Studio log.txt`, which is next to the program. The log can contain folder names from your PC, so look through it first.

## Build
With a normal Rust install on Windows:

```
cargo build --release --bin npcstudio
```

## Options

- `--game <game folder> --instance <MO2 instance> --profile <name>` opens a profile without MO2.
- `--open <editor id>`, `--search <text>`, `--home <plugin>` set the starting view.
- `--output <folder>` saves somewhere else.

## Source layout
- `src/bsa.rs, esp.rs, nif.rs, tri.rs, dds.rs` - readers for Skyrim's files
- `src/vfs.rs, setup.rs` - load order, archives, loose files (through MO2, or straight from an MO2 profile)
- `src/home.rs, start.rs, letters.rs` - finding the game and MO2 on any PC, the start page without MO2, letters of other languages
- `src/face.rs` - NPC records, head parts, face morphs, skin tint layers
- `src/scene.rs` - one head: exported or rebuilt, with edits applied as differences
- `src/save.rs, safe.rs, espw.rs, nifw.rs, bc7.rs` - saving: plugin, face mesh and skin texture writers, with read-back checks; `safe.rs` keeps the files on disk whole (all or nothing, a good copy, one program at a time)
- `tools/check.py` - checks a saved mod the way the game reads it; shares no code with the program
- `src/faces.rs, chosen.rs` - every face the installed mods have for a person, and the one chosen for them (`NPC Studio/chosen faces.txt`)
- `src/preset.rs, shelf.rs` - RaceMenu presets (`.jslot`): finding them, making a face from one, and the list in the window (`--presets 1` opens it for a test)
- `src/render.rs` - OpenGL 3.3 renderer
- `src/main.rs, ui.rs, finish.rs` - the program window; `finish.rs` has saving, the bar on top and the finish screen; `walk.rs` next and previous person; `choose.rs` all faces of a person side by side (`--faces 1` opens it for a test); `group.rs` new looks for a whole group; `notices.rs` warnings (`--warn order,misfits,fix,newer` shows them for a test)
- `src/reset.rs` - everyone back to how the mods made them
- `src/suggest.rs` - suggests looks for a whole group: measures every hair, beard and brow, keeps to what suits the person, spreads the styles, lends faces to people nobody worked on
- `src/shades.rs, likes.rs, picks.rs` - names and order of the hair colors, the favorites file (`NPC Studio favorites.txt` beside the program), and both in the window
- `src/bin/probe.rs` - test tool: `colors`, `rebuild`, `solve`, `tint`, `audit`, `plain`, `pack`, `nifcopy`, `espcopy`, `savetest`, `swaptest`, `resave`, `misfits`, `repair`, `flagdiff`, `skins`, `versions`, `twins`, `choosetest` (needs `OUT` to be a new folder), `breaktest` (random mixed changes over several saves, also needs `OUT`), `cuttest` (`OUT` is a saved mod: a save cut off or refused at every step), `offtest` (`HAIR`, `PROFILE2`: a needed mod switched off for a while), `gaps` (people whose plugin and face file name different pieces), `fuzz` (damaged files through everything that reads them, about a minute; `SEED`, `MUCH`), `digest` (numbers to compare two versions of the readers), `suggest` (before and after sheets), `suggesttest`, `saved`, `folk`, `forms`, `lineup`, `types`

Files that a save replaces are kept in `NPC Studio/originals` inside the output mod.

## How it was made
The code was written by Claude (Anthropic's AI). The idea, the design decisions and the testing on a real modlist are iFlob's.

## License
Copyright (C) 2026 iFlob

NPC Studio is free software under the [GNU General Public License](LICENSE), version 3 or any later version. It comes without any warranty.

The libraries and fonts it contains have their own licenses, listed in [THIRD-PARTY-LICENSES.txt](THIRD-PARTY-LICENSES.txt). Put both files in every download.

NPC Studio contains no Skyrim files. The Elder Scrolls and Skyrim belong to Bethesda Softworks, which has no part in this program.

Mods in the pictures: [Northbourne NPCs of Whiterun Hold](https://www.nexusmods.com/skyrimspecialedition/mods/35404), [Jenassa DF Edition](https://www.nexusmods.com/skyrimspecialedition/mods/164775), [KS Hairdos SSE](https://www.nexusmods.com/skyrimspecialedition/mods/6817) and [Grand Solitude](https://www.nexusmods.com/skyrimspecialedition/mods/157506).
