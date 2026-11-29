//! The listener and the air around it, played: where it stands, which way it
//! faces, and the air sound travels through.

use atrium::config::ListenerConfig;
use atrium::head_tracking::Pose;
use atrium_core::commands::Command;
use atrium_core::types::Vec3;
use atrium_world::Place;

use super::{rounded, Engine, Live};
use crate::api::EngineError;

/// How far ahead of the listener an auditioned or newly added sound stands (m).
const AHEAD_OF_LISTENER: f32 = 2.0;

impl Engine {
    /// A short way ahead of the listener, at ear height, in the scene file's
    /// coordinates.
    pub(crate) fn place_ahead(&self) -> Place {
        let pose = self.placement.get();
        let ahead = Vec3::new(pose.yaw.cos(), pose.yaw.sin(), 0.0);
        self.sounds()
            .place_at(pose.position + ahead * AHEAD_OF_LISTENER)
    }

    /// Put the listener at `pose`: heard from there at once, head tracking
    /// turns from it, and `scene()` reports it.
    pub(crate) fn play_listener(&self, scene: &mut Live, pose: Pose) -> Result<(), EngineError> {
        self.command(Command::SetListenerPose {
            position: pose.position,
            yaw: pose.yaw,
        })?;
        self.placement.set(pose);
        scene.description.listener = pose.position.into();
        Ok(())
    }

    /// The listener as the scene file writes it, for `pose`.
    pub(crate) fn listener_in_file(&self, pose: Pose) -> ListenerConfig {
        let place = self.place_rounded(pose.position.into());
        ListenerConfig {
            position: [place.x, place.y, place.z],
            yaw_degrees: rounded(pose.yaw.to_degrees().rem_euclid(360.0), 1.0),
        }
    }

    /// Give the place air at `temperature` °C and `humidity` %.
    pub(crate) fn play_air(
        &self,
        scene: &mut Live,
        temperature: f32,
        humidity: f32,
    ) -> Result<(), EngineError> {
        self.command(Command::SetAtmosphere {
            temperature_c: temperature,
            humidity_pct: humidity,
        })?;
        scene.description.temperature_c = temperature;
        scene.description.humidity_pct = humidity;
        Ok(())
    }
}
