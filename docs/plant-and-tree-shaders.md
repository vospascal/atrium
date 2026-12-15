# Shaders for what grows: the list (2026-12-12)

Pascal asked for shaders only, built and judged in the bench, one type at a time, with a picture after
each. This is the list of what grows on the map's kinds of land, what each needs, and the order.

What leads the look is `docs/sketches/` (above all `bos-heide-map.png`, `dutch-nature-tiles-set-1.png`,
`field-kinds-v2.png`): muted, soft greens; crowns made of rounded lobes that shade as one soft ball; grass
as small tufts over the drawing's own colour; heather as mauve patches. The world is the first of June at
53 north (`sun.rs`), and the plants are as they are then, unless Pascal chooses otherwise.

## What we learned from the references

Ideas only; no code or texture of theirs is copied. bevy-grass and bevy_meadow are MIT; bevy_bush_shader
has no licence; the Airborn article and the anime tutorials state none.

- **A crown is many small leaf cards that shade as one ball** (the Airborn trees, Simon Schreibt 2013, and
  `bevy_bush_shader` after it). Each card is a quad turned to the camera, cut out by a leaf mask with a
  hard edge, placed on the crown's surface, and lit with the normal of the crown's sphere at its place,
  not its own: so the whole crown has one soft gradient and a fluffy edge. The bush shader turns each card
  a little by noise and lights it half-Lambert in three colours (dark, middle, light).
- **Grass clumps shade as soft masses** (the anime grass tutorial): the blades take the normals of a
  ground bumped by a cloud noise, not their own, and two greens are mixed by the same noise; one toon band
  (a light and a shadow colour). A dirt colour comes through where a mask thins the grass.
- **A kind of grass is a set of numbers** (bevy-grass's presets): height range, blades a square metre,
  clumps and tufts as cells, a share of another species (cattails, cornflowers, cotton grass), a colour
  from root to tip with the root darker as a cheap occlusion, a drier clump one in five. Its presets name
  what we need: reed marsh 1.2 to 2.0 m, cotton bog 3 to 8 cm with heads to 55 cm, dune marram 0.5 to
  0.95 m blue-grey clumps, rye with cornflowers 1.1 to 1.6 m.
- **Far away, a tuft instead of blades** (bevy_meadow): sparse fanned tufts past a distance, clearings
  round trunks. This app already does the far part by size on the screen (`by_size.rs`).

## The list

Two families of shader: **the tuft** (`plants.wgsl`, a row per kind of ground; four of these exist) and
**the crown** (new: leaf cards on a ball, for trees and bushes; today a crown is a smooth ball in three
flat tones in `shader.wgsl`).

| # | Kind of land (code) | What grows there, 1 June | Family | Now |
|---|---|---|---|---|
| 1 | Wood (`wo`) | Oak and beech, broad lobed crowns | crown | built 2026-12-12 as a mix of the trees of Pascal's reference sheets (`docs/sketches/tree-species-sheet.png`, `tree-silhouettes-summer.png`): oak 35 %, beech 25 %, ash, sycamore maple, hornbeam and small-leaved lime 10 % each (`atrium_tiles::Species::of_a_wood`), each drawn by the general tree from its row of `crates/map-app/src/tree_species.rs`; the wood's edge trees are still plain crowns |
| 2 | Orchard (`or`) | Apple trees in rows, small round crowns on short trunks, red apples (sketch "Polderboomgaard") | crown | built 2026-12-12: the crown on a thicker trunk with apples on it; the orchard's trees made standard trees, 5.5 to 6.5 m |
| 3 | Carr (`ca`) | Alder and willow in wet ground, darker, denser, lower (sketch "Elzenbroekbos") | crown | built 2026-12-12 as alders: a trunk on spreading roots forking low into upright limbs, clumps round them in one oval crown |
| 4 | Willows (`wi`) | Pollard willows: a thick stump and a head of thin grey-green shoots | crown | built 2026-12-12: drawn weeping, by Pascal's choice: clumps of strands over a dome, hanging down |
| 5 | Pasture (`pa`) | Grazed grass, 10 cm | tuft | row |
| 6 | Meadow (`me`) | Grass 40 cm with buttercup, daisy, clover, cuckoo flower | tuft | row |
| 7 | Hay (`ha`) | Grass 60 cm with seed heads | tuft | row |
| 8 | Damp (`da`) | Wet grass 45 cm with dark upright tussocks of soft rush | tuft | row; the rush built 2026-12-13: tussocks placed in the shader, stems a deeper green than the grass fanning out, 0.8 m |
| 9 | Dike (`dk`) | Grass 20 cm | tuft | row |
| 10 | Marsh (`ma`) | Reed 1.5 to 2.5 m with brown-purple plumes | tuft | built 2026-12-13: the year's green shoots 1.5 m, last year's buff stems taller with old pale plumes nodding (the new brown-purple ones come in August) |
| 11 | Heath (`he`) | Heather 30 to 50 cm in cushions (in flower, mauve, only from August), sand between | tuft (cushion) | built 2026-12-15, after Pascal's `open-heide-tile.png` and pictures of single plants: bushes of shoots fanning from a foot, each a leafy stem and a mauve spike, in the drifts the generator lays (`Pieces::drifts`), some bushes mostly green, in flower by choice; hair-grass between; approved 2026-12-15 |
| 12 | Bog (`bo`) | Cotton grass in flower (white heads, May to June), red and green sphagnum | tuft | nothing |
| 13 | Sand (`sa`) | Marram grass on dunes, blue-grey stiff clumps 0.5 to 1 m | tuft | built 2026-12-15: dense tussocks of fine arching blades, some dead, now and then a pale seed spike, in the drifts the generator lays on sand 2 m over high water (`Pieces::drifts`), bare sand between and none on the beach; thickest on the foredune, rarer inland, with short grey dune grass in the generator's drifts behind the crest; approved 2026-12-15 |
| 14 | Crop (`cr`) | Wheat 80 cm, still green on 1 June, in rows; poppies at the edges | tuft (rows) | built 2026-12-15: ripe wheat by choice (Pascal's photographs), a 3 m margin of hay-high grass and wild flowers along each field's edge, plain grass on the bank; the sprayer's tramlines round each field's headland and back and forth across it in U-turns (`layout/fields.rs`), their wheel tracks bare soil; one field in three harvested, stubble with round bales; potatoes and beets not yet |
| 15 | Bulbs (`bu`) | The tulips are topped by 1 June: rows of green leaves | tuft (rows) | nothing |
| 16 | Banks of ditches and canals | Tall grass and reed along the water, as in the sketches | tuft | reed built 2026-12-13: the marsh's reed round each of the generator's clumps of reeds along the water; the tall grass not yet |
| 17 | Pines on the heath (`he`) | Scots pines: a tall bare leaning trunk, a few flat pads of dark needles at its top (sketches "Heide", "Stuifzand") | crown | built 2026-12-12: a tall bare trunk forking high into flat pads of the crown's rosettes |
| 18 | Birches on the bog (`bo`) | A few slender birches, white trunks, small light crowns (sketch "Hoogveen") | crown | built 2026-12-12: a slim white trunk with dark marks to near the top, small clumps along its upper part; the bog's trees made 6 to 9 m |

Two of these are a choice and not a fact: heather is mauve only from August, and the bulb fields are
green by June. The sketch shows the heath in flower.

## The order

1. **Tooling first, where it is slow.** The trees' shader goes into the bench's list so that saving it
   reloads it, as the water and the plants do. A scenario of every kind of land side by side (the swatch
   sheet), and one close-up each, to judge a type in a second.
2. **The crown** (1 to 4): built (2026-12-12) as the sketches' trees are: a crooked trunk forking under the
   crown, a branch to each of a few clumps with gaps between, each clump a dark inside and five-petalled leaf
   rosettes cut by a mask made in the shader, each rosette one of three hard tones (warm lit, the crown's
   colour, a shade); the smooth ball stays for crowns too small on the screen to show a rosette. Each
   kind then got its own shape (willow, pine, apple, birch, alder; rows 1 to 4, 17 and 18), and all their
   trunks one round together (2026-12-12): one smooth curve in short pieces, flaring at the foot, in three
   tones of the sketches' trunk brown with a few long bark lines.
3. **The tuft, better** (5 to 9): the light of the mound rather than of the strip, in three hard tones, and
   bands of taller and shorter grass in flat levels (2026-12-13, from an anime grass scene Pascal pointed
   to); then the mounds leaning with the ground, a smooth noise rather than cells, and drier patches. The
   strips' curve is left: they bend by their lean.
4. **New rows** (10 to 16), each a row and, where it needs one, a form of its own (a plume, a cushion, a
   head, a row of a crop).

After each, a bench picture to Pascal.
