//! A line that sounds along its length, as a shore or a stream does: what arrives of it.

use std::f64::consts::TAU;

use crate::air::path_loss_decibels;
use crate::api::{Air, Listener};
use crate::bearings::{bearing, Bearings};

/// One straight stretch: its two ends, east and north in metres.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Segment {
    pub(crate) start: (f64, f64),
    pub(crate) end: (f64, f64),
}

impl Segment {
    pub(crate) fn middle(&self) -> (f64, f64) {
        (
            (self.start.0 + self.end.0) / 2.0,
            (self.start.1 + self.end.1) / 2.0,
        )
    }

    /// The point of the stretch nearest to a point.
    pub(crate) fn nearest(&self, east: f64, north: f64) -> (f64, f64) {
        let along = (self.end.0 - self.start.0, self.end.1 - self.start.1);
        let fraction = (((east - self.start.0) * along.0 + (north - self.start.1) * along.1)
            / (along.0 * along.0 + along.1 * along.1))
            .clamp(0.0, 1.0);
        (
            self.start.0 + along.0 * fraction,
            self.start.1 + along.1 * fraction,
        )
    }

    /// The distance from a point to the nearest point of the stretch.
    pub(crate) fn distance(&self, east: f64, north: f64) -> f64 {
        let nearest = self.nearest(east, north);
        (nearest.0 - east).hypot(nearest.1 - north)
    }
}

/// How a line sounds.
pub(crate) struct Voice {
    /// Sound power per metre, in units of intensity times metres: a long straight line gives
    /// power / (2 distance).
    pub(crate) power_per_metre: f64,
    /// The nearest the line counts as being, in metres.
    pub(crate) least_distance: f64,
    /// How high above the ground it sounds, in metres.
    pub(crate) height: f64,
}

/// What arrives at a listener.
pub(crate) struct Received {
    pub(crate) bearings: Bearings,
    pub(crate) intensity: f64,
    /// To the nearest part, in metres.
    pub(crate) nearest: f64,
}

/// What `listener` receives of `segments`, each stretch its part of the line's integral.
pub(crate) fn received(
    segments: &[Segment],
    voice: &Voice,
    listener: Listener,
    air: Air,
) -> Received {
    let mut received = Received {
        bearings: Bearings::new(),
        intensity: 0.0,
        nearest: f64::INFINITY,
    };
    for segment in segments {
        received.nearest = received
            .nearest
            .min(segment.distance(listener.east, listener.north));
        let length = (segment.end.0 - segment.start.0).hypot(segment.end.1 - segment.start.1);
        let along = (
            (segment.end.0 - segment.start.0) / length,
            (segment.end.1 - segment.start.1) / length,
        );
        let start = (
            segment.start.0 - listener.east,
            segment.start.1 - listener.north,
        );
        let end = (
            segment.end.0 - listener.east,
            segment.end.1 - listener.north,
        );
        let start_along = start.0 * along.0 + start.1 * along.1;
        let beside = (start.0 * along.1 - start.1 * along.0)
            .abs()
            .max(voice.least_distance);
        // The integral of 1 / (2 pi r^2) along the stretch is the angle it takes up over
        // 2 pi times the distance beside it.
        let angle = ((start_along + length) / beside).atan() - (start_along / beside).atan();
        let middle = segment.middle();
        let (away_east, away_north) = (listener.east - middle.0, listener.north - middle.1);
        let distance = away_east.hypot(away_north).max(voice.least_distance);
        let loss = path_loss_decibels(
            distance,
            voice.height,
            listener.height,
            (away_east / distance, away_north / distance),
            air,
        );
        let intensity = voice.power_per_metre * angle / (TAU * beside) * 10f64.powf(-loss / 10.0);
        received.intensity += intensity;
        // Where the stretch is seen: the two ends, or right round it from very close.
        received
            .bearings
            .spread(bearing(start.0, start.1), bearing(end.0, end.1), intensity);
    }
    received
}
