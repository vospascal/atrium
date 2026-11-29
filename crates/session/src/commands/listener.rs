//! The listener: where it stands, which way it faces, and what steers it.

use atrium::head_tracking::Pose;

use super::validate::{direction, point};
use crate::api::{EngineError, Position};
use crate::engine::{lock, Engine};
use crate::head_tracking::{head_trackers, HeadTracker};

impl Engine {
    /// Move the listener to `position`, facing the way it faced. Every sound
    /// is heard from there at once; head tracking turns from there; the
    /// scene file keeps it.
    pub(super) fn listener_position(&self, position: Position) -> Result<(), EngineError> {
        let position = point("position", position)?;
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
        let facing = direction("facing", facing)?;
        let mut scene = lock(&self.scene);
        let pose = Pose {
            yaw: facing.y.atan2(facing.x),
            ..self.placement.get()
        };
        self.play_listener(&mut scene, pose)?;
        scene.document.listener = self.listener_in_file(pose);
        Ok(())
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
        if !head_trackers().contains(&tracker) {
            return Err(EngineError::HeadTracking(
                "that tracker does not run on this platform".into(),
            ));
        }
        let started = atrium::head_tracking::start(
            tracker.into(),
            self.commands.clone(),
            self.placement.clone(),
        )
        .map_err(|error| EngineError::HeadTracking(error.to_string()))?;
        *head_tracking = Some(started);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use crate::engine::test_support::{quiet, run, stepped, telemetry_when};
    use crate::head_tracking::{HeadTracker, HeadTrackingStatus};
    use crate::{Command, Engine};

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
        let engine = Engine::new("scenes/frog.yaml".into()).expect("scene should play");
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

        run(&engine, track(None));
        telemetry_when(&engine, |telemetry| {
            telemetry.head_tracking == HeadTrackingStatus::Off && telemetry.listener_facing.y > 0.99
        });
    }
}
