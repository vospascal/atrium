# atrium-earshot

From a map and a place: what is heard there. No audio, no graphics, no device; depends on `atrium-tiles` only.

```rust
let earshot = Earshot::new(&map);              // once for each map
let beds = earshot.heard(listener, air, sea);  // loudest first; under 20 dB(A) left out
let beds = earshot.follow(listener, air, sea, &mut held);  // the same for a walker: `held` keeps the wood heard before
let voices = earshot.voices(listener, air, sun_degrees, &callers, &beds, &mut held);  // who calls, at most ten
let nearest = earshot.nearest(east, north);    // wood, reed bed, running water: bearing and distance, heard or not
```

`cargo run -p atrium-earshot --example heard -- --coast dutch --size 30x26 --seed 1 --wind 6,225 --rain 2 --waves 1.0`
prints a start map as text with listener places and what is heard at each. Levels are A-weighted equivalent dB SPL.

## Decisions that look wrong and are right

- **`Earshot` holds the shore** instead of a free `heard(map, ...)`: reading a 100x100 map (rays over the sea)
  takes 12 to 15 ms in a dev build, a call of `heard` about 0.1 ms, and it is asked ten times a second.
- **The sea's tiles are the only sea.** A lake, pond, ditch, river or canal is a water kind that is not the sea and
  never gives surf. A sea edge counts when the land across it is not water and not salt marsh (the plants take the
  waves' energy), and the open sea reaches it: a ray over sea tiles, straight out from the edge or 40 degrees to
  either side, leaves the map. That keeps the inner banks of the Dutch estuary (sea tiles, inland of the dunes)
  quiet. Sea closed off by land gives nothing. A sea dike (grass or a crop beside the sea) does break waves.
- **A line source, exactly.** Each edge gives the angle it takes up over 2 pi times the distance beside it, the
  integral of 1/(2 pi r^2) along it. So 3 dB a doubling near a long shore and more far off come out of the sum.
  Times 0.866, as the hex shore zigzags 2/sqrt(3) times as long as the coast it stands for.
- **The width** is the smallest stretch of bearing that holds 90 % of the intensity, each edge's spread evenly over
  the angle it takes up. The bearing is the intensity's mean direction, or the loudest degree when all round.
- **A beach listener at a corner or on a spit** hears from between two shores: rightly.
- **The wind is one bed all round** (360), bearing = where the wind comes from, level = each cover's intensity
  weighted by its share of the tiles within 100 m. Bare sand and water are silent; chalk and slate tiles count as
  their turf, not as rock. **Trees are not in it**: they are the wood's own bed, and would be heard twice. Reeds are
  in it only while no reed bed is a bed of its own.
- **A wood is an area, not a line at its edge.** Each tile is a disc that sounds evenly (the closed integral of
  1/d^2, so nothing jumps as one walks over a tile's middle), less what the leaves of its own wood between it and the
  listener take. That gives the edge, the fall with distance and "all round" inside from one number. A second wood in
  between shadows nothing: there is no occlusion.
- **The width of a stand is the stretch holding 90 % of the intensity over 0.9**, so an even stretch gives itself
  and the inside of a wood 360 (90 % of all round is 324). The surf's is not divided.
- **One wood or reed bed and one water at a time** (`choice.rs`), the loudest, held until another is 3 dB louder. A
  walk from one wood to another changes once.
- **A bed 10 dB under all the others together is dropped.** Without it a wood is "heard" for a kilometre through
  the wind in the grass at one's feet.
- **A reed marsh is a marsh that no sea tile touches**; one that touches the sea is salt meadow, heard as grass. The
  layout's own rule asks for salt water, this one for a sea tile. The Dutch and chalk start maps have salt marshes
  only; the Cornish creek heads have reed marshes of 2 to 4 tiles, all beside woods that are louder, so **no start
  map lets one hear its reeds**: paint a reed bed in the open to.
- **Ditches, canals, ponds and lakes are silent**: `TileKind::flow_speed` says 0.02 and 0.05 m/s, and water sounds
  where it breaks. One stream tile alone (a duck decoy's pipe) is still water.
- **A river and a mouth are silent and a weir is not here**: the map has no weir and no drop of the water at a mouth,
  and a river 0.5 m/s fast and metres deep does not break. A level for them would be invented.
- **The air has two winds.** `wind_speed`, the mean, decides whether the wind is heard at all; `wind_now`, the wind
  of the moment near the listener, gives its level. One wind for both would drop the bed in every lull of a light
  wind. The gusts are the caller's: this crate makes none.
- **The rain is one bed all round** (360), its level what the rain makes on the tiles within 100 m, leaves and open
  ground each by its share. There is no threshold rate: the law itself puts a drizzle under 20 dB(A) on open ground
  (0.10 mm/h), and nothing falling (0 or less) gives no bed.
- **Rain on grass, crops, sand, water and rock is heard as rain on gravel.** Only leaves and a bare gravel lot were
  measured; a level invented for each of the others would say more than anyone knows.
- **What is heard is chosen in the mean wind, how loud it is follows the wind of the moment** (`gust.rs`), the wood and
  the reeds as the grass. Chosen in the wind of the moment, a gust would cover a stream and each lull bring it back. The
  gust in a wood is the one round the listener, not the one at the wood: some seconds early or late, 100 m off.
- **The rain covers too**: it is among what a wood or a stream has to be heard over, so a cloudburst takes a stream away.

- **Voices are not beds.** A bed is a stretch of land, always there; a voice (`voices.rs`) is one creature at one place
  that calls and rests. Its level is that of a call, and it is given twice: at the listener, by which it is chosen, and
  at 1 m less the wind's shadow, for a player that does distance and air itself.
- **Sixteen in all: six places for the beds, ten for the voices** (`MOST_VOICES`), each side its own. A voice never takes
  a bed's place, so a bird cannot switch the wind off, and a free bed place is not lent out.
- **The map's own singers are here, the drawn creatures are not** (`singers.rs`). Songbirds, frogs and crickets have no
  body on the map, so their place is a rule over the tiles; a gull is a `Caller` the map app hands in.
- **A singer lives on the tile whose own number is the lowest within its distance.** No two of a kind are nearer than that,
  the smallest copse still has one, and a painted tile moves only the singers near it.
- **Two of a kind in one direction are one voice**, the louder, under 10 degrees apart, and two again past 15; measured
  as the way between them against the nearer's distance, so passing one close by does not merge it with one far behind.
- **Who is heard is held as the beds are**: 3 dB before another takes its place. The mean wind chooses, not the gust.
- **The weather that silences a kind has to drop to 0.8 of it before it calls again**, or a wind about the limit would turn
  a wood on and off.
- **The day is the sun's height, not the clock**, so it holds on any day of the year. The season is the caller's: the map has
  one day, the first of June, when all of these do call.

## The laws and their sources

| What | Source | Read? |
|---|---|---|
| Surf level against significant wave height (53 dB(A) at 0.2 m, 68 at 0.7, 71 at 1.2, 77 at 1.9) | Bolin and Åbom, JASA 127 (2010), as the model line of figure 4 in Bolin's doctoral thesis (KTH 2009) | the thesis chapter and figure, not the paper |
| **The distance those levels hold at: 10 m. NOT CONFIRMED** | none found: the thesis and the abstract quotations do not say | by guess. Tollefsen and Byrne (Canadian Acoustics 39, 2011, read) measured about 62 dB(A) at 20 m for 1 m waves behind 1 m grass on a 6 m cliff (this law gives 67.5 there). 5 m instead of 10 would lower every surf level 3 dB, 20 m would raise it 3 dB |
| Beyond the measured heights, level with H^2.5 | the energy waves give up | by choice |
| Air: 3.57 dB/km (1 kHz, 10 °C, 80 %) | ISO 9613-1 formula | computed |
| Ground: `4.8 - (2 hm/d)(17 + 300/d)` | ISO 9613-2, 7.3.2 | from knowledge of the standard, not reread; faded in from 200 to 400 m by choice |
| Upwind shadow, up to 15 dB, from 10 times the height sum | ISO 9613-2 gives downwind figures only | **by ear**; only the sign is tested |
| Grass: `L_A95 = 22.7 + 22.6 log10(v2m)`, L_Aeq 9 dB above | Boersma, JASA 101 (1997) | secondary quotations only; 9 is the middle of the quoted 6 to 13 |
| Wood: a square metre sounds at 60.4 dB at 5 m/s (intensity times m^2, spread over a half sphere) | Bolin's licentiate thesis (KTH 2006), table 2: 59.5 dB(A) at the edge and 56.8 at 10 m from a wood 155 m wide, 55.2 at 29 m from one 120 x 30 m, 5.1 to 5.2 m/s, conifers | the thesis. Summed here: 58.4, 56.0 and 51.4 at 5 m/s against 59.0, 56.3 and 54.9 measured |
| Wood: 30 log10(v) | Fégeant (1999), as Bolin quotes it: 20 χ log10(v), χ 1.5 to 2.7; sites fit 23 to 35 | the thesis; not the 1999 or 2009 papers |
| Leaves: 0.06 dB a metre at 1 kHz, 200 m at most | ISO 9613-2, annex A | from knowledge of the standard, not reread |
| Stream: 49 dB(A) at 1 m, 36 at 20 m, a line | Calarco and Galbrun, Internoise 2015: a natural shallow stream over stones, 2 m wide, 49 "in proximity" and 36 at 20 m | the paper. **A sandy lowland stream at 0.4 m/s is quieter**; the map does not know a stream's bed, so all get this level |
| Covered at -10 dB | Bolin, Nilsson and Khan (2010): vegetation noise masking a wind turbine | the abstract, quoted; used for all beds by choice |
| Running from 0.2 m/s; crown 10 m high, reed 1.5 m | none | by choice |
| Wind at the plants by the logarithmic profile with a roughness for each cover | textbook | roughness and heights by choice |
| Crop +4, reed +3, turf and heath -3 dB against grass; willows -4, orchard -6 dB against wood | none; no measurement of a reed bed was found | **by ear** |
| Rain on leaves (wood, carr, willows, orchard): `L_Aeq = 45.4 + 8.37 log10(R)`, R in mm/h | Sato, Kurisu, Morimoto and Maeda, Applied Acoustics 172 (2021) 107616, figure 9, site 1 (a campus with many trees), at night, the dry background taken off | the paper |
| Rain on everything else: `L_Aeq = 32.6 + 12.8 log10(R)` | the same figure, site 3 (a vacant gravel lot, 1.5 m up) | the paper; that gravel stands for all other ground is **by choice** |
| Rain under 1.3 and over about 41 mm/h, by the same lines | not measured | by choice |
| Songbirds at 1 m, dB(A) of a phrase: blackbird 79.2, robin 77.8, dunnock 74.5, blue tit 74.3 | Brumm et al. 2025, Proc. R. Soc. B 292: 20251088, as the presets in `sources/creatures/birds` have it | by the presets' notes; plus the A-weighting measured on the recordings |
| Gull 70.6, frog 66.0, cricket 66.6 dB(A) at 1 m | none found; the presets' own 70, 65 and 68 dB with the A-weighting of the recordings | **no source** |
| Air for a call, at the middle of its spectrum (measured on the recordings): gull 4.6 dB/km (1.25 kHz), frog 8.8, blackbird 10.2, robin 26, dunnock and cricket 44, blue tit 52 | ISO 9613-1 formula, 10 °C, 80 % | computed |
| A call under 20 dB below the beds is covered | the critical ratio, about 20 dB at 3 kHz (Hawkins and Stevens 1950), over a noise ten kilohertz wide | from knowledge, not reread |
| First song before sunrise: robin 58 minutes, blackbird 53, blue tit 16, as sun heights of -6.9, -6.4 and -2.6 degrees; no evening rule of its own | a study of six species | **a search summary only**, the paper was not read; the dunnock's is the blackbird's, by choice |
| Songbirds silent from 3.5 mm/h; frog from 8.5 mm/h or 9.5 m/s; cricket from 4 mm/h | the presets' own rules, where their song reaches nothing | by the presets, which are by ear |
| Songbirds and crickets silent from 11 m/s (Beaufort 6), a gull from 17.2 (Beaufort 8, as the map's birds sit a gale out; rain does not stop it) | none | by choice |
| Crickets from sunset to sunrise | none | by choice |
| Least distance between two of a kind: robin 70 m, blackbird and blue tit 80, dunnock and cricket 100, frog 120; heights 8 m (blackbird), 6 (tit), 3 (robin), 1.5 (dunnock), 0.1 | no density for each kind was found | by choice |
| Homes: blackbird and blue tit on any tile of trees, robin in wood and carr, dunnock on trees beside a field, frog on a pond, a ditch or a marsh away from the sea, cricket on heath and hay | none | by choice |
| Under 1 m/s at 10 m nothing rustles; bed threshold 20 dB(A) (quiet countryside 25 to 35) | Beaufort scale | by choice |

With no wind a 1 m sea on 1.5 km of coast is dropped about 3.5 km inland and a 3 m sea about 5.5 km (on flat land
with nothing in the way; tested under 5 km for 1 m). Real dunes and dikes would make it much shorter.

## Known gaps

- No occlusion: dikes, dunes, cliffs and woods do not shadow a sound.
- One surf bed for the whole coast: a far second coast is folded into its bearing and width.
- The tide does not move the shore, and the breaker type (spilling, plunging) and the kind of shore do not change the
  level or the spectrum.
- A second wood within hearing is left out, and with it up to 3 dB.
- Leaves do not fall: a wood sounds the same in winter. Kinds of tree are not told apart (an aspen is some 5 dB louder
  than a spruce in Bolin's table 5).
- The reeds along ditches, ponds and lakes are not heard, only a marsh. A stream's course is that of its tiles, some
  metres off the drawn one, and its lower end is as loud when the tide stands in it.
- Rain dripping from a wood after it stopped, and rain on a roof or an umbrella, are not here. Hail and snow neither.
- Voices: a bird's own loudness (its preset spreads one from another by 1.5 to 3.8 dB) is not known here, so the ten are the
  loudest by kind and place. A singer never moves, and its height is over the listener's ground, whatever the relief.
  Nothing but the wind shadows a call: a wood between takes nothing from it. Frogs and crickets are the same on all coasts.
