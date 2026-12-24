# Irish and English beaches: a brief to choose from

Gathered 2026-12-24, after Pascal asked for more rocky beaches: Cornwall first, then Portrush (Whiterocks), Ballybunion
and some typical English beaches. Nothing here is built. Pascal chose the Irish
beaches first (2026-12-24): Portrush, then Ballybunion.

Marks, as in `docs/cornwall-coast-figures.md`: **M** a measured figure, **T** a typical value, range or description,
**P** seen or sampled on a photograph (ours, rough), **L** a lower-grade source (tourism, forum, walk page). "Not found"
means not found in what could be read; a number then has to be chosen by eye and named so. A tile is 29.44 m.
Colours are median sRGB of a box on one or two Wikimedia Commons photographs: they depend on light and exposure, so
read them as a start for the eye, not as figures.

## The short answer

- **Irish coasts are variations, not new landscapes.** Portrush is the chalk coast with a sand beach and dunes.
  Ballybunion is the Cornish coast with brown-black bedded rock and long sand beaches. Each gets its own entry in the
  coast list (its own rules, version and share number), made from the rules of the coast it varies.
- **Both need the same two new things, and so do Norfolk and Devon:**
  1. **A cliff standing behind a sand beach.** Today rock is cut off by a cliff only where it meets the sea; where it
     meets other land, a sand tile too, it comes down under a grassy scarp (tiles README, "Chalk stands as downs"). The
     pocket beach covers only a short shore (to 400 m) between shoulders.
  2. **Arches and stacks.** None exist (tiles README, known gaps). A height field cannot overhang, so an arch has to be
     a model, placed like a groyne's stones or a lighthouse. A stack smaller than a tile is a model too, or what the
     reefs being built for Cornwall (`claude/cornwall-rocky-shore-*`, not finished when this was written) can give:
     read that work first.
- **The tide is one number for every map**: 1.4 m, the Dutch coast's (`TIDE_RANGE_METRES`). Portrush's 1.6 m fits it.
  The others have 3.3 to 4.2 m, so their low water would show far too little rock and sand until a coast has its own
  tide. This is one more shared piece.

## Recommended order, least work first

| # | beach | made from | new for it |
|---|---|---|---|
| 1 | Northumberland (Bamburgh, Dunstanburgh) | Dutch beach and dunes, slate for the crag, Cornwall's reefs | black columnar rock, tide 4.1 m |
| 2 | Portrush Whiterocks | chalk | beach under a cliff, arch and stacks, dark basalt at places |
| 3 | Ballybunion | Cornish, and what 2 built | bedded sandstone look, tide 4.2 m |
| 4 | North Norfolk (Cromer, Overstrand) | chalk's slip, Dutch groynes, beach under a cliff | an earth cliff that slumps, tide 4.2 m |
| 5 | Red Devon (Ladram Bay) | chalk or slate cliff, stacks | red rock, a pebble beach, tide 3.3 m |
| 6 | Chesil Beach | sea and marsh only | a shingle ridge as a kind of its own, a lagoon behind it |

The order is a judgement from what the code already has, not a measurement. Chosen: 2, then 3; 1 costs little whenever
it is wanted.

---

## 1. Portrush Whiterocks, Northern Ireland

**Recognised by:** white cliffs with arches, standing right behind a long golden beach, green on top and dunes to one
side.

Checked: it **is** white limestone (the Ulster White Limestone, a hard chalk) with caves, arches and stacks. Basalt
**does** lie over it in this district, but not as a black band along the whole face: the citation names a basalt cap on
the cliffs landward of the Gulls Point arch at the east end, and a fault at Dunluce brings the basalt shore back
([ASSI citation][wr-pdf], [Ulster White Limestone][uwl]). The Instagram reel was not opened (it asks for a login).

| feature it must have | real size | source |
|---|---|---|
| Near-vertical chalk cliffs behind a platform with inlets and small bays | 2 km east of Curran Strand (68 tiles) | M, [ASSI citation][wr-pdf] |
| Cliff height | **not found**. P: the arch cliff is several times a person's height; chalk's plain 16 m is near it by eye | |
| Slope-over-wall profile (grown-over slope above the wall) | angles not found | T, [ASSI citation][wr-pdf] |
| Arches, caves, blowholes, stacks out of the sand, best at both ends; Gulls Point arch | sizes not found | T, [ASSI citation][wr-pdf] |
| The Riggin, a fallen cave the sea enters through a narrow chalk ridge | size not found | T, [ASSI citation][wr-pdf] |
| Long sand beach, running on as East Strand | about 3 miles (4.8 km, 163 tiles) with East Strand; L, sources disagree | L, [Visit Portrush][vp] |
| Dunes at the west end, marram and bracken | height not found | T, [ASSI citation][wr-pdf] |
| Low white boulders with green weed at the cliff foot | P | [Commons][c-wr] |

- **Colours (P):** sand dry in sun `#e4cca8`, damp `#a08571`. Rock off-white to pale grey with dark streaks (no clean
  sample); chalk's face colours will do to start.
- **Grows:** red fescue and other grasses with low gorse on top; thrift, sea campion, bird's-foot trefoil where thin;
  marram and bracken on the dunes ([citation][wr-pdf]).
- **Birds:** black guillemot (nests in caves and cracks), peregrine ([DAERA][daera]).
- **Tide (M):** springs 1.6 m (2.1 to 0.5), neaps 0.6 m ([NTSLF, Portrush][t-pr]).

| reuse | new |
|---|---|
| Chalk: face, raised downs, scarp inland, hanging valleys | A sand beach under the cliff |
| Dutch: beach, bar and muis, foredune and dunes | Arch and stack models |
| Cornish: heath and grass on top, paths | Basalt: a dark cap or shore at one end |

**Where the cliff meets the beach** (looked for 2026-12-24, both Irish beaches; no published figure found):

- Whiterocks' sand is "backed by an extensive sand dune system, with rocks, cliffs and caves at its eastern end",
  about 3 km with Curran Strand (T, [bathing water profile][wr-bwp]).
- P, [Commons][c-wr]: the white face drops straight onto flat beach sand, with no dune or platform between; dark
  cobbles lie against it in places (under an arch, about as big as a child's head to a boulder of 0.5 m); two white
  stacks stand out of the sand. Behind the east end the ground is two white tiers with grass ledges between.
- P, [Commons][c-bb]: at Ballybunion the flat sand runs to the foot of the dark cliff; little rubble at the foot.
- Cliff height and how high the sand stands against the rock: **not found**. The map's wall stands on the sand's
  3 m, about 1.5 m over the beach's berm (by eye).

## 2. Ballybunion, County Kerry

**Recognised by:** a dark layered stack with an arch through it standing in shallow surf, low dark cliffs with long
grass, golden sand.

Checked: the rock is **not limestone or slate**. It is Upper Carboniferous (Namurian) **sandstone in flat beds** (Ross
Sandstone) over **black shale** (Clare Shale) ([SEPM, Leck Point to Bromore West][sepm], [SEPM, Clare Basin][sepm2];
both describe the cliffs just north of the town).

| feature it must have | real size | source |
|---|---|---|
| Dark cliffs of level beds, ledged, turf to the edge | height **not found** | P, [Commons][c-bb] |
| The Virgin Rock: an arch in a flat-topped stack, seen from the cliff walk over Nuns' Beach | size **not found**. P: about as high as the cliff behind it | L, [Ballybunion][bb-nun], [Rexby photo][rexby] |
| Two town beaches parted by a headland with a castle ruin on top | lengths not found | T, [Wikipedia][bb-w] |
| Long Strand south of them, with big dunes (a golf course on them) | 3.2 km (109 tiles); dune height not found | T, [Wikipedia][bb-w] |
| A small horseshoe cove under the cliff (Nuns' Beach), reached by a rope | size not found | L, [Ballybunion][bb-nun] |
| A blowhole (Nine Daughters' Hole) | size not found | L, [Ballybunion][bb-nun] |
| A cliff path, cut back by falls; the cliff at the golf course has gone back 10 to 20 m since 1951 | | L, search summary of the golf club's history, [golf club history][bb-golf] |

- **Colours (P):** sand `#b2956d`; cliff in shade `#2d2b1f` (`#191712` to `#4b452d`); lit rock grey-brown.
- **Grows:** long grass and thrift on the edge (P). A species list for these cliffs: not found.
- **Birds:** chough (the one to show), fulmar, peregrine, shag. Figures are for Kerry Head, the next headland south:
  about 30 pairs of chough, 421 of fulmar, 8 of shag, 2 of peregrine ([NPWS synopsis][kh]).
- **Tide (T):** springs 4.2 m (4.9 to 0.7 above chart datum), neaps 1.8 m, at Carrigaholt across the river mouth
  ([eOceanic][t-bb]). No figure for Ballybunion itself.

| reuse | new |
|---|---|
| Cornish: cliffs, coves with pocket beaches and streams, small fields | Level beds in the face (slate's beds, turned flat) and its colours |
| Portrush: beach under a cliff, arch and stack models | A flat-topped stack with an arch |
| Dutch: long strand and high dunes | |
| Cornwall branch: reefs and foam | |

## 3. Northumberland: Bamburgh and Embleton Bay

**Why this one:** a wide, empty sand beach with dunes, black rock crossing it, a crag with a castle. It differs from
the Dutch coast by the rock, and it is the richest for birds.

| feature it must have | real size | source |
|---|---|---|
| Beach of mobile sand with dark dolerite outcrops, Bamburgh to Seahouses | 5 km (170 tiles); width not found | T, [JNCC survey, search summary][mncr] |
| Dolerite (Whin Sill) on the foreshore, Harkess Rocks to Budle Point | 2 km (68 tiles) | T, [JNCC survey][mncr] |
| A crag of black columnar rock into the sea (Gull Crag, Dunstanburgh) | up to 30 m high (about 1 tile wide is P) | T, [Wikipedia][dun] |
| Slab-like rock shores dipping east | sizes not found | T, [JNCC survey][mncr] |
| Dunes with marram and lyme grass, climbing onto the rock at Bamburgh | height not found | T, [JNCC dunes SAC][ndunes] |
| Low weed-covered reefs and dark round boulders in the bay | sizes not found | P, [Commons][c-emb]; T, [Embleton Bay][emb] |
| A castle on the crag | not sized here; a model, can wait | |

- **Colours:** sand "ruddy gold" ([Wikipedia][emb]; our overcast sample `#858180` is useless for it); crag in shade
  `#21221c` (P).
- **Grows:** marram, lyme grass, sand couch; bloody crane's-bill and dune helleborine behind ([SAC][ndunes]).
- **Birds:** sanderling, bar-tailed godwit, purple sandpiper, eider, scoters ([BirdGuides][bg], L). The Farne Islands
  offshore: about 200,000 seabirds in summer, puffin, guillemot (39,059 birds in 2026), arctic tern, fulmar, kittiwake
  ([National Trust 2026][farne]).
- **Tide (T):** springs 4.1 m, neaps 2.1 m ([JNCC survey][mncr], a wider stretch of coast).

| reuse | new |
|---|---|
| Dutch: beach, dunes, dune valleys, sandbanks | Black columnar face (slate with other colours and upright joints) |
| Slate: the crag and headland | Its own tide |
| Cornwall branch: reefs on the foreshore | Castle model (optional), offshore rock islands |

## 4. North Norfolk: Cromer and Overstrand

**Why this one:** soft cliffs of clay and sand that slide, a sandy beach ruled by wooden groynes. This is also the
"pleasure beach with groynes".

| feature it must have | real size | source |
|---|---|---|
| Unconsolidated cliffs | 20 to 50 m Cromer to Overstrand, up to 60 to 70 m | T, [SMP6 App. C][smp6], [SAC][over] |
| Great rotational slides, mudflows, slumped terraces and hollows | one fall has taken 40 m of cliff top | T, [SMP6][smp6]; P, [Commons][c-trim] |
| Retreat | about 1 m a year; 1.4 to 1.7 at Trimingham | M, [SMP6][smp6] |
| A near-vertical band of hard clay at the foot, where bare | up to several metres | T, [GCR33 ch. 9][gcr33] |
| Sandy beach with a thin veneer of pebbles, over a chalk platform | width not found | T, [SMP6][smp6] |
| Timber groynes | first built 1875 (Cromer), 1890 (Overstrand); spacing and length **not found** | T, [SMP6][smp6] |
| Sea wall and promenade below the town, cliff regraded and grassed there | size not found | T, [SMP6][smp6] |
| Freshwater seeps with small reed beds on the slumps | | T, [SAC][over] |

- **Colours (P, T):** slumped sand and clay `#a39b6d`, wet mud `#706c51`, beach `#a38a6d`; the tills grey to grey-blue,
  the sands pale yellow to yellow-brown ([GCR33][gcr33]).
- **Grows:** bare earth, then weeds, grass and scrub, in a cycle ([SAC][over]).
- **Birds:** sand martin colonies in the sandy face, fulmar (L: [RSPB forum][sm], [Norfolk Wildlife Trust][nwt]). No
  count found.
- **Tide (M):** springs 4.2 m (5.0 to 0.8), neaps 2.1 m ([NTSLF, Cromer][t-cr]).

| reuse | new |
|---|---|
| Chalk: the slipped ground (lowered tiles) and raised plateau | An earth face in bands of brown, grey and yellow |
| Dutch: groynes of poles, bar and muis, rock armour as stone groynes' boulders | Slumps reaching onto the beach |
| Portrush: beach under a cliff | Sea wall (optional) |

## 5. Red Devon: Ladram Bay, Sidmouth

**Why this one:** the colour. Red cliffs and red stacks in blue water over a pale pebble beach.

| feature it must have | real size | source |
|---|---|---|
| Vertical red sandstone cliffs (Otter Sandstone, Triassic) | 25 to over 40 m at Ladram (L); up to 60 m at Otterton Ledge | T, [GeoGuide, search summary][gg], [Red Coast walk][red] |
| Several stacks in the bay on a harder base band | heights **not found**. P: near the cliff's height, narrower than a tile | T, [Wikipedia][lad]; [Commons][c-lad] |
| Caves and arches along joints (the last arch fell 1925) | | T, [Red Coast walk][red] |
| Strong level and cross bedding, honeycombed | | T, [Red Coast walk][red] |
| Higher cliff nearby: red wall below, gentler greener mudstone above (High Peak) | height not found | T, [Red Coast walk][red] |
| Pebble beach of flint and chert | width not found | T, [Red Coast walk][red] |
| Rock platform with pools at the west end | size not found | T, [Red Coast walk][red] |
| Grass, scrub and woods to the edge | | P |

- **Colours (P):** stack `#6a2f0f` to `#704e28` (lit faces orange-brown); pebbles `#d1b4a2` (`#938585` to `#d4cac1`).
- **Grows:** species for these cliffs not found.
- **Birds:** for Ladram not found. Kittiwakes and cormorants nest on the same red cliffs at Sandy Bay
  ([Red Coast walk][red]); waders and wildfowl behind the shingle spit of the Otter.
- **Tide (M, Exmouth Marina, 2026 predictions):** springs 3.3 m (1.94 to -1.35 m OD), neaps 1.4 m
  ([Coastal Monitoring][cco]).

| reuse | new |
|---|---|
| A rock kind's cliff, raised downs, valleys | A red kind or a red palette |
| Portrush: stack and arch models, beach under a cliff | A pebble beach (chalk's shingle foot, much wider) |
| | Its own tide |

## 6. Chesil Beach, Dorset

**Why this one:** unlike anything we have: one bank of pebbles 28 km long with a lagoon behind it.

| feature it must have | real size | source |
|---|---|---|
| A single ridge of shingle | 28 km long; 150 to 200 m wide along the lagoon (5 to 7 tiles), 155 m at Abbotsbury | M, [Wessex Coast Geology][wcg] |
| Crest | 6.9 m above high water at Abbotsbury; about 14 m above mean sea level at Chiswell; other sources 15 m | M, [Wessex][wcg], [Wikipedia][ch-w] |
| Pebbles graded along it | pea-sized at West Bay to about 5 cm at Chiswell | T, [Wikipedia][ch-w] |
| Side slopes and the spacing of the cusps | **not found** | |
| The Fleet, a shallow tidal lagoon behind | 13 km long, 180 m to 800 m wide, to 3 m deep | M, [Wessex][wcg], [Wikipedia][ch-w] |
| Bare seaward face; plants only on the stable back | | T, [Wessex][wcg] |

- **Colours (P, T):** from far a mid grey-brown, `#727473` (`#20232c` to `#b3aeab`); yellow-brown flint, pale and black
  chert ([Wessex][wcg]).
- **Grows:** sea kale, sea pea, yellow horned poppy, sea campion, thrift, sea beet, orache; shrubby sea-blite on the
  lagoon side ([SAC][chsac], [habitat H1220][h1220]); eelgrass in the Fleet.
- **Birds:** little tern (38 pairs in one season) and ringed plover nest on the pebbles ([RSPB][rspb], L); mute swans at
  Abbotsbury, little egret, waders ([Wikipedia][ch-w]).
- **Tide (M):** springs 3.3 m, neaps 1.6 m at West Bay (1.95 to -1.32 m OD; [Coastal Monitoring][cco]). In Portland
  Harbour, the other side, only 1.9 m ([NTSLF, Weymouth][t-wm]).

| reuse | new |
|---|---|
| Marsh and tidal flats on the lagoon side, sea tiles as the lagoon | A shingle kind: ridge profile, pebble ground, its own plants (a new share code format) |
| Stream and creek rules at the lagoon's mouth | Waves breaking straight onto a steep bank, no bar |
| | Its own tide |

---

## Sources that could not be read

The GCR chapters on Chesil (c6) and Northumberland (c11) and the JNCC sector 5 report are over the reader's size limit
(sector 5 is cited from search summaries); the Scottish GeoGuide pages ask for a login; geograph.org.uk asks for a
human check. These would give most of the missing heights and widths if someone downloads them.

[wr-bwp]: https://www.daera-ni.gov.uk/sites/default/files/2026-06/NEW%20DRAFT%20Portrush%20%28Whiterocks%29%20bathing%20water%20profile%202026.pdf
[wr-pdf]: https://www.daera-ni.gov.uk/sites/default/files/publications/doe/White-Rocks-ASSI-citation-documents-and-map.pdf
[daera]: https://www.daera-ni.gov.uk/protected-areas/white-rocks-assi
[uwl]: https://en.wikipedia.org/wiki/Ulster_White_Limestone_Group
[vp]: https://visitportrush.co.uk/white-rocks-portrush/
[c-wr]: https://commons.wikimedia.org/w/index.php?search=Whiterocks+Portrush&ns6=1&title=Special%3ASearch
[t-pr]: https://ntslf.org/tides/uk-network/predictions-hilo?port=Portrush
[sepm]: http://www.sepmstrata.org/page.aspx?pageid=462
[sepm2]: https://sepmstrata.org/page.aspx?pageid=154
[bb-nun]: https://www.ballybunion.ie/things-to-do/attractions/nuns-beach-ballybunion.html
[bb-w]: https://en.wikipedia.org/wiki/Ballybunion
[rexby]: https://www.rexby.com/nl/Irishpix/ttd/stunning-irish-beach-destination-1
[bb-golf]: https://www.ballybuniongolfclub.com/the-club/general-history/
[c-bb]: https://commons.wikimedia.org/w/index.php?search=Ballybunion+cliffs&ns6=1&title=Special%3ASearch
[kh]: https://www.npws.ie/sites/default/files/protected-sites/synopsis/SY004189.pdf
[t-bb]: https://eoceanic.com/sailing/harbours/93/resources/
[mncr]: https://data.jncc.gov.uk/data/a8574bd9-38fc-4e1a-8cf5-20589ee8d169/jncc-mncr-sector-5-part-2.pdf
[dun]: https://en.wikipedia.org/wiki/Dunstanburgh_Castle
[emb]: https://en.wikipedia.org/wiki/Embleton_Bay
[ndunes]: https://sac.jncc.gov.uk/site/UK0017097
[c-emb]: https://commons.wikimedia.org/w/index.php?search=Embleton+Bay+rocks&ns6=1&title=Special%3ASearch
[bg]: https://birdguides.com/sites/site/87194/
[farne]: https://www.nationaltrust.org.uk/services/media/2026/november/severe-winter-takes-toll-on-farne-islands-seabirds-as-annual-census-reveals-mixed-fortunes
[smp6]: https://environment.data.gov.uk/shoreline-planning/documents/SMP6%2FAppendix%20C%20-%20Baseline%20Processes.pdf
[over]: https://sac.jncc.gov.uk/site/UK0030232
[gcr33]: https://data.jncc.gov.uk/data/c9bdfe0b-ca6f-4a90-87a6-d03f64e8124c/gcr-v33-mass-movements-c9.pdf
[c-trim]: https://commons.wikimedia.org/w/index.php?search=Trimingham+cliffs+slump&ns6=1&title=Special%3ASearch
[sm]: https://community.rspb.org.uk/chat/f/the-tea-rooms/201054/sand-martins/1238684
[nwt]: https://www.norfolkwildlifetrust.org.uk/KayCliffs
[t-cr]: https://ntslf.org/tides/uk-network/predictions-hilo?port=Cromer
[gg]: https://geoguide.scottishgeologytrust.org/page/2385
[red]: https://geographysouthwest.co.uk/wp-content/uploads/2020/04/PTW-The-Red-Coast.pdf
[lad]: https://en.wikipedia.org/wiki/Ladram_Bay
[c-lad]: https://commons.wikimedia.org/w/index.php?search=Ladram+Bay+stacks&ns6=1&title=Special%3ASearch
[cco]: https://coastalmonitoring.org/realtimedata/TidePredictions2026.pdf
[wcg]: https://wessexcoastgeology.soton.ac.uk/chesil.htm
[ch-w]: https://en.wikipedia.org/wiki/Chesil_Beach
[chsac]: https://sac.jncc.gov.uk/site/UK0017076
[h1220]: https://sac.jncc.gov.uk/habitat/H1220
[rspb]: https://community.rspb.org.uk/ourwork/b/rspb-england/posts/best-year-ever-on-chesil-beach-for-tiny-south-west-seabird
[t-wm]: https://ntslf.org/tides/uk-network/predictions-hilo?port=Weymouth
