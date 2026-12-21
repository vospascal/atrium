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
- **Dune vegetation and salt marsh: LGN2025** (Landelijk Grondgebruik Nederland, Wageningen Environmental Research, CC BY 4.0
  by the `licentie.txt` of the download), the national 5 m grid of 51 land-use classes, one file `LGN2025.tif` (375 MB packed,
  LZW, 16-bit classes, RD) from `https://lgn.nl/bestanden` (a download link is sent by e-mail; the file stays out of the
  repository). Added the same day, after Pascal compared the maps with Google's: TOP10NL has one `duin` class and no marsh.
  Attribution: "CC BY 4.0 Wageningen Environmental Research", in each map's first line. PDOK's WMS of LGN was 404 on 2026-12-21.
- **Heights: AHN4 5 m ground model (CC0)**, as `docs/texel-real-heights-plan.md` decided. The sheets of a box are
  named by the page's index (`https://basisdata.nl/hwh-ahn/AUX/bladwijzer/assets/AHN-Dskz5J6O.geojson`, the file name
  in the page's script, the sheets as polygons in RD with the name in `AHN`); the file of a sheet is
  `https://fsn1.your-objectstorage.com/hwh-ahn/ahn4/02b_DTM_5m/M5_<SHEET>.zip`. The sheets stay in a scratch folder.
- Both kept **out of the repository**; only the derived map files are in it.

## The command

`atrium-cli tiles landuse --box <west,south,east,north in RD metres> --data <folder> --out <file.map> [--tile-metres 150]
[--margin <tiles>] [--fetch] [--lgn <LGN2025.tif>]`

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
| duin, zand | `sa` sand (the heights make the dune, as in Texel); with `--lgn`, told apart below |
| overig, spoorbaanlichaam, steenglooiing, aanlegsteiger | not counted (a tile of only these is pasture) |
| water zee, droogvallend, droogvallend (LAT), no polygon | `se` sea (tidal flats are sea: a gap) |
| water meer plas, waterloop | `la` lake |

With `--lgn`, asked only for the cells TOP10NL calls grass or sand, looked up at the cell's centre (`landuse.rs`, `refined`):

| LGN class | cell becomes |
|---|---|
| 30 kwelders | `ma` marsh (from grass or sand) |
| 31 open sand in the coastal area, 35 open drift sand | `sa` sand (from sand) |
| 32 dunes with low vegetation, 321 to 323, 45 to 47, 1 (grass) | `pa` pasture (from sand) |
| 33 dunes with high vegetation, 331 to 333, 34 dune heath, 36 to 38 heath | `he` heath (from sand) |
| 11, 12, 20, 22, 40, 43 (wood) | `wo` wood (from sand) |
| anything else | what TOP10NL said |

Dikes, ditches, canals, roads, villages: not in the data as land use (see "Not in this task"), and a line of 2 to 8 m
cannot be the largest share of a tile of 150 m.

## Tile length

150 m for all four, as Texel (9,557 tiles, 6 s load). Written with a margin of 5 tiles of sea (measured below): Vlieland 3 739 tiles, Schiermonnikoog 3 792, Ameland 4 685,
Terschelling 6 616, all under Texel's 9 557 (loads in 6 s).

## What was measured (2026-12-21; with LGN, the second round the same day)

| island | box (RD, m) | tiles: land, sea, lake | `height` lines | land with data | sea agrees | sheets |
|---|---|---|---|---|---|---|
| Vlieland | 108000,574000,142000,600000 | 1 929, 1 763, 47 | 1 907 | 98.9 % | 99.6 % | 8 |
| Terschelling | 134000,589000,174000,611000 | 4 199, 2 366, 51 | 4 162 | 99.1 % | 99.8 % | 10 |
| Ameland | 165000,603000,200000,618000 | 2 687, 1 897, 101 | 2 686 | 100.0 % | 95.6 % | 10 |
| Schiermonnikoog | 198000,607000,226000,624000 | 2 100, 1 661, 31 | 2 089 | 99.5 % | 97.5 % | 9 |

The sheets of an island are the ones of the index that touch the box the land lies in (`tiles landuse` prints it as
`# land lies in RD ...`); a name the object store answers 403 for (`04HN1`, `01DN2`, `05BN2`, `03CN1`) has no data
(all sea) and is skipped. 205 MB open for the four islands, in a scratch folder, deleted after.

The commands, one island (the box above; `--name` is the first word of the map's first line):

```text
atrium-cli tiles landuse --fetch --box <box> --data <scratch>/data-<island> --lgn <LGN2025.tif> --out <scratch>/<island>.map --name <Island>
atrium-cli tiles heights --ahn <scratch>/ahn/<island> --map <scratch>/<island>.map --out art/map/tiles/<island>.map
```

Rerunning both on the fetched data gives the committed files byte for byte (checked 2026-12-21, Vlieland, after LGN).

## Checks, in this order

1. Unit tests of the rasteriser (a square with a hole), the largest-share rule, the connected-sea rule, and the file
   written and read back by `TileMap::parse_where_written`.
2. Per island, as text: tiles by kind; no pasture, crop, wood, heath or sand tile that touches only sea cells of its
   own hexagon (none can, by the largest-share rule); the sea one connected water; no `..` inside the island.
3. `tiles heights` agreement (90 % or more on land and on sea) and the height table.
4. One picture per island.

## Texel and the small islands (added the same day)

Texel: `--box 98000,546000,132000,582000`, 12 AHN sheets, at 150 m and at 75 m (`--tile-metres 75`; `tiles heights` too).
Griend `--box 140000,581000,151000,591000`, Rottumeroog `232000,612000,241000,623000`, Rottumerplaat `222500,612000,232500,623000`, all at 75 m
and without heights: AHN has no sheet of them (the store answers 403). The Rottums are two maps because one map keeps one land.

## Not in this task (known gaps, said again in the README)

Villages and roads (no kind; a village is pasture or whatever the data's other polygons around it say), ditches and
dikes (a line of 2 to 8 m is never the largest share of a tile of 150 m: the layout makes the sea dike where grass
meets the sea), the tidal
flats as land (they are sea), land below the sea (cut at 0), the sandbanks and the neighbouring islands (a piece of
land of under 100 tiles besides the island is sea, a larger one is not written), and Texel (its kind map is still
the picture's).
