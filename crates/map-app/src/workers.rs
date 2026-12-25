//! The threads that draw pictures so the window never waits for them: one lays
//! maps out; one cuts each layout into pieces and draws the chunks of the pieces
//! that changed (side by side on several threads, `piece_draw.rs`); one draws the
//! detail of the chunks in view (`detail.rs`), which takes seconds at the
//! largest and so must not make an edit wait; one reads the system's fonts
//! once; and one draws the palette (milliseconds, but behind the others it
//! would wait seconds, and a click on a row must show at once).
//!
//! The first takes only the newest of what is asked while it is busy: ten edits
//! during one layout are one layout after it, not ten. It hands each layout to
//! the second and waits until that one takes it, so it is one layout ahead and
//! no more: the map of the next edit is laid out while the pieces of the last
//! are cut and drawn, and an edit made meanwhile is in the layout after. The
//! second is given every layout, in order (`pipeline::Layouts`); the pieces it
//! has drawn are compared with those of each, so a map never laid out loses
//! nothing. The detail thread takes only its newest request too, and a new
//! request also stops the one being drawn from starting more pictures.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender, SyncSender};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use atrium_tiles::{Piece, Pieces, TileMap};

use crate::control::channel::Failure;
use crate::detail::Want;
use crate::image::Image;
use crate::palette::Choice;
use crate::palette_svg;
use crate::piece_draw::draw_details;
use crate::pipeline::{DrawTimes, Drawn, Laid, Laying, Layouts, Pipeline};
use crate::rasterise;
use crate::sight::Sight;

/// A control request and where its answer goes.
pub struct ControlRequest {
    pub method: String,
    pub params: serde_json::Value,
    pub reply: Sender<Result<serde_json::Value, Failure>>,
}

/// What comes back to the app.
pub enum Event {
    /// A request from the control channel, to be answered on the thread that owns the window.
    Control(ControlRequest),
    /// The map of `revision` is laid out and cut into pieces: this is its page,
    /// and the chunks of `laid.draw` follow.
    Page {
        revision: u64,
        laid: Laid,
    },
    /// A chunk: its picture with its levels, the picture of where its water is painted, and
    /// the ground it is drawn over with the trees that stand on it and the water in it.
    Chunk {
        piece: atrium_tiles::Piece,
        drawn: Drawn,
    },
    /// Every chunk the edit of `revision` changed has been sent.
    Drawn {
        revision: u64,
        times: DrawTimes,
    },
    /// The picture of a chunk's detail, drawn from the pieces of the map of
    /// `revision`: `level` is its size (`detail.rs`).
    Detail {
        revision: u64,
        piece: Piece,
        level: u32,
        levels: Vec<Image>,
        /// The sharper picture of where the chunk's water is painted, if it has water.
        water: Option<Vec<Image>>,
        /// How long drawing it took, one thread's time.
        took: Duration,
    },
    Palette {
        image: Image,
    },
    /// A map the derived-maps worker made is ready: a frame takes it (`derived.rs`).
    Derived,
    /// The system's fonts are read, in this long.
    FontsRead(Duration),
    BlueprintFailed(String),
    Failed(String),
}

struct Rebuild {
    revision: u64,
    /// The seed the map is laid out with: it travels with the map, so a map of another seed is laid out
    /// by the threads that laid the one before out.
    seed: u64,
    map: TileMap,
    visible: Option<Sight>,
}

/// Of the requests that piled up while the thread was busy, the newest: an
/// older one is of a map nobody looks at any more.
fn newest(requests: Vec<Rebuild>) -> Option<Rebuild> {
    requests.into_iter().last()
}

/// A map laid out, for the thread that cuts its pieces and draws its chunks.
struct LaidOut {
    request: Rebuild,
    laying: Laying,
}

/// The two threads that lay maps out and that cut and draw them.
pub struct BlueprintWorker {
    requests: Sender<Rebuild>,
}

impl BlueprintWorker {
    pub fn spawn(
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
        // no room in it: the layout thread waits with a layout until the other takes it
        let (laid, layouts) = mpsc::sync_channel(0);
        thread::Builder::new()
            .name("layout".into())
            .spawn(move || layout_loop(Layouts::new(0), inbox, laid))
            .expect("a thread starts");
        thread::Builder::new()
            .name("blueprint".into())
            .spawn(move || blueprint_loop(Pipeline::new(0, threads), layouts, deliver))
            .expect("a thread starts");
        BlueprintWorker { requests }
    }

    pub fn rebuild(&self, revision: u64, seed: u64, map: TileMap, visible: Option<Sight>) {
        let _ = self.requests.send(Rebuild {
            revision,
            seed,
            map,
            visible,
        });
    }
}

fn layout_loop(mut layouts: Layouts, inbox: Receiver<Rebuild>, laid: SyncSender<LaidOut>) {
    while let Ok(first) = inbox.recv() {
        let mut requests = vec![first];
        requests.extend(inbox.try_iter());
        let Some(request) = newest(requests) else {
            continue;
        };
        layouts.set_seed(request.seed);
        let laying = layouts.of(&request.map);
        if laid.send(LaidOut { request, laying }).is_err() {
            return;
        }
    }
}

fn blueprint_loop(mut pipeline: Pipeline, layouts: Receiver<LaidOut>, deliver: impl Fn(Event)) {
    while let Ok(LaidOut { request, laying }) = layouts.recv() {
        let Rebuild {
            revision,
            seed,
            map,
            visible,
        } = request;
        pipeline.set_seed(seed);
        let result = pipeline.rebuild_laid(
            &map,
            laying,
            visible,
            |laid| {
                deliver(Event::Page {
                    revision,
                    laid: laid.clone(),
                });
            },
            |piece, drawn| deliver(Event::Chunk { piece, drawn }),
        );
        match result {
            Ok(times) => deliver(Event::Drawn { revision, times }),
            Err(why) => deliver(Event::BlueprintFailed(why)),
        }
    }
}

/// What the detail thread is asked: draw these pictures from these pieces.
struct DetailRequest {
    revision: u64,
    pieces: Arc<Pieces>,
    wanted: Vec<Want>,
}

/// The thread that draws the detail of the chunks in view, on `threads` threads
/// side by side, nearest first.
pub struct DetailWorker {
    requests: Sender<DetailRequest>,
    /// Set when a request is made, to stop the one being drawn from starting
    /// more pictures: what it has under way finishes and is delivered.
    stop: Arc<AtomicBool>,
}

impl DetailWorker {
    pub fn spawn(threads: usize, deliver: impl Fn(Event) + Send + 'static) -> DetailWorker {
        let (requests, inbox) = mpsc::channel::<DetailRequest>();
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = Arc::clone(&stop);
        thread::Builder::new()
            .name("detail".into())
            .spawn(move || {
                while let Ok(first) = inbox.recv() {
                    let request = inbox.try_iter().last().unwrap_or(first);
                    stopped.store(false, Ordering::Relaxed);
                    let DetailRequest {
                        revision,
                        pieces,
                        wanted,
                    } = request;
                    draw_details(
                        &pieces,
                        &wanted,
                        threads,
                        &stopped,
                        |want, drawn| match drawn {
                            Ok(drawn) => deliver(Event::Detail {
                                revision,
                                piece: want.piece,
                                level: want.level,
                                levels: drawn.levels,
                                water: drawn.water,
                                took: drawn.reading + drawn.drawing,
                            }),
                            Err(why) => deliver(Event::Failed(why)),
                        },
                    );
                }
            })
            .expect("a thread starts");
        DetailWorker { requests, stop }
    }

    /// Draw `wanted` from the pieces of the map of `revision`, instead of what was asked for before.
    pub fn draw(&self, revision: u64, pieces: Arc<Pieces>, wanted: Vec<Want>) {
        self.stop.store(true, Ordering::Relaxed);
        let _ = self.requests.send(DetailRequest {
            revision,
            pieces,
            wanted,
        });
    }
}

pub struct PaletteWorker {
    requests: Sender<(Option<Choice>, f64)>,
}

impl PaletteWorker {
    pub fn spawn(deliver: impl Fn(Event) + Send + 'static) -> PaletteWorker {
        let (requests, inbox) = mpsc::channel::<(Option<Choice>, f64)>();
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

    /// Draw the palette with `choice` highlighted, if a row is chosen, at `scale` physical pixels to a
    /// logical one.
    pub fn draw(&self, choice: Option<Choice>, scale: f64) {
        let _ = self.requests.send((choice, scale));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map(text: &str) -> TileMap {
        TileMap::parse(text).unwrap()
    }

    #[test]
    fn of_many_requests_only_the_newest_is_done() {
        let request = |revision: u64, text: &str| Rebuild {
            revision,
            seed: 1,
            map: map(text),
            visible: None,
        };
        let newest = newest(vec![request(1, "pa"), request(2, "wo"), request(3, "he")]);
        assert_eq!(newest.map(|request| request.revision), Some(3));
    }
}
