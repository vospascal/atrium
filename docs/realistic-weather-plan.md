# A more realistic weather: the plan (2026-12-25)

Pascal asked for "a more realistic weather system with better storm, rain and fog, morning dew, all that",
running smoothly. This is the plan the lead wrote for it; each step is one session, with its own commit and push.
What is built is recorded in the map-app README and the work queue, not here.

## What is wrong with the weather today

The parts exist (clouds and their shadows, wind in crops and trees, rain, a stormy sea) but they do not know of
each other, and nothing happens by itself:

- Wind, cloud and rain are set apart: a downpour can fall in a dead calm, and the sea can storm under a clear sky.
- The weather never changes. Only the ground's wetness moves with the clock.
- Rain is the same over the whole map and has nothing to do with the clouds that are seen.
- There is no temperature, humidity or visibility, so nothing can say when fog or dew forms.
- From above there is no air at all: haze exists only in a walk.
- No fog, mist, dew, puddles, splashes on the ground, lightning or thunder.
- A change of wind makes the clouds jump (their drift is wind times the clock).

## The design, decided

1. **One weather, worked out, not set by hand.** A pure function gives the weather at a time from a seed
   (`weather_at(seed, day, hour)`): a day is one of a few kinds a north-west European summer has (a calm
   high-pressure day; a warm front, warm sector and cold front passing; a showery westerly behind a front; a
   sea-fog day on the coast), and the kinds follow each other as they do in life. From it follow, together: wind
   (speed, direction, gustiness), cloud (cover, kind, base), rain (rate, steady or showers), temperature, humidity
   and so the dew point, and visibility. Everything drawn reads this one state. The same seed and time give the
   same weather, so a bench picture can be approved.
2. **A hand can still set it.** The key, the command line, the `world` tool and a scenario pin any value (as now),
   and a pinned value stays until it is released. Pinned weather is what every existing scenario has, so no
   approved picture changes because of the model.
3. **Fog, dew, puddles and the storm's light are consequences**, never settings of their own: fog where the air is
   within reach of its dew point and the wind is light, dew on a clear calm night, puddles where rain beats what
   the soil takes in. A debug value may force them for the bench.
4. **What fog and dew read is in the shaders from step 1** (visibility, the fog's depth and thickness, the dew on
   the grass, the air's temperature): the model works them out there, so steps 2 and 3 can run side by side
   without either moving the uniform every shader reads. Showers and lightning add theirs in their own steps,
   which follow each other.
5. **Real sizes, from published figures** (`docs/realistic-weather-research.md` has them with their sources, and
   says which are not confirmed). A number by eye is named as one.
6. **Cost is part of done.** A clear dry day costs nothing more than today. Budgets at 2560x1720: fog 0.3 ms,
   dew 0.1 ms, a shower with puddles 0.5 ms over today's rain, lightning nothing measurable. Fog is an analytic
   layer that follows the ground, not a volume of cells: the volume costs 1 to 3 ms and this map does not need it.
7. **The sound will read the same state** (rain rate, wind, a thunder event with its delay by distance), so the
   state says what happens as events too, not only as numbers for a shader.

## The steps

| # | Step | What it gives | Depends on |
|---|---|---|---|
| 1 | The weather over time | The state with temperature, humidity and visibility; `weather_at`; the kinds of day; wind, cloud and rain coupled; the clouds carried by the distance the air has gone; the day's clock moves the weather; the uniform laid out for all steps; a forecast in the `world` tool | nothing |
| 2 | Fog and mist | Air in the map view; ground fog that lies in low ground and over ditches and burns off after sunrise; sea fog that comes in on the wind; mist in a walk; the light in fog | 1 |
| 3 | Morning dew | A silver sheen on grass and low plants after a clear calm night, glints toward a low sun, the bright patch round the walker's own shadow, drying after sunrise from the open ground first | 1 |
| 4 | Showers and wet ground | Rain that falls from the clouds seen, as cells that cross the map with a sharp edge and a gust before them; shafts seen from afar; puddles in hollows by the soil's kind; splashes; dry ground under a crown and a bridge; drying by sun and wind | 1 |
| 5 | The thunderstorm | A dark cell, the gust front, the burst, lightning with its strokes and its light on the land, thunder as an event with its delay, the sea's swell that stays after the wind | 1, 4 |
| 6 | Old faults in the weather | The storm's foam streaks that show as thin straight lines over a whole map; waves that do not look higher at 24 m/s; the drizzle sky with bright patches; shadows drawn under a tree that stand still (done 2026-12-25) | any time |

Steps 2 and 3 can run at the same time (fog is a pass over the frame, dew is in the ground and plant shaders).
Step 4 and step 5 follow each other. Step 6 is small fixes, made beside the others.

## What each step must show before it is merged

- A check over many seeded days: wind, cloud and rain agree (no rain from a clear sky, no fog in a gale, no dew
  under an overcast night), every value within its published range, no jump from one hour to the next.
- Bench scenarios with pinned weather, each small: a foggy polder at sunrise from above and in a walk, sea fog on
  the Cornish coast, dew on a pasture, a shower crossing mixed land, a thunderstorm at dusk.
- A clip of a whole day passing for each kind of day.
- Timings old against new, interleaved, clear weather included.
