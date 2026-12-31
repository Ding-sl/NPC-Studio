# 0001: A full-body preview that only shows

- **Date:** 2026-12-30
- **Status:** accepted, except that it is offered upstream now, see [0003](0003-offer-the-full-body-upstream.md)
- **Discussion:** design session of 2026-12-30, before any code was written

## Context

NPC Studio shows and edits heads. In game a face is seen together with a body and an outfit, and hair is often under a hood.
The program already read armour records and the bone weights of meshes, but used neither. A prototype on a load order of
1,804 plugins showed that outfits can be put on the skeleton with the readers and the renderer that exist.

This is work on a fork. The author of NPC Studio has not been asked for it.

## Decision

- The big preview can show the head or the full body. The full body is only shown: no outfit can be changed, and nothing new
  is saved.
- It lives in the fork, on a branch that starts from version 1.1.2 and both open pull requests. It is not offered upstream
  for now.
- The outfit is the one SkyPatcher gives with `outfitDefault`, otherwise the one in the record. When the game picks from a
  list, the first entry is shown and the window says so. When the outfit hangs on a random template, only the head is shown.
- Everyone is dressed when they are opened. **Hide clothes** shows the installed body of an adult, and **Show body** does the
  same for an adult whose outfit does not cover the torso. The next person is dressed again.
- Children are never shown without clothes. This is decided in `Body::allowed` in `src/outfit.rs`, not in the window.
- Headgear hides the hair as it does in game, and **Hide headgear** takes it off.
- Shields and weapons are left out.

## Alternatives

- **Version 1.1.2 alone as the base:** easier to offer upstream, but without the editor IDs that SkyPatcher's outfit lines use.
- **SkyPatcher later, with or without a warning:** the preview would show the wrong outfit for the people it changes.
- **People without an outfit:** a disabled button or borrowed farm clothes were considered. The installed body after a click
  was preferred.
- **Reflections on metal and softer cloth:** put off. The first version keeps the light of the prototype.
- **Always without headgear:** simpler, but unlike the game.

## Consequences

- The skeleton stands in its rest pose with the arms held out, because the game's animations are not read.
- Metal looks a little dull, since environment maps are not drawn.
- Bodies that a mod such as OBody changes while the game runs are not shown that way.
- Two kinds of records, `OTFT` and `LVLI`, are loaded in addition.
- The branch has to be brought up to date when the author changes the renderer or the window.
