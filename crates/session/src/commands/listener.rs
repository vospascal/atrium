//! The listener: where it stands, which way it faces, and what steers it.

use atrium::head_tracking::Pose;

use super::validate::{direction, point, refuse};
use crate::api::{EngineError, Position};
use crate::engine::{lock, Engine};
use crate::head_tracking::{head_trackers, HeadTracker};

/// The largest head turn a command can ask for (degrees): a steady turn of a
/// few hundred degrees a second for days.
const MOST_HEAD_DEGREES: f64 = 1e9;

impl Engine {
    /// Move the listener to `position`, facing the way it faced. Every sound
    /// is heard from there at once; head tracking turns from there; the
    /// scene file keeps it.
    pub(super) fn listener_position(&self, position: Position) -> Result<(), EngineError> {
        let mut scene = lock(&self.scene);
        let pose = Pose {
            position: position.into(),
            ..self.placement.get()
        };
        self.play_listener(&mut scene, pose)?;
        scene.document.listener = self.listener_in_file(pose);
        Ok(())
    }

    /// Turn the listener to face along `facing`, a direction over the
    /// ground, as a sound is turned. Head tracking turns from there.
    pub(super) fn listener_facing(&self, facing: Position) -> Result<(), EngineError> {
        let mut scene = lock(&self.scene);
        let pose = Pose {
            yaw: facing.y.atan2(facing.x),
            ..self.placement.get()
        };
        self.play_listener(&mut scene, pose)?;
        scene.document.listener = self.listener_in_file(pose);
        Ok(())
    }

    /// Turn the head `yaw_degrees` from the way the body faces, as a tracker's
    /// packet does (`atrium::head_tracking`): the heading is the placement's
    /// plus the turn, taken round once, and the position is where the
    /// placement puts the listener. The placement is not changed and no
    /// document is written: the next turn, a tracker or a move of the listener
    /// replaces it.
    pub(super) fn listener_head(&self, yaw_degrees: f64) -> Result<(), EngineError> {
        let pose = self.placement.get();
        let yaw =
            (pose.yaw as f64 + yaw_degrees.to_radians()).rem_euclid(std::f64::consts::TAU) as f32;
        self.command(atrium_core::commands::Command::SetListenerPose {
            position: pose.position,
            yaw,
        })
    }

    /// Let `tracker` steer the listener, or stop with `None`. Stopping turns
    /// the listener back to the way the scene faces it. Any tracker already
    /// running is stopped first, and has let go of its port when this returns.
    pub(super) fn listener_head_tracker(
        &self,
        tracker: Option<HeadTracker>,
    ) -> Result<(), EngineError> {
        let mut head_tracking = lock(&self.head_tracking);
        // Stop before starting: both listen on the same port.
        *head_tracking = None;
        let Some(tracker) = tracker else {
            return Ok(());
        };
        let started = atrium::head_tracking::start(
            tracker.into(),
            self.commands.clone(),
            self.placement.clone(),
        )
        .map_err(|error| EngineError::HeadTracking(error.to_string()))?;
        *head_tracking = Some(started);
        Ok(())
    }

    /// Take the way the head faces now as straight ahead
    /// (`HeadTracking::centre`).
    pub(super) fn listener_head_centre(&self) -> Result<(), EngineError> {
        self.check_head_centre()?;
        match lock(&self.head_tracking).as_ref() {
            Some(tracking) if tracking.centre() => Ok(()),
            _ => refuse(NOTHING_TO_CENTRE),
        }
    }

    /// Whether `listener.head_centre` can run: a tracker runs and has sent a
    /// head turn to centre on.
    pub(super) fn check_head_centre(&self) -> Result<(), EngineError> {
        match lock(&self.head_tracking).as_ref() {
            None => refuse("head tracking is off: choose a tracker first"),
            Some(tracking) if !tracking.can_centre() => refuse(NOTHING_TO_CENTRE),
            Some(_) => Ok(()),
        }
    }
}

/// Why a head cannot be centred while its tracker runs.
const NOTHING_TO_CENTRE: &str = "no head movement has arrived yet to centre on";

/// Whether `listener.position` can run: the position is in the world.
pub(super) fn check_listener_position(position: Position) -> Result<(), EngineError> {
    point("position", position).map(drop)
}

/// Whether `listener.facing` can run: the direction points somewhere over
/// the ground.
pub(super) fn check_listener_facing(facing: Position) -> Result<(), EngineError> {
    direction("facing", facing).map(drop)
}

/// Whether `listener.head` can run: the turn is a number a head can make.
pub(super) fn check_head(yaw_degrees: f64) -> Result<(), EngineError> {
    if !(yaw_degrees.is_finite() && yaw_degrees.abs() <= MOST_HEAD_DEGREES) {
        return refuse(format!(
            "`yaw_degrees` must be a number from -{MOST_HEAD_DEGREES} to {MOST_HEAD_DEGREES}, not {yaw_degrees}"
        ));
    }
    Ok(())
}

/// Whether `listener.head_tracker` can run: the tracker is one this platform
/// has. Whether its headphones answer is only known once it runs.
pub(super) fn check_head_tracker(tracker: Option<HeadTracker>) -> Result<(), EngineError> {
    match tracker {
        Some(tracker) if !head_trackers().contains(&tracker) => Err(EngineError::HeadTracking(
            "that tracker does not run on this platform".into(),
        )),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use crate::engine::test_support::{play_for, quiet, run, stepped, telemetry_when};
    use crate::head_tracking::{HeadTracker, HeadTrackingStatus};
    use crate::{Command, Engine};

    /// A head turn is turned from the body's facing, positive to the left,
    /// as a tracker turns it: the frog scene faces north, so 90° to the left
    /// faces west and 90° to the right east, and 450° is 90° again. The scene
    /// does not change, it is not saved and undo leaves it alone; turning the
    /// body turns the head's starting point, and a head turn is taken from
    /// there.
    #[test]
    fn a_head_turn_is_from_the_body_and_is_not_in_the_scene() {
        let engine = stepped("scenes/frog.yaml");
        quiet(&engine);
        let facing = |engine: &Engine| {
            play_for(engine, 0.05);
            telemetry_when(engine, |_| true).listener_facing
        };
        let head = |yaw_degrees: f64| Command::ListenerHead { yaw_degrees };
        let north = facing(&engine);
        assert!(north.y > 0.99, "the scene faces north");

        let outcome = run(&engine, head(90.0));
        assert!(
            !outcome.changed && outcome.step.is_none(),
            "not a step of the scene"
        );
        let west = facing(&engine);
        assert!(west.x < -0.99 && west.y.abs() < 1e-3, "{west:?}");
        run(&engine, head(-90.0));
        assert!(facing(&engine).x > 0.99, "east");
        run(&engine, head(450.0));
        assert!(facing(&engine).x < -0.99, "a full turn more is the same");
        run(&engine, head(0.0));
        assert!(
            facing(&engine).y > 0.99,
            "no turn faces the way the body does"
        );
        assert!(!engine.unsaved(), "a head turn is nothing to save");

        // The body turned to face east: the head turns from there.
        run(
            &engine,
            Command::ListenerFacing {
                facing: crate::Position {
                    x: 1.0,
                    y: 0.0,
                    z: 0.0,
                },
            },
        );
        run(&engine, head(90.0));
        assert!(facing(&engine).y > 0.99, "east turned left is north");
        assert!(engine.unsaved(), "the body's turn is in the scene");
    }

    /// Binds the tracker port, so nothing else may be listening on it:
    /// `cargo test -p atrium-session -- --ignored`.
    #[test]
    #[ignore = "binds the head tracking port (UDP 4242), which a running tracker holds"]
    fn head_tracking_holds_its_port_only_while_it_is_on() {
        let engine = stepped("scenes/frog.yaml");
        // OpenTrack's default port, which the engine listens on.
        let port_is_free = || std::net::UdpSocket::bind(("127.0.0.1", 4242)).is_ok();
        assert!(port_is_free(), "stop the running head tracker first");
        quiet(&engine);
        let track = |tracker| Command::ListenerHeadTracker { tracker };

        run(&engine, track(Some(HeadTracker::External)));
        assert!(!port_is_free(), "the tracker listens while it is on");

        // Asking again restarts it on the same port instead of failing.
        run(&engine, track(Some(HeadTracker::External)));

        run(&engine, track(None));
        assert!(port_is_free(), "switching off frees the port at once");

        // A scene change closes the engine with tracking still on. The next
        // scene's engine binds the same port straight away.
        run(&engine, track(Some(HeadTracker::External)));
        drop(engine);
        assert!(port_is_free(), "closing the engine stops head tracking");
    }

    /// With no tracker running there is no head to centre: refused, and
    /// checking says so first.
    #[test]
    fn a_head_is_centred_only_while_a_tracker_runs() {
        let engine = stepped("scenes/frog.yaml");
        let check = engine.check(&Command::ListenerHeadCentre);
        assert!(!check.enabled);
        assert_eq!(
            check.reason.as_deref(),
            Some("head tracking is off: choose a tracker first")
        );
        assert!(engine.execute(Command::ListenerHeadCentre).is_err());
    }

    /// What the app's map and Settings read: whether a tracker is chosen,
    /// whether it is sending, and where the head points. A stand-in tracker
    /// sends one OpenTrack packet over loopback. Opens the default output
    /// device at zero volume: the packet crosses a real socket on the wall
    /// clock, which a stepped engine, rendering faster than that, would not
    /// wait for: `cargo test -p atrium-session -- --ignored`.
    #[test]
    #[ignore = "opens the default output device and the head tracking port"]
    fn telemetry_shows_whether_a_tracker_is_sending_and_where_the_head_points() {
        std::env::set_current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
            .expect("repository root");
        // The frog scene faces the listener north: +Y.
        let engine = Engine::new("scenes/frog.yaml".into(), None, None).expect("scene should play");
        quiet(&engine);
        let track = |tracker| Command::ListenerHeadTracker { tracker };

        let at_rest = telemetry_when(&engine, |_| true);
        assert_eq!(at_rest.head_tracking, HeadTrackingStatus::Off);
        assert!(at_rest.listener_facing.y > 0.99, "the scene faces north");

        run(&engine, track(Some(HeadTracker::External)));
        let listening = telemetry_when(&engine, |telemetry| {
            telemetry.head_tracking != HeadTrackingStatus::Off
        });
        assert_eq!(
            listening.head_tracking,
            HeadTrackingStatus::Waiting,
            "chosen, but nothing has been sent"
        );

        // A 90° left turn, which a tracker reports as −90°. North turns west.
        let left_turn: Vec<u8> = [0.0f64, 0.0, 0.0, -90.0, 0.0, 0.0]
            .iter()
            .flat_map(|value| value.to_le_bytes())
            .collect();
        std::net::UdpSocket::bind(("127.0.0.1", 0))
            .and_then(|tracker| tracker.send_to(&left_turn, ("127.0.0.1", 4242)))
            .expect("the stand-in tracker sends");
        let turned = telemetry_when(&engine, |telemetry| {
            telemetry.head_tracking == HeadTrackingStatus::Receiving
                && telemetry.listener_facing.x < -0.99
        });
        assert!(turned.listener_facing.y.abs() < 0.1, "the head points west");

        // Centred while it points west: west is straight ahead, so the scene
        // faces the listener north again.
        run(&engine, Command::ListenerHeadCentre);
        telemetry_when(&engine, |telemetry| telemetry.listener_facing.y > 0.99);

        run(&engine, track(None));
        telemetry_when(&engine, |telemetry| {
            telemetry.head_tracking == HeadTrackingStatus::Off && telemetry.listener_facing.y > 0.99
        });
    }
}
