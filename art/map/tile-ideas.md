# Map tile ideas (Pascal's sketches, 2026-12-07/08)

Order agreed so far: finish Dijk & wiel, then the sheep pasture with the campsite, then the rest.
Each tile is built in `60_HEX_TEST` from reusable assets in `32_PROPS` (see `blender/scripts/README.md`).

## Next: sheep pasture with the campsite
Small orange pup tent with guy lines, small stone fire ring with flames, two logs to sit on,
woodpile, two bikes at a post, a tree with a flowering bush, post-and-wire fence, a winding
path, three grazing sheep, flowers in the grass. Sound: crackling fire, sheep.
Replaces the current camp style (ridge tent by the forest pond).

## First set of 8
- Dijk & wiel — in progress (`hex_relief.py`): dike with crest path, wiel pond behind it.
- Holle weg, Stuifzand, Zeeduin, Polderboomgaard, Poldermolen, Veenplassen, Kwelder.

## Second set of 6
- **Rivierveer** — river dock: path down a plank jetty to a small ferry boat, bike at a post.
  Pascal: "river crossing by boat" is a good idea.
- **Eendenkooi** — duck decoy: pond ringed by reeds, wattle fences along the curving pipes
  (vangpijpen), pollard willows, a path round it. Ducks and two swans on the water.
- **Hunebed** — dolmen of big stones under a spreading oak, trodden sand around it, path, heather.
- **Bollenland** — bulb field in stripes (pink, yellow, red), bare soil beds, ditch alongside.
- **Biesbosch-griend** — pollarded willow coppice, creek, small wooden jetty, bundle of rods.
- **Vogelkijkhut** — bird hide (wooden hut) behind reeds by a shallow pool with egrets and
  waders on the mud. Pascal: a good idea.

## Gemaal
A small brick pumping station (tiled roof, green door, two windows) in open pasture. The narrow
polder ditch runs to an intake grate at the foot; a ripple in the higher canal marks the
outlet. A gated footpath runs along the embankment; a pollard willow on the far bank.

## Reusable assets these call for
Ducks, swans, egrets/waders (animated later), sheep; pollard willow; wattle fence; jetty and
boat; bike and post; brick building kit (walls, roof, door, window); intake grate; dolmen
stones; bulb rows; reed belts already exist.

## Third set of 6
- **Wad bij eb** — mudflat at low tide: wet sand flats cut by branching gullies, the sea's edge
  with small waves at the top, salt-marsh grass on two corners, a row of waders in a gully.
- **Knotwilgenlaantje** — row of pollard willows along a straight earth path, a ditch beside
  it with reeds, a plank footbridge with posts, a farm gate where the path leaves.
- **Veenweide met koeien** — open peat meadow, a straight ditch, a plank bridge, three grazing
  black-and-white cows, a heron at the ditch.
- **Rivierstrandje met krib** — small sand beach in a river bend, a stone groyne (krib) of
  blocks running into the water, reeds, two round shrubs, a path down to the beach.
- **Hoogveen** — raised bog: red-brown peat moss and heather, dark bog pools, cotton grass,
  two birches, a plank boardwalk crossing it.
- **Elzenbroekbos** — alder carr: alders on root stools standing in shallow brown water,
  sedge tussocks, a meadow edge with a winding path.

Assets these add: cows, heron, waders on mud; boardwalk; stone groyne blocks; alder on root
stool; birch; cotton grass; mudflat gullies and a sea edge.

## Note on the format
Most sketches are hex tiles with a stepped edge; Dijk & wiel is a square patch with a 5 m bar.
Each tile is built to its own sketch, at the sketch's camera angle and scale, and checked side
by side against it (`docs/sketches/`).
