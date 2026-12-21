# The four Wadden islands from vector data and AHN4 (plan, 2026-12-21, built the same day: see `crates/tiles/README.md`, "The Wadden islands from TOP10NL")

One task for one fresh session. Goal: `art/map/tiles/{vlieland,terschelling,ameland,schiermonnikoog}.map`, each
with real ground heights like `texel.map`, and **the kind map made by a repeatable command from open vector data**
(`atrium-cli tiles landuse`), not read off a picture by a script that is lost (what `texel.map` was).
Pascal 2026-12-21: "can we also do vlieland and terschelling and ameland and schiermonnikoog".

## Sources (all open)

- **Land use: TOP10NL** (Kadaster BRT, CC-BY 4.0), the OGC API on PDOK. Per layer, any box, in RD with
  `crs=` and `bbox-crs=` = `http://www.opengis.net/def/crs/EPSG/0/28992`, 1000 features a page, paged by the `next` link:
  `https://api.pdok.nl/brt/top10nl/ogc/v1/collections/<layer>/items?f=json&limit=1000&crs=<RD>&bbox-crs=<RD>&bbox=<w>,<s>,<e>,<n>`.
  Layers used: `terrein_vlak` (`typelandgebruik`: grasland, akkerland, boomgaard, fruitkwekerij, boomkwekerij, bos:
  loofbos / naaldbos / gemengd bos / griend, populieren, heide, duin, zand, dodenakker, bebouwd gebied, braakliggend,
  overig, spoorbaanlichaam, basaltblokken steenglooiing, aanlegsteiger) and `waterdeel_vlak` (`typewater`: zee,
  droogvallend, droogvallend (LAT), meer plas, waterloop).
- **Heights: AHN4 5 m ground model (CC0)**, as `docs/texel-real-heights-plan.md` decided. The sheets of a box are
  named by the page's index (`https://basisdata.nl/hwh-ahn/AUX/bladwijzer/assets/AHN-Dskz5J6O.geojson`, the file name
  in the page's script, the sheets as polygons in RD with the name in `AHN`); the file of a sheet is
  `https://fsn1.your-objectstorage.com/hwh-ahn/ahn4/02b_DTM_5m/M5_<SHEET>.zip`. The sheets stay in a scratch folder.
- Both kept **out of the repository**; only the derived map files are in it.

## The command

`atrium-cli tiles landuse --box <west,south,east,north in RD metres> --data <folder> --out <file.map> [--tile-metres 150]
[--margin <tiles>] [--fetch]`

1. `--fetch` downloads the two layers of the box into `--data` with `curl` (one file a page); without it the folder is read.
2. The polygons are rasterised on 10 m cells, a layer over the one before (water over terrain), by even-odd fill.
3. Each cell goes to the layout's own hexagon (`Place::at`) of a frame whose tile is `--tile-metres`; each class to a
   tile kind (table below); **a tile is the kind with the largest share of its cells**, counted by kind, so the beach
   and the dune, both sand, add up before they meet the sea.
4. The sea is what no polygon covers and the water the data calls sea or drying; of the sea tiles only the one
   connected water of the box's edge stays sea (the others are lakes); of the land only the largest connected piece
   stays (the neighbouring island and sandbanks are left out and counted); sea tiles farther than `--margin` from land
   are not written (`..`).
5. The frame is written in the first comment line (RD of row 0 column 0). The file's rows are the kinds only;
   `tiles heights` gives the heights and **fits the map to RD again by its own check**, which is the independent check
   that the two tools agree where the island is.

## Class to kind

| data | kind |
|---|---|
| terrein grasland, dodenakker, braakliggend, bebouwd gebied | `pa` pasture (no village kind: a gap) |
| akkerland | `cr` crop (no bulbs in the data) |
| boomgaard, fruitkwekerij, boomkwekerij | `or` orchard |
| bos (all), populieren, griend | `wo` wood |
| heide | `he` heath |
| duin, zand | `sa` sand (the heights make the dune, as in Texel) |
| overig, spoorbaanlichaam, steenglooiing, aanlegsteiger | not counted (a tile of only these is pasture) |
| water zee, droogvallend, droogvallend (LAT), no polygon | `se` sea (tidal flats are sea: a gap) |
| water meer plas, waterloop | `la` lake |

Dikes, ditches, canals, roads, salt marsh: not in the data as land use (see "Not in this task"), and a line of 2 to 8 m
cannot be the largest share of a tile of 150 m.

## Tile length

150 m for all four, as Texel (9,557 tiles, 6 s load). Written with a margin of 5 tiles of sea (measured below): Vlieland 3 740 tiles, Schiermonnikoog 3 797, Ameland 4 686,
Terschelling 6 617, all under Texel's 9 557 (loads in 6 s).

## What was measured (2026-12-21)

| island | box (RD, m) | tiles: land, sea, lake | `height` lines | land with data | sea agrees | sheets |
|---|---|---|---|---|---|---|
| Vlieland | 108000,574000,142000,600000 | 1 932, 1 763, 45 | 1 910 | 98.9 % | 99.6 % | 8 |
| Terschelling | 134000,589000,174000,611000 | 4 209, 2 361, 47 | 4 172 | 99.1 % | 97.9 % | 12 |
| Ameland | 165000,603000,200000,618000 | 2 692, 1 895, 99 | 2 691 | 100.0 % | 95.8 % | 12 |
| Schiermonnikoog | 198000,607000,226000,624000 | 2 103, 1 663, 31 | 2 092 | 99.5 % | 97.5 % | 9 |

The sheets of an island are the ones of the index that touch the box the land lies in (`tiles landuse` prints it as
`# land lies in RD ...`); a name the object store answers 403 for (`04HN1`, `01DN2`, `05BN2`, `03CN1`) has no data
(all sea) and is skipped. 205 MB open for the four islands, in a scratch folder, deleted after.

The commands, one island (the box above; `--name` is the first word of the map's first line):

```text
atrium-cli tiles landuse --fetch --box <box> --data <scratch>/data-<island> --out <scratch>/<island>.map --name <Island>
atrium-cli tiles heights --ahn <scratch>/ahn/<island> --map <scratch>/<island>.map --out art/map/tiles/<island>.map
```

Rerunning both on the fetched data gives the committed files byte for byte (checked 2026-12-21).

## Checks, in this order

1. Unit tests of the rasteriser (a square with a hole), the largest-share rule, the connected-sea rule, and the file
   written and read back by `TileMap::parse_where_written`.
2. Per island, as text: tiles by kind; no pasture, crop, wood, heath or sand tile that touches only sea cells of its
   own hexagon (none can, by the largest-share rule); the sea one connected water; no `..` inside the island.
3. `tiles heights` agreement (90 % or more on land and on sea) and the height table.
4. One picture per island.

## Not in this task (known gaps, said again in the README)

Villages and roads (no kind; a village is pasture or whatever the data's other polygons around it say), ditches and
dikes (a line of 2 to 8 m is never the largest share of a tile of 150 m: the layout makes the sea dike where grass
meets the sea), the salt marsh (TOP10NL has no marsh class: the kwelders are `grasland`, so 193 pasture tiles of
Terschelling, 138 of Ameland and 127 of Schiermonnikoog touch the sea and get a dike they do not have), the tidal
flats as land (they are sea), land below the sea (cut at 0), the sandbanks and the neighbouring islands (a piece of
land of under 100 tiles besides the island is sea, a larger one is not written), and Texel (its kind map is still
the picture's).
