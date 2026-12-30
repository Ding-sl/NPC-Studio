# 0002: The names of mods beside the full body

- **Date:** 2026-12-30
- **Status:** accepted
- **Discussion:** design session of 2026-12-30, before the code was written

## Context

The panel says which mod each part of a face comes from. The full body of [0001](0001-full-body-preview.md) showed an outfit
without saying what it is or where it comes from. One outfit can involve several mods: one adds the meshes, another the
textures, and a third decides who wears it.

## Decision

- **Show mods** in the full body puts a name beside each thing that is worn, with a line to it. It is off at first and stays
  as it is from one person to the next.
- A name has the thing's name in the game, the mod whose mesh the game uses, and the mod of the textures when that is another
  one. `Skyrim` is the game itself, and nothing is said when nobody knows. These are the rules for hair in the panel. For an
  enchanted thing it is the name of the enchanted one.
- When a thing has several meshes, its biggest piece counts.
- The body has one name as well, with the mods of its biggest mesh and of the skin on it. Skin that is part of a mesh of
  clothes belongs to the body.
- Only what can be seen from the camera has a name. `src/labels.rs` finds that out on the processor with a small picture of
  its own, and only once the camera stands still.
- Under the buttons, one line says who gives the outfit: the mod of SkyPatcher's file, or the first plugin of those that end
  up with the same outfit. A plugin that only repeats what was there before is not named. A mod that changed what is in the
  outfit is named after it.

## Alternatives

- **Only the mod, or also the plugin that wins the record:** the first does not say what the thing is, the second makes the
  names longer than most people need.
- **Always shown, or only under the mouse:** the first covers the sides of the picture all the time, the second never shows
  everything at once.
- **No name for the body, no line for the outfit:** simpler, but both were wanted.

## Consequences

- Files that a tool made again, such as patched meshes, are named after the mod that holds the result, not after the mod they
  were made from.
- A mod that changes a list the outfit picks from is not named, only one that changes the outfit itself.
- Something that is covered from every side is never named.
