//! The threads that draw pictures so the window never waits for them: one lays
//! maps out, cuts them into pieces and draws the chunks of the pieces that
//! changed (side by side on several threads, `piece_draw.rs`) and the close
//! pictures; one reads the system's fonts once; and one draws the palette
//! (milliseconds, but behind the others it would wait seconds, and a click on a
//! row must show at once).
//!
//! The first takes only the newest of what is asked while it is busy: an edit
//! made during a refresh is not lost, the app asks for the map as it is when the
//! refresh is done, but ten edits during one refresh are one refresh after it,
//! not ten. The pieces it has drawn are compared with those of the newest map,
//! so skipping a refresh loses nothing either.

use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::Duration;

use atrium_tiles::TileMap;

use crate::close_picture::CloseTimes;
use crate::geometry::MetreRect;
use crate::image::Image;
use crate::palette::Choice;
use crate::palette_svg;
use crate::pipeline::{DrawTimes, Laid, Pipeline};
use crate::rasterise;
use crate::view::View;

/// What comes back to the app.
pub enum Event {
    /// The map of `revision` is laid out and cut into pieces: this is its page,
    /// and the chunks of `laid.draw` follow.
    Page {
        revision: u64,
        laid: Laid,
    },
    /// A chunk's picture, with its levels.
    Chunk {
        piece: atrium_tiles::Piece,
        levels: Vec<Image>,
    },
    /// Every chunk the edit of `revision` changed has been sent.
    Drawn {
        revision: u64,
        times: DrawTimes,
    },
    /// A close picture of `view`, drawn from the pieces of the map of `revision`.
    Sharpened {
        revision: u64,
        view: View,
        image: Image,
        times: CloseTimes,
    },
    Palette {
        image: Image,
    },
    /// The system's fonts are read, in this long.
    FontsRead(Duration),
    BlueprintFailed(String),
    Failed(String),
}

enum BlueprintRequest {
    Rebuild {
        revision: u64,
        map: TileMap,
        visible: Option<MetreRect>,
    },
    Sharpen {
        view: View,
    },
}

type Rebuild = (u64, TileMap, Option<MetreRect>);

/// Of the requests that piled up while the thread was busy, the newest rebuild and
/// the newest sharpening: an older one of either kind is of a map or a view
/// nobody looks at any more.
fn newest(requests: Vec<BlueprintRequest>) -> (Option<Rebuild>, Option<View>) {
    let mut rebuild = None;
    let mut sharpen = None;
    for request in requests {
        match request {
            BlueprintRequest::Rebuild {
                revision,
                map,
                visible,
            } => rebuild = Some((revision, map, visible)),
            BlueprintRequest::Sharpen { view } => sharpen = Some(view),
        }
    }
    (rebuild, sharpen)
}

/// The thread that lays maps out and draws their chunks, and the close pictures.
pub struct BlueprintWorker {
    requests: Sender<BlueprintRequest>,
}

impl BlueprintWorker {
    pub fn spawn(
        seed: u64,
        threads: usize,
        deliver: impl Fn(Event) + Send + Clone + 'static,
    ) -> BlueprintWorker {
        // The fonts are read beside the first layout, which does not need them;
        // the first piece that has text waits for them if they are not done.
        let fonts = deliver.clone();
        thread::Builder::new()
            .name("fonts".into())
            .spawn(move || fonts(Event::FontsRead(rasterise::load_fonts())))
            .expect("a thread starts");
        let (requests, inbox) = mpsc::channel();
        thread::Builder::new()
            .name("blueprint".into())
            .spawn(move || blueprint_loop(Pipeline::new(seed, threads), inbox, deliver))
            .expect("a thread starts");
        BlueprintWorker { requests }
    }

    pub fn rebuild(&self, revision: u64, map: TileMap, visible: Option<MetreRect>) {
        let _ = self.requests.send(BlueprintRequest::Rebuild {
            revision,
            map,
            visible,
        });
    }

    pub fn sharpen(&self, view: View) {
        let _ = self.requests.send(BlueprintRequest::Sharpen { view });
    }
}

fn blueprint_loop(
    mut pipeline: Pipeline,
    inbox: Receiver<BlueprintRequest>,
    deliver: impl Fn(Event),
) {
    while let Ok(first) = inbox.recv() {
        let mut requests = vec![first];
        requests.extend(inbox.try_iter());
        let (rebuild, mut sharpen) = newest(requests);
        if let Some((revision, map, visible)) = rebuild {
            let mut changed = None;
            let result = pipeline.rebuild(
                revision,
                &map,
                visible,
                |laid| {
                    changed = Some((laid.draw.clone(), laid.dropped.clone()));
                    deliver(Event::Page {
                        revision,
                        laid: laid.clone(),
                    });
                },
                |piece, levels| deliver(Event::Chunk { piece, levels }),
            );
            match result {
                Ok(times) => deliver(Event::Drawn { revision, times }),
                Err(why) => deliver(Event::BlueprintFailed(why)),
            }
            // The view that was close is drawn again if the edit changed ground in it,
            // without waiting for the window to ask: its picture was dropped with the chunks.
            if let Some((drawn, dropped)) = changed {
                sharpen = sharpen.or(pipeline.close_view_changed_by(&drawn, &dropped));
            }
        }
        if let Some(view) = sharpen {
            match pipeline.close_picture(&view) {
                Ok(Some((revision, image, times))) => deliver(Event::Sharpened {
                    revision,
                    view,
                    image,
                    times,
                }),
                Ok(None) => {}
                Err(why) => deliver(Event::Failed(why)),
            }
        }
    }
}

pub struct PaletteWorker {
    requests: Sender<(Choice, f64)>,
}

impl PaletteWorker {
    pub fn spawn(deliver: impl Fn(Event) + Send + 'static) -> PaletteWorker {
        let (requests, inbox) = mpsc::channel::<(Choice, f64)>();
        thread::Builder::new()
            .name("palette".into())
            .spawn(move || {
                while let Ok(first) = inbox.recv() {
                    let (choice, scale) = inbox.try_iter().last().unwrap_or(first);
                    match rasterise::draw_svg(&palette_svg::write(choice), scale) {
                        Ok(image) => deliver(Event::Palette { image }),
                        Err(why) => deliver(Event::Failed(why)),
                    }
                }
            })
            .expect("a thread starts");
        PaletteWorker { requests }
    }

    /// Draw the palette with `choice` highlighted at `scale` physical pixels to a logical one.
    pub fn draw(&self, choice: Choice, scale: f64) {
        let _ = self.requests.send((choice, scale));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::{MetreRect, PixelRect};

    fn view() -> View {
        View::fitted(
            MetreRect {
                west: 0.0,
                south: 0.0,
                east: 10.0,
                north: 10.0,
            },
            PixelRect {
                left: 0.0,
                top: 0.0,
                width: 100.0,
                height: 100.0,
            },
        )
    }

    #[test]
    fn of_many_requests_only_the_newest_of_each_kind_is_done() {
        let map = |text: &str| TileMap::parse(text).unwrap();
        let mut moved = view();
        moved.pan_by_pixels(5.0, 5.0);
        let (rebuild, sharpen) = newest(vec![
            BlueprintRequest::Rebuild {
                revision: 1,
                map: map("pa"),
                visible: None,
            },
            BlueprintRequest::Sharpen { view: view() },
            BlueprintRequest::Rebuild {
                revision: 3,
                map: map("wo"),
                visible: Some(view().visible()),
            },
            BlueprintRequest::Sharpen { view: moved },
        ]);
        assert_eq!(rebuild, Some((3, map("wo"), Some(view().visible()))));
        assert_eq!(sharpen, Some(moved));
    }

    #[test]
    fn a_request_of_one_kind_leaves_the_other_empty() {
        let (rebuild, sharpen) = newest(vec![BlueprintRequest::Sharpen { view: view() }]);
        assert_eq!((rebuild, sharpen), (None, Some(view())));
    }
}
