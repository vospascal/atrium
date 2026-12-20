# Texel's real heights from AHN4 (plan, 2026-12-20, built the same day: see `crates/tiles/README.md`, "Surveyed heights")

One task for one fresh session (Sonnet builds, Haiku may fetch). Goal: the Texel maps get the island's real ground
height per tile, from the Dutch lidar height model, instead of the kind's `rise` times a seeded factor.
Pascal 2026-12-20: 5 m is more than enough, take the smaller files.

## What was measured (scratch, 2026-12-20)

- Source: AHN4 ground model (DTM) at 5 m, CC0, 13 sheets of 5 x 6.25 km, 24.3 MB zipped, 65 MB open. Page:
  `https://basisdata.nl/hwh-ahn/AUX/bladwijzer/index.html` (pick a sheet on the map). File of a sheet:
  `https://fsn1.your-objectstorage.com/hwh-ahn/ahn4/02b_DTM_5m/M5_<SHEET>.zip`.
  Texel's sheets: 09BN1 09BN2 09EN1 09AZ2 09BZ1 09BZ2 09EZ1 09CN2 09DN1 09DN2 09CZ2 09DZ1 09DZ2, and 04DZ2 for the north end past y = 575 000 (found in the page's `AHN-*.geojson`) (09CN2, 09CZ2 and
  the south-west of 09DZ1 also hold Den Helder: cut it off).
- A file: uncompressed, tiled 256 x 256, float32 GeoTIFF, 1000 x 1250 pixels, 5 m, RD New (EPSG:28992), the top-left
  corner in tag 33922 (x 115000, y 562500 for 09DN2), no data = 3.4e38 (tag GDAL NoDataValue).
- Open water has no data; the flats east of the sea dike mostly none (a few measured at low tide, down to -2.5 m).
  Dune belt on the west: 500 m cell means of 6 to 15 m, single peaks to 24.7 m at RD (112522, 567147). Hoge Berg
  15.6 m at RD (117182, 561782). Polders below 1 m, down to -1.9 m.

## Decisions (made here; change one only with a reason)

1. **The tool is Rust in `crates/cli` (`atrium-cli tiles heights`), not a script**: the picture reader of the first
   Texel was a scratch script and is lost; this one stays. A 5 m sheet needs no TIFF crate (none is in `Cargo.lock`):
   read the uncompressed tiled float32 form, refuse any other with a message.
2. **The sheets stay out of the repository.** The command takes `--ahn <folder>`; the plan's URLs above are the
   record. Only the derived per-tile numbers go in `art/map/tiles/` (about 10,000 numbers for 150 m).
3. **The map is fitted to RD by a check, not by hand.** `texel.map` was read off a picture in proportion (a tile is
   150 m), so first find the shift (and whether any scale) of tile (row, column) to RD by the agreement of the
   data's land mask with the map's land tiles. Report the agreement as a number (land tiles with data, sea tiles
   without). Below 90 % on either: stop and say so, do not go on.
4. **A tile's height is the mean of the data's pixels inside its hexagon**, tiles with under half valid pixels get
   none (they keep the generator's). Averaging loses peaks (24.7 m becomes about 15 at 150 m): a known gap, say it.
5. **The datum.** `Heights` are metres above the water, 0 everywhere, nothing below 0 (`heights.rs`), and all inland
   water stands at one level. Real polders are 0 to -1.9 m NAP. Take NAP 0 as the water and clamp at 0 (a polder is a
   flat 0 to 0.4 m); write "land below the sea is not drawn" in the README as a known gap. Do not move the datum.
6. **How the numbers enter.** A map file has only kinds and `+`/`-` marks. Add lines after the rows, like `way` and
   `storm` (`TileMap::parse`, `api.rs`): `height <row> <column> <metres>`, one per tile that has a number. In
   `layout/height/hills.rs` (`Hills::rise`, `risen`) a tile with a number uses it as the amplitude in place of
   `Land::rise` times the seeded factor, and is raised without a `+`. Read `layout/lifts.rs` and `stretch.rs` first
   (how a 150 m tile of lengths 1 to 5.1 stands on the 29.44 m spacing) before choosing; if the kernel cannot give a
   hill of 150 m, say so and stop with the numbers made and the entry point named. The share code (format 6) holds the
   kinds only: say in the README that a map with heights is not shareable by code until the format says so.
7. **Cost per change.** A number per tile is read, not computed: an edit of a kind changes no height line, and a
   tile with no number costs what it did. Say it in the README.

## Checks, in this order (checks before pictures)

1. The calibration number of decision 3, in a test over the real sheets when `--ahn` is given, skipped otherwise.
2. Per-tile table as text: the 20 highest tiles (the Hoge Berg tile must be there, 12 to 16 m), the share of land
   tiles with a number, the polders (all under 0.5 m after the clamp), no tile with a number in the sea.
3. A unit test of the hexagon mean on a small made-up grid, and of the file lines round-tripping (`parse` and
   back).
4. One picture: Texel 150 m, the Hoge Berg from 600 m, tilt 45, before and after. Then the bench is not needed
   (no shader changes).

Done when: `cargo test -p tiles` and `-p atrium-cli` pass, clippy and fmt are clean, the crate README says decisions
3 to 7 and the datum gap, `docs/work-queue.md` says what is now true, and no scratch file is left (the sheets in
the scratchpad are removed or named).

## Not in this task

Land use from TOP10NL (villages, roads, ditches): the other half of "Texel from vector data", its own task.
The sea dike's foot from the data (where the data ends at the dike): a follow-up that needs this one first.
