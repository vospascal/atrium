# atrium-earshot

From a map and a place: what is heard there. No audio, no graphics, no device; depends on `atrium-tiles` only.

```rust
let earshot = Earshot::new(&map);              // once for each map
let beds = earshot.heard(listener, air, sea);  // loudest first; under 20 dB(A) left out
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
  their turf, not as rock.
- **The air has two winds.** `wind_speed`, the mean, decides whether the wind is heard at all; `wind_now`, the wind
  of the moment near the listener, gives its level. One wind for both would drop the bed in every lull of a light
  wind. The gusts are the caller's: this crate makes none.
- **The rain is one bed all round** (360), its level what the rain makes on the tiles within 100 m, leaves and open
  ground each by its share. There is no threshold rate: the law itself puts a drizzle under 20 dB(A) on open ground
  (0.10 mm/h), and nothing falling (0 or less) gives no bed.
- **Rain on grass, crops, sand, water and rock is heard as rain on gravel.** Only leaves and a bare gravel lot were
  measured; a level invented for each of the others would say more than anyone knows.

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
| Wood: 52 dB(A) at 5 m/s, 30 log10(v) | Fégeant (1999) and Bolin, as in Bolin's licentiate thesis (KTH 2006): 47 to 59 dB(A) at 5 to 6 m/s at wood edges, exponents 23 to 54 | the thesis; not the 1999 or 2009 papers |
| Wind at the plants by the logarithmic profile with a roughness for each cover | textbook | roughness and heights by choice |
| Crop +4, salt marsh (reed, rush) +3, turf and heath -3, willows -4, orchard -6 dB against grass or wood | none | **by ear** |
| Rain on leaves (wood, carr, willows, orchard): `L_Aeq = 45.4 + 8.37 log10(R)`, R in mm/h | Sato, Kurisu, Morimoto and Maeda, Applied Acoustics 172 (2021) 107616, figure 9, site 1 (a campus with many trees), at night, the dry background taken off | the paper |
| Rain on everything else: `L_Aeq = 32.6 + 12.8 log10(R)` | the same figure, site 3 (a vacant gravel lot, 1.5 m up) | the paper; that gravel stands for all other ground is **by choice** |
| Rain under 1.3 and over about 41 mm/h, by the same lines | not measured | by choice |
| Under 1 m/s at 10 m nothing rustles; bed threshold 20 dB(A) (quiet countryside 25 to 35) | Beaufort scale | by choice |

With no wind a 1 m sea on 1.5 km of coast is dropped about 3.5 km inland and a 3 m sea about 5.5 km (on flat land
with nothing in the way; tested under 5 km for 1 m). Real dunes and dikes would make it much shorter.

## Known gaps

- No occlusion: dikes, dunes, cliffs and woods do not shadow a sound.
- One surf bed for the whole coast: a far second coast is folded into its bearing and width.
- The tide does not move the shore, and the breaker type (spilling, plunging) and the kind of shore do not change the
  level or the spectrum.
- Rain dripping from a wood after it stopped, and rain on a roof or an umbrella, are not here. Hail and snow neither.
- Woods and reeds are not directional beds of their own yet; animals are not here. Each is a file beside
  `surf.rs`, `wind.rs` and `rain.rs`, asked in `earshot.rs`.
