//! Polygons from the GeoJSON pages of an OGC API (PDOK's TOP10NL), and a raster they are painted on.
//!
//! The raster is the one place where vector data meets the tiles: a cell is a square of `cell` metres of
//! the Dutch grid (RD), and what a cell holds is what the last polygon painted over its centre said.

use std::path::Path;

use serde_json::Value;

/// A polygon as rings of RD points: the first ring is the outline and any further ring a hole.
pub(super) type Rings = Vec<Vec<(f64, f64)>>;

/// A polygon of a page and the one property the caller asked for.
pub(super) struct Feature {
    pub(super) rings: Rings,
    pub(super) property: String,
    /// The `fysiekvoorkomen` of the feature (a bridge, a culvert, ...), empty when it has none.
    pub(super) appearance: String,
}

/// Every polygon of the pages `<layer>-<page>.json` in `folder`, in page order, with the value of the
/// `property` of each (an empty string when it has none). A MultiPolygon is several features.
pub(super) fn read_layer(
    folder: &Path,
    layer: &str,
    property: &str,
) -> Result<Vec<Feature>, String> {
    let mut pages: Vec<_> = std::fs::read_dir(folder)
        .map_err(|error| format!("cannot read {}: {error}", folder.display()))?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| page_of(name, layer).is_some())
        })
        .collect();
    pages.sort_by_key(|path| {
        path.file_name()
            .and_then(|name| name.to_str())
            .and_then(|name| page_of(name, layer))
    });
    if pages.is_empty() {
        return Err(format!(
            "no `{layer}-<page>.json` in {} (run with --fetch)",
            folder.display()
        ));
    }
    let mut features = Vec::new();
    for path in pages {
        let text = std::fs::read_to_string(&path)
            .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
        let page: Value = serde_json::from_str(&text)
            .map_err(|error| format!("{}: not JSON: {error}", path.display()))?;
        let Some(list) = page.get("features").and_then(Value::as_array) else {
            return Err(format!("{}: no `features` list", path.display()));
        };
        for feature in list {
            let properties = feature.get("properties");
            let text_of = |name: &str| {
                properties
                    .and_then(|properties| properties.get(name))
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string()
            };
            let (property, appearance) = (text_of(property), text_of("fysiekvoorkomen"));
            let Some(geometry) = feature.get("geometry") else {
                continue;
            };
            for rings in polygons_of(geometry) {
                features.push(Feature {
                    rings,
                    property: property.clone(),
                    appearance: appearance.clone(),
                });
            }
        }
    }
    Ok(features)
}

/// The page number of a file named `<layer>-<page>.json`.
fn page_of(name: &str, layer: &str) -> Option<u32> {
    name.strip_prefix(layer)?
        .strip_prefix('-')?
        .strip_suffix(".json")?
        .parse()
        .ok()
}

fn polygons_of(geometry: &Value) -> Vec<Rings> {
    let coordinates = geometry.get("coordinates");
    match geometry.get("type").and_then(Value::as_str) {
        Some("Polygon") => coordinates.and_then(rings_of).into_iter().collect(),
        Some("MultiPolygon") => coordinates
            .and_then(Value::as_array)
            .map(|polygons| polygons.iter().filter_map(rings_of).collect())
            .unwrap_or_default(),
        _ => Vec::new(),
    }
}

fn rings_of(value: &Value) -> Option<Rings> {
    value
        .as_array()?
        .iter()
        .map(|ring| {
            ring.as_array()?
                .iter()
                .map(|point| {
                    let point = point.as_array()?;
                    Some((point.first()?.as_f64()?, point.get(1)?.as_f64()?))
                })
                .collect()
        })
        .collect()
}

/// A rectangle of the Dutch grid cut into square cells, each holding a value.
pub(super) struct Raster<T> {
    pub(super) west: f64,
    pub(super) north: f64,
    pub(super) cell: f64,
    pub(super) columns: usize,
    pub(super) rows: usize,
    cells: Vec<T>,
}

impl<T: Copy> Raster<T> {
    /// A raster of `west`..`east` and `south`..`north` in RD metres, every cell `fill`.
    pub(super) fn new(
        (west, south, east, north): (f64, f64, f64, f64),
        cell: f64,
        fill: T,
    ) -> Raster<T> {
        let columns = ((east - west) / cell).ceil() as usize;
        let rows = ((north - south) / cell).ceil() as usize;
        Raster {
            west,
            north,
            cell,
            columns,
            rows,
            cells: vec![fill; columns * rows],
        }
    }

    pub(super) fn get(&self, column: usize, row: usize) -> T {
        self.cells[row * self.columns + column]
    }

    pub(super) fn set(&mut self, column: usize, row: usize, value: T) {
        self.cells[row * self.columns + column] = value;
    }

    /// The RD point of a cell's centre.
    pub(super) fn centre(&self, column: usize, row: usize) -> (f64, f64) {
        (
            self.west + (column as f64 + 0.5) * self.cell,
            self.north - (row as f64 + 0.5) * self.cell,
        )
    }

    /// Sets every cell whose centre lies inside the polygon (even-odd: a hole is left out) to `value`.
    pub(super) fn paint(&mut self, rings: &Rings, value: T) {
        let (mut top, mut bottom) = (f64::MAX, f64::MIN);
        for &(_, y) in rings.iter().flatten() {
            top = top.min(y);
            bottom = bottom.max(y);
        }
        if top > bottom {
            return;
        }
        // The rows whose centre can lie between the polygon's lowest and highest point.
        let first_row = (((self.north - bottom) / self.cell - 0.5).ceil()).max(0.0) as usize;
        let last_row = (((self.north - top) / self.cell - 0.5).floor()).min(self.rows as f64 - 1.0);
        if last_row < 0.0 || first_row as f64 > last_row {
            return;
        }
        let last_row = last_row as usize;
        let mut crossings: Vec<Vec<f64>> = vec![Vec::new(); last_row - first_row + 1];
        for ring in rings {
            // Every edge, the closing one too (a GeoJSON ring is closed already: that edge is then a point).
            for (index, &(x1, y1)) in ring.iter().enumerate() {
                let (x2, y2) = ring[(index + 1) % ring.len()];
                if y1 == y2 {
                    continue;
                }
                let (low, high) = if y1 < y2 { (y1, y2) } else { (y2, y1) };
                // Rows whose centre y satisfies low <= y < high (the half-open rule counts a vertex once).
                let from =
                    (((self.north - high) / self.cell - 0.5).floor() + 1.0).max(first_row as f64);
                let to = (((self.north - low) / self.cell - 0.5).floor()).min(last_row as f64);
                let mut row = from;
                while row <= to {
                    let y = self.north - (row + 0.5) * self.cell;
                    if y >= low && y < high {
                        let x = x1 + (y - y1) * (x2 - x1) / (y2 - y1);
                        crossings[row as usize - first_row].push(x);
                    }
                    row += 1.0;
                }
            }
        }
        for (offset, xs) in crossings.iter_mut().enumerate() {
            xs.sort_by(f64::total_cmp);
            for span in xs.chunks_exact(2) {
                let from = ((span[0] - self.west) / self.cell - 0.5).ceil().max(0.0);
                let to =
                    (((span[1] - self.west) / self.cell - 0.5).ceil()).min(self.columns as f64);
                let row_start = (first_row + offset) * self.columns;
                let mut column = from;
                while column < to {
                    self.cells[row_start + column as usize] = value;
                    column += 1.0;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(west: f64, south: f64, east: f64, north: f64) -> Vec<(f64, f64)> {
        vec![
            (west, south),
            (east, south),
            (east, north),
            (west, north),
            (west, south),
        ]
    }

    #[test]
    fn a_polygon_paints_the_cells_whose_centres_it_holds_and_a_hole_is_left_out() {
        let mut raster = Raster::new((0.0, 0.0, 100.0, 100.0), 10.0, 0u8);
        raster.paint(
            &vec![
                square(20.0, 20.0, 80.0, 80.0),
                square(40.0, 40.0, 60.0, 60.0),
            ],
            1,
        );
        let painted = (0..raster.rows)
            .flat_map(|row| (0..raster.columns).map(move |column| (column, row)))
            .filter(|&(column, row)| raster.get(column, row) == 1)
            .count();
        // 6 x 6 cells of the outline less 2 x 2 of the hole.
        assert_eq!(painted, 36 - 4);
        assert_eq!(raster.get(2, 2), 1, "a cell at the outline's corner");
        assert_eq!(raster.get(4, 4), 0, "a cell in the hole");
        assert_eq!(raster.get(1, 1), 0, "a cell outside");
    }

    #[test]
    fn a_polygon_beyond_the_raster_paints_nothing_and_one_over_its_edge_is_cut() {
        let mut raster = Raster::new((0.0, 0.0, 100.0, 100.0), 10.0, 0u8);
        raster.paint(&vec![square(200.0, 200.0, 300.0, 300.0)], 1);
        raster.paint(&vec![square(-50.0, 90.0, 20.0, 400.0)], 2);
        let twos = (0..raster.columns)
            .filter(|&column| raster.get(column, 0) == 2)
            .count();
        assert_eq!(twos, 2, "the top row from the raster's west edge to x = 20");
        assert_eq!(raster.get(5, 5), 0);
    }

    #[test]
    fn a_later_polygon_paints_over_an_earlier_one() {
        let mut raster = Raster::new((0.0, 0.0, 100.0, 100.0), 10.0, 0u8);
        raster.paint(&vec![square(0.0, 0.0, 100.0, 100.0)], 1);
        raster.paint(&vec![square(0.0, 0.0, 50.0, 100.0)], 2);
        assert_eq!((raster.get(0, 5), raster.get(9, 5)), (2, 1));
    }

    #[test]
    fn pages_are_named_by_their_layer_and_number() {
        assert_eq!(page_of("terrein_vlak-3.json", "terrein_vlak"), Some(3));
        assert_eq!(page_of("terrein_vlak-x.json", "terrein_vlak"), None);
        assert_eq!(page_of("waterdeel_vlak-0.json", "terrein_vlak"), None);
    }
}
