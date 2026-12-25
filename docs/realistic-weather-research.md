# Weather research notes (2026-12-25, read-only)
Mark: [F] read on the page · [S] search summary only · [R] as cited in the repo README · [K] from memory/derivation, NOT confirmed.

## Part 1. What is there (paths under crates/map-app/)

State:
- `src/weather.rs` `Weather { cover 0..1, rain 0..100 mm/h, wetness 0..1 }`, one per map. `sky_cover()` closes the sky under rain (all of it); `overcast_light()` 0.25 dry, 0.6→0.28 drizzle→downpour; `after(hours)` wets/dries (0.4 mm film, dries 0.2 mm/h; used by `screen.rs:388`); `stepped()` for `K` (0,2,4,6,8 oktas, cover only).
- `src/wind.rs` wind: speed (m/s at 10 m) + from-degrees; `wind::Travel` accumulates distance for gusts.
- `src/sun.rs`: hour-of-day sun at 53.1 N, fixed date 1 June; `src/daytime.rs` one clock for hour+tide; `src/tide.rs`.
- "days since a storm" (`storm` tool, `S`, `--storm`) is a SEPARATE state shaping the sandy beach's bars (tiles), not weather.

Set by: `K` / shift-K (`control/keys.rs::step_weather`); `--weather c[,r[,w]]`, `--wind s,deg`, `--hour`; MCP `world` (cloud_cover, rain, wetness, wind_speed, wind_from, hour; `control/commands/world_state.rs`); scenario `weather:`; `bench` tool. Rain has no key (only CLI/MCP/scenario).

Follows from it:
- Clouds (`clouds.rs`, `cloud.wgsl`): 1024² noise picture, base 900 m, drift 1.5×wind×clock; shadows (`under_the_clouds`, `shader.wgsl`); seen in a walk's sky and from above the base; overcast ≥6 oktas.
- Rain (`rain.rs`, `falling.wgsl`, `wet.wgsl`): ≤24k streaks walking, veil from above, count ∝ √rain; rings on water (`rain_on_water`); wet darkening (`wet_colour`, `under_the_weather`); haze in walk only (`rain::haze`, V from Atlas 1953; clear haze 10 km, `frame.look haze_visibility`).
- Wind (`wind.rs`, `wind.wgsl`): gust field, wheat waves, tree sway, shadow sway.
- Storm (`storm.rs`, `storm.wgsl`, `storm_texture.rs`): sea only, from wind alone (look on above ~5 m/s, grows 8–14 m/s); whitecaps, streaks, spray; 1.5–1.7 ms.

Fixed that should vary:
- Wind, cloud, rain are independent; a 30 mm/h downpour can be dead calm; storm sea can be under a clear sky.
- No temperature, humidity, dew point, pressure, visibility state, season/date (sun is always 1 June).
- Weather never changes by itself; only wetness evolves (with day clock, or real time). `H`/clock moves sun and tide only.
- Rain is uniform over the map and unrelated to the visible clouds.
- No fog, mist, dew, frost, lightning, thunder, puddles from rain, splashes on ground. (The `puddled` in `water.wgsl` is the drawn damp-ground puddle, not weather.) Above ground (map view) there is no air at all: haze exists only in a walk.
- Sound: nothing here reads wind/rain ("rain, thunder and the sound do not read it yet").

README "Known gaps" (crates/map-app/README.md):
- Weather and clouds: drift = wind×clock so a wind change makes clouds jump; a just-painted tile is unclouded till redrawn; no walk-sky bench scenario; one flat layer, streaks toward horizon.
- Rain: no puddles, leaf drips, ground splashes; box of drops ignores roofs/crowns; drying ignores sun/wind/shade; same everywhere; no snow/hail.
- Storm: streaks hardly seen; surf rows weak; 24 vs 17 m/s differs by foam not wave height; run-up stops at high water; spray small; look follows wind only, no swell left after a storm.
- Wind: a gust never changes direction; new speed makes small waves jump; drawn (no-sun) shadows don't sway.
- Day/night: day doesn't pass by itself (the day panel clock now does, see "The day's clock" — older line is stale); no moon/stars/lit windows; water ignores the hour beyond tint; ozone/vapour left out.
- Overall "Known gaps": no scenario for rain (rain scenarios since approved per work-queue — stale?).

## Part 2. Figures

### Fog and mist
| item | figure | source |
|---|---|---|
| Fog / mist | fog: visibility < 1 km; mist: ≥ 1 km (RH ≥95 %) [S]; aviation uses BR for 1–5 km [S] | https://glossarytest.ametsoc.net/wiki/Mist , https://cloudatlas.wmo.int/en/fog-compared-with-mist.html |
| Shallow fog (MIFG) | does not obstruct visibility at ≥2 m above ground [S] | https://skybrary.aero/articles/shallow-fog |
| Spread | air within 2.5 °C of dew point, RH near 100 % [F] | https://en.wikipedia.org/wiki/Fog |
| Radiation fog | clear, calm, moist; slight breeze spreads it, moderate wind prevents; thickest shortly after sunrise; mostly autumn/winter; "several hundred feet" (~100 m) deep [F] | same |
| Wind limits | 0–2 kt (≤1 m/s) shallow; >8 kt (>4 m/s) none [S] | https://web.itu.edu.tr/~kadioglu/pdf/fog.pdf |
| Ground fog | can be only tens of cm deep with no wind [F] | Wikipedia Fog |
| Lifting | burns off from the ground up by heating; usually gone by mid-morning [S] | https://www.weather.gov/media/zhu/ZHU_Training_Page/fog_stuff/fog_guide/fog.pdf |
| Stable→deep | about half of radiation fogs stay shallow, optically thin, densest at the ground, thinning upward; others become well mixed and optically thick (then densest near the top) [S]/[K for "near top"] | https://acp.copernicus.org/articles/25/6539/2025/acp-25-6539-2025.pdf , LANFEX (Price et al. 2018) |
| Valley/low ground | cold air pools; forms sooner, lasts longer [F] | Wikipedia Fog |
| Sea fog (haar/fret) | warm moist air over cold North Sea, east coast, April–September, easterly wind; comes several miles inland; salt lets it form from RH 70 % [S/F] | https://weather.metoffice.gov.uk/learn-about/weather/types-of-weather/fog/coastal-fog , Wikipedia Fog |
| Advection fog wind | persists in far stronger wind than radiation fog [F] | Wikipedia Fog |
| Steam fog | cold air over warmer water, autumn mornings on ditches/lakes; wisps [S]. A "≥10 °C difference" threshold is NOT confirmed | https://glossarystaging.ametsoc.net/wiki/Steam_fog |
| Koschmieder | V = −ln(ε)/σ: 3.912/σ at ε=0.02 [S, WMO CIMO ch. 9]; WMO MOR uses 0.05 → 2.996/σ [K] | https://old.wmo.int/extranet/pages/prog/www/IMOP/publications/CIMO-Guide/Prelim_2018_ed/8_I_9_en_MR_tc.pdf |
Extinction (3.912/V): V 2000 m → σ 0.0020/m; 1000 → 0.0039; 200 → 0.020; 50 → 0.078. Transmission T = exp(−σd).
Colour: white-grey under high sun, takes the sun's colour toward the sun at low sun, bluish-grey away/in shade [K].
Over ditches first and lies longest in hollows; edges and over dark/warm surfaces clear first [K].

### Dew and frost
| item | figure | source |
|---|---|---|
| Conditions | clear, calm night; surface below dew point [F] | https://en.wikipedia.org/wiki/Dew |
| Amount | theoretical max ~0.8 mm/night, rarely >0.5 [F]; grassland ~0.14 ± 0.12 mm [S]; Wageningen: 250 nights/yr with >0.05 mm, 37 mm/yr [S] | Jacobs et al. 2006, https://library.wur.nl (search result; HESS preprint https://hess.copernicus.org/preprints/hess-2018-450/hess-2018-450.pdf) |
| Where | insulated, radiating surfaces first: grass, leaves, car roofs, railings, bridges; little on ground warmed from below [F] | Wikipedia Dew |
| Under trees/walls | little or none (they block the sky) [K] | |
| Persistence | gone roughly 1–3 h after sunrise in summer, longer in shade [K, NOT confirmed] | |
| Look | grey-silver sheen (scattering off drops), darker tracks where brushed off, beaded spider webs [K] |
| Heiligenschein | bright patch round the shadow of the viewer's own head, at the antisolar point; drops act as lenses, retro-reflect; white; strongest at low sun [S] | https://en.wikipedia.org/wiki/Heiligenschein |
| Glints | dewbow at ~42° from antisolar point; sparkle also toward low sun [K] | |
| Frost | same conditions with surface below 0 °C: white rime [F]; not in a June-only sun |
Note for this app (June, 53 N): dawn fog/dew fall roughly 03:00–07:00 solar; sunrise ≈ 03:40 [K, computable in sun.rs].

### Rain
Drop sizes, Marshall–Palmer N(D)=8000·exp(−ΛD), Λ=4.1·R^−0.21 /mm; median volume D0=3.67/Λ [R, https://en.wikipedia.org/wiki/Raindrop_size_distribution]. Fall speed v=9.65−10.3·e^(−0.6D) (Atlas et al. 1973 fit to Gunn–Kinzer) [R, https://clima.github.io/CloudMicrophysics.jl/dev/TerminalVelocity]. Visibility V=11.6·R^−0.63 km at 5.5 % [R, https://apps.dtic.mil/sti/pdfs/ADA132659.pdf].

| class | R mm/h | D0 mm | fall m/s (at D0) | V km (Atlas) |
|---|---|---|---|---|
| drizzle (drops <0.5 mm) | 0.5 | 0.8* | 3.3 | 18* (real drizzle reduces far more [K]) |
| light (<2.5) | 2 | 1.0 | 4.0 | 7.5 |
| moderate (2.5–7.6) | 5 | 1.3 | 4.9 | 4.2 |
| heavy (>7.6) | 20 | 1.7 | 5.9 | 1.8 |
| violent (>50) | 50 | 2.1 | 6.7 | 1.0 |
*M–P is a poor drizzle model. D0 and speeds computed from the formulas.

Showers vs frontal [K unless said]: shower from a cumulus/Cb: 5–30 min at a point, sharp edge (tens to hundreds of m), cell/shaft 1–10 km wide, moves with the mid-level wind (~5–15 m/s); frontal rain: hours, gradual onset, hundreds of km. No NL/BE cell-speed statistics confirmed (pointer: Goudenhoofdt & Delobbe 2013, https://app.meteo.be/uploads/media/60ddb6c0d61a7/rmi-scpub-1427.pdf, not read).
Shafts: seen from outside as grey slanting curtains from a dark base, lighter/brighter beyond; virga = shafts that evaporate before ground [K].
Outflow: rain-cooled cold pool spreads as a gust front ahead of the cell [S, https://courses.ems.psu.edu/meteo3/node/2024]; lead distance of a few km, minutes ahead [K].

Puddles. FAO basic infiltration mm/h: sand <30, sandy loam 20–30, loam 10–20, clay loam 5–10, clay 1–5 [S, https://www.fao.org/3/s8684e/s8684e0a.htm]. Rule: puddles form where R > infiltration (or ground saturated) and in hollows; drain at (infiltration + evaporation). Peat: no figure found; saturated polder peat with high water table puddles readily [K].
Splash/rings: crown lasts tens of ms [S, MIT lab, big drops only: https://news.mit.edu/2025/high-speed-videos-show-what-happens-when-droplet-splashes-pool-0221]; crown width a few drop diameters (~1 cm) [K]; ripple min speed 0.23 m/s [R, https://en.wikipedia.org/wiki/Capillary_wave]; app uses 0.2 m in 0.9 s.

### Storms and thunder
| item | figure | source |
|---|---|---|
| Single cell | cumulus → mature → dissipating; 30–60 min [S, NWS https://www.weather.gov/spotterguide/life]; ~5–10 km across [K] | |
| Squall line | hundreds of miles long, many hours [F, https://www.noaa.gov/jetstream/tstrmtypes] | |
| Passage | temp drop 2–8 °C, pressure rise 0–8 hPa, gusts 3–22 m/s (West Africa) [S]; Oklahoma median drop 6.7 K, rise 1.5 hPa [S]. No Dutch figures | https://eprints.whiterose.ac.uk/88489/16/A%20Characterization%20of%20Cold%20Pools%20-%20VOR.pdf |
| Sequence over time [K] | shelf cloud darkens → gust front (wind veers, jumps) → heavy burst 10–20 min → lighter stratiform rain 0.5–2 h → clearing | |
| Flash | median total 0.52 s; usually 3–4 return strokes (up to 30), 40–50 ms apart; stroke ~60–70 µs [F, https://en.wikipedia.org/wiki/Lightning]; avg 3–5 strokes [S, Rakov] | |
| IC vs CG | CG ≈25 % worldwide; ≈50 % near 60° N [F, same] | |
| Flash rate | ordinary NW-European storm ~1–10 /min, severe more [K, NOT confirmed] | |
| Thunder | ~343 m/s → 2.9 s per km (NOAA: 5 s per mile) [S]; audible to ~16 km (NWS), some say 40 km [S] | https://www.weather.gov/safety/lightning-science-thunder |
| Sound of distance | near: crack; far: low rumble of several s (HF absorbed; channel km long) [K] | |
| Cb base / height | base ~0.5–2 km, top 8–12 km [K]; app cloud base 900 m [R] | |
| Darkness | thickest storm clouds at midday <200 lx [S] against 10–25 k lx ordinary overcast and ~100 k clear | https://en.wikipedia.org/wiki/Daylight |

### Wind and weather together (NW Europe)
Warm front [S, https://en.wikipedia.org/wiki/Warm_front, https://weather.metoffice.gov.uk/learn-about/weather/atmosphere/weather-fronts]: Ci → Cs (halo) → As → Ns; pressure falling; rain begins <6 h after As; at passage wind veers, temperature/humidity rise, rain eases, stays cloudy. Cirrus some 700–1000 km+ ahead, rain up to ~300–500 km (textbook values vary). Warm sector: low stratus, drizzle, mist.
Cold front [S, Met Office]: rain shortly before, briefly heavy; sharp pressure rise and veer, gusty, maybe hail/thunder; behind: cooler, clearer, showers. Shorter than warm front.
Model timeline [K, NOT confirmed; NH directions]:
| phase | h | cloud okta | wind from / m/s | rain mm/h | vis km |
| ahead of low | 6–12 | 1→6 high | SW→S 3–6 | 0 | 30→15 |
| warm front | 3–6 | 8 | S→SSW 6–10 | 0.5–4 | 4–10 |
| warm sector | 3–12 | 7–8 low | SW 6–10 | 0–1 drizzle | 2–8 |
| cold front | 0.5–2 | 8 | SW→NW, gusts 15–25 | 4–20 | 1–4 |
| behind | 6–24 | 3–6 Cu | W–NW 6–10, gusty | showers 2–20 | 30+ |
Calm high-pressure summer day [K]: dawn wind <2 m/s, fog/dew; fog gone 2–4 h after sunrise; Cu from ~09–10 h, peak 2–4 okta early afternoon, base rising 600→1500 m; wind 3–5 m/s by day, dropping at dusk. Cumulus base: cover 0.3–0.7, base ~1300 m in one Cabauw case [R].
Sea breeze (NL): inland 50–60 km, rarely 100; ~8 km/h at Cabauw; depth 300–1000 m, max wind at 50–200 m [S, KNMI https://cdn.knmi.nl/system/data_center_publications/files/000/050/589/original/ijc_azorin_tijm_2009.pdf]. Starts late morning, 3–7 m/s onshore, cumulus stays inland of the coast [K].
Dew point from T and RH (Magnus): γ=ln(RH)+17.62T/(243.12+T), Td=243.12γ/(17.62−γ) [K].

### Light
| case | figure | source |
|---|---|---|
| direct sun noon | ~120 000 lx [S] | https://en.wikipedia.org/wiki/Daylight |
| clear-sky shade | ~20 000 lx [S] | same |
| overcast midday | 1 000–2 000 lx; other Wikipedia table 10 000 (sources disagree) [S] | same / Orders of magnitude |
| darkest storm | <200 lx [S]; overcast sunrise ~40 lx [S] | same |
| overcast share | 1−0.75(N/8)^3.4 [R, Kasten & Czeplak] | https://eprints.whiterose.ac.uk/110263/1/clearsky_uk_R2_clean.pdf |
| diffuse fraction | clear noon ~0.1–0.2; overcast/fog 1.0 (no shadows) [K] | |
Sunrise in mist: warm yellow-pink toward sun, cool blue-grey away [K]. Crepuscular rays: gaps in cloud (or trees in mist) + scattering particles, best at low sun, converge on the sun by perspective [S, https://www.metoffice.gov.uk/learning/optics/crepuscular-rays].

## Part 3. Cheap techniques (no code copied; article licences not stated unless said)
| technique | idea | cost | source |
|---|---|---|---|
| Analytic exponential height fog | density a·e^(−b·height) integrates along the ray in closed form; sun-direction tint by dot^n | per pixel, few instructions | Wenzel, "Real-time atmospheric effects in games", SIGGRAPH 2006 [K]; Quilez https://iquilezles.org/articles/fog/ [F, no licence stated: use the maths only] |
| Terrain-following fog | height measured above ground from a height/field texture; for a shallow slab, intersect ray with [ground, ground+h] and use path length; h larger over ditches/hollows (precomputed blur of height minus height) | 1–2 texture reads, per pixel in the compose pass | own design [K]; fits ground_shadow.rs' existing per-metre field |
| Drifting noise in fog | multiply density by one tiling noise read at the ray's mid point | +1 read | [K] |
| Froxel volumetric fog | 3D grid in the frustum, inject density+light, integrate front-to-back; lets shadows/shafts in fog | compute passes, ~1–3 ms+, memory: heavy for this app | Wronski, SIGGRAPH 2014 https://www.advances.realtimerendering.com/s2014/wronski/bwronski_volumetric_fog_siggraph2014.pdf ; Hillaire 2015 (Frostbite) |
| Screen-space light shafts | radial blur of an occlusion mask toward the sun | low-mid, half res | Mitchell, GPU Gems 3 ch. 13 [K] |
| Rain layers / streak art | few scrolling depth-tested layers beside particles; puddles, halos, splashes | low | Tatarchuk 2006 https://advances.realtimerendering.com/s2006/Tatarchuk-Rain.pdf [S] |
| Streak appearance | exposure-dependent streak database | ref only | Garg & Nayar https://www.cs.columbia.edu/CAVE/publications/pdfs/Garg_TR04.pdf [R] |
| Rain occlusion | render depth from above along the rain's direction; drop/wet only where nothing is over it; app has a height field and tree list already | one low-res map, updated on change | Lagarde, "Water drop" blog series 2012–13, https://seblagarde.wordpress.com [K, not fetched] |
| Ripple normals / rings | cell-based expanding rings or flipbook | already in wet.wgsl | Lagarde 2b [K] |
| Puddle mask | accumulation = terrain hollows (height minus blurred height) × soil factor; fill level follows a water balance; puddle = darken + sky colour | precomputed + 1 read | Lagarde (water gathers in low areas first) [S, https://www.fxguide.com/?p=43362]; curvature mask [K] |
| Dew sparkle | hash-placed glints per world cell, visibility from half-vector toward sun, faded by pixel footprint so they don't shimmer; heiligenschein = pow(dot(view, sun),n) lobe | per pixel near only | glint idea cf. Zirr & Kaplanyan 2016 "Real-time rendering of procedural multiscale materials" [K]; lobe [K] |
| Lightning | exposure/sky flash + one directional light with 3–4 pulses 40–50 ms apart, decaying, total ~0.2–0.5 s; bolt = midpoint-displacement polyline; thunder = event delayed d/343 | near zero | timing from Lightning figures above; envelope design [K]. Note photosensitivity: offer off switch |
| Weather state machine | states with transition probabilities and durations; continuous parameters interpolate; seeded | CPU nil | Markov design https://www.gbgames.com/2015/11/18/visualize-markov-chains-in-action/ [S]; Far Cry 6 GDC 2022 blending arbitrary states https://www.gdcvault.com/play/1027675 [S] |

### Hints for the planner (my suggestions, not sourced)
- One pure function `weather_at(seed, hours)` (timeline: fronts, high-pressure day) with manual override keeps pictures reproducible; derive visibility, temperature, dew point, dew amount, fog depth from it. Changing wind needs accumulated cloud travel (like `wind::Travel`) to stop the jump.
- Fog must also work from above (map view has no air today); a shallow terrain-following layer is the case that reads well from above.
