//! What each command is: its name in an undo list, its kind, and its body.
//!
//! The one exhaustive `match` over [`Command`], so a command added without
//! a name, a kind and a body does not compile. The bodies are in the files
//! beside it, one per area.

use super::edit::Direction;
use super::{lab, listener, output, scene, transport};
use crate::api::EngineError;
use crate::command::Command;
use crate::engine::Engine;

/// What a command does to the session, which decides where `execute` keeps
/// it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CommandKind {
    /// Changes the scene document: kept in the scene's history when it
    /// changed something.
    Edit,
    /// Changes the lab session's mixer: kept in the lab's own history when it
    /// changed something.
    LabEdit,
    /// What this listener hears, or how it is driven: pausing, a mute, the
    /// volume, the output, a head tracker, an audition, the lab's playback
    /// and the rest of the lab session that no history keeps. Never in a
    /// history.
    Listener,
    /// Reads or writes a file. Not in a history; a saved scene is saved.
    File,
    /// An undo or a redo: moves a document along its history, and is not a
    /// step of it.
    Travel,
}

/// What a body reports beyond success.
#[derive(Debug, Default)]
pub(super) struct Reported {
    /// The id of the sound it created.
    pub(super) created: Option<String>,
    /// The name of the step an undo or a redo took.
    pub(super) travelled: Option<String>,
}

/// A body, with the command's parameters moved into it.
pub(super) type Body = Box<dyn FnOnce(&Engine) -> Result<Reported, EngineError>>;

/// A command resolved: what it is called in an undo list, what kind it is,
/// and what it does.
pub(super) struct Dispatch {
    pub(super) label: &'static str,
    pub(super) kind: CommandKind,
    pub(super) body: Body,
}

impl Dispatch {
    /// A command whose body reports nothing but success.
    fn of(
        label: &'static str,
        kind: CommandKind,
        body: impl FnOnce(&Engine) -> Result<(), EngineError> + 'static,
    ) -> Self {
        Self {
            label,
            kind,
            body: Box::new(move |engine| body(engine).map(|()| Reported::default())),
        }
    }

    /// A command that creates a sound and gives its id.
    fn creating(
        label: &'static str,
        kind: CommandKind,
        body: impl FnOnce(&Engine) -> Result<String, EngineError> + 'static,
    ) -> Self {
        Self {
            label,
            kind,
            body: Box::new(move |engine| {
                body(engine).map(|created| Reported {
                    created: Some(created),
                    ..Reported::default()
                })
            }),
        }
    }
}

/// Resolve `command`.
pub(super) fn dispatch(command: Command) -> Dispatch {
    use CommandKind::{Edit, File, LabEdit, Listener, Travel};
    match command {
        Command::TransportPause { paused } => Dispatch::of("Pause", Listener, move |engine| {
            engine.transport_pause(paused)
        }),
        Command::TransportSeek { seconds } => Dispatch::of("Seek", Listener, move |engine| {
            engine.transport_seek(seconds)
        }),
        Command::TransportPlayInStep { anchor, sounds } => {
            Dispatch::of("Play in step", Listener, move |engine| {
                engine.transport_play_in_step(&anchor, &sounds)
            })
        }

        Command::SceneKindSet { kind } => {
            Dispatch::of("Scene kind", Edit, move |engine| engine.scene_kind(kind))
        }
        Command::ScenePlace { place } => {
            Dispatch::of("Place", Edit, move |engine| engine.scene_place(place))
        }
        Command::SceneWeather { weather } => {
            Dispatch::of("Weather", Edit, move |engine| engine.scene_weather(weather))
        }
        Command::SceneWeatherSpeed { speed } => {
            Dispatch::of("Weather speed", Listener, move |engine| {
                engine.scene_weather_speed(speed)
            })
        }
        Command::SceneAtmosphere {
            temperature_c,
            humidity_pct,
        } => Dispatch::of("Air", Edit, move |engine| {
            engine.scene_atmosphere(temperature_c, humidity_pct)
        }),
        Command::SceneSave { path, title } => {
            Dispatch::of("Save", File, move |engine| engine.scene_save(&path, &title))
        }

        Command::SoundAdd { preset, position } => {
            Dispatch::creating("Add sound", Edit, move |engine| {
                engine.sound_add(&preset, position)
            })
        }
        Command::SoundDuplicate { sound, position } => {
            Dispatch::creating("Duplicate sound", Edit, move |engine| {
                engine.sound_duplicate(&sound, position)
            })
        }
        Command::SoundIdentity {
            sound,
            name,
            color,
            group,
        } => Dispatch::of("Rename sound", Edit, move |engine| {
            engine.sound_identity(&sound, &name, color.as_deref(), group.as_deref())
        }),
        Command::SoundRemove { sound } => Dispatch::of("Remove sound", Edit, move |engine| {
            engine.sound_remove(&sound)
        }),
        Command::SoundMute { sound, muted } => Dispatch::of("Mute", Listener, move |engine| {
            engine.sound_mute(&sound, muted)
        }),

        Command::SoundLevel { sound, level_db } => {
            Dispatch::of("Sound level", Edit, move |engine| {
                engine.sound_level(&sound, level_db)
            })
        }
        Command::SoundPosition { sound, position } => {
            Dispatch::of("Move sound", Edit, move |engine| {
                engine.sound_position(&sound, position)
            })
        }
        Command::SoundBeam {
            sound,
            width,
            behind,
        } => Dispatch::of("Sound beam", Edit, move |engine| {
            engine.sound_beam(&sound, width, behind)
        }),
        Command::SoundSize { sound, size } => Dispatch::of("Sound size", Edit, move |engine| {
            engine.sound_size(&sound, size)
        }),
        Command::SoundArc { sound, degrees } => Dispatch::of("Sound arc", Edit, move |engine| {
            engine.sound_arc(&sound, degrees)
        }),
        Command::SoundAmbient { sound, ambient } => {
            Dispatch::of("Ambient or point", Edit, move |engine| {
                engine.sound_ambient(&sound, ambient)
            })
        }
        Command::SoundFacing { sound, facing } => Dispatch::of("Turn sound", Edit, move |engine| {
            engine.sound_facing(&sound, facing)
        }),

        Command::LayerMix {
            sound,
            layer,
            level_db,
            solo,
            mute,
        } => Dispatch::of("Layer mix", Edit, move |engine| {
            engine.layer_mix(&sound, &layer, level_db, solo, mute)
        }),
        Command::LayerPlace {
            sound,
            layer,
            place,
        } => Dispatch::of("Layer place", Edit, move |engine| {
            engine.layer_place(&sound, &layer, place)
        }),
        Command::LayerColor {
            sound,
            layer,
            color,
        } => Dispatch::of("Layer colour", Edit, move |engine| {
            engine.layer_color(&sound, &layer, color.as_deref())
        }),

        Command::SoundGap {
            sound,
            shortest,
            longest,
        } => Dispatch::of("Rests", Edit, move |engine| {
            engine.sound_gap(&sound, shortest, longest)
        }),
        Command::SoundBout {
            sound,
            fewest,
            most,
        } => Dispatch::of("Repeats", Edit, move |engine| {
            engine.sound_bout(&sound, fewest, most)
        }),
        Command::TakeChance {
            sound,
            take,
            chance,
        } => Dispatch::of("Take chance", Edit, move |engine| {
            engine.take_chance(&sound, &take, chance)
        }),

        Command::ListenerPosition { position } => {
            Dispatch::of("Move listener", Edit, move |engine| {
                engine.listener_position(position)
            })
        }
        Command::ListenerFacing { facing } => Dispatch::of("Turn listener", Edit, move |engine| {
            engine.listener_facing(facing)
        }),
        Command::ListenerHeadTracker { tracker } => {
            Dispatch::of("Head tracker", Listener, move |engine| {
                engine.listener_head_tracker(tracker)
            })
        }
        Command::ListenerHead { yaw_degrees } => {
            Dispatch::of("Head turn", Listener, move |engine| {
                engine.listener_head(yaw_degrees)
            })
        }
        Command::ListenerHeadCentre => Dispatch::of("Centre head", Listener, |engine| {
            engine.listener_head_centre()
        }),

        Command::OutputSelect { output } => Dispatch::of("Output", Listener, move |engine| {
            engine.output_select(output)
        }),
        Command::OutputVolume { volume } => Dispatch::of("Volume", Listener, move |engine| {
            engine.output_volume(volume)
        }),
        Command::OutputCalibration { full_scale_db_spl } => {
            Dispatch::of("Calibration", Listener, move |engine| {
                engine.output_calibration(full_scale_db_spl)
            })
        }
        Command::OutputProbe { probe } => {
            Dispatch::of("Probe", Listener, move |engine| engine.output_probe(probe))
        }
        Command::OutputListen { setup, play_on } => {
            Dispatch::of("Listening setup", Listener, move |engine| {
                engine.output_listen(setup, play_on)
            })
        }
        Command::OutputTestSpeaker { channel } => {
            Dispatch::of("Speaker test", Listener, move |engine| {
                engine.output_test_speaker(channel)
            })
        }

        Command::AuditionPreset { preset } => Dispatch::of("Audition", Listener, move |engine| {
            engine.audition_preset(preset.as_deref())
        }),
        Command::AuditionTake { sound, take } => {
            Dispatch::of("Audition take", Listener, move |engine| {
                engine.audition_take(&sound, take.as_deref())
            })
        }

        Command::LabOpenRecording { file } => {
            Dispatch::of("Lab recording", Listener, move |engine| {
                engine.lab_open_recording(&file)
            })
        }
        Command::LabGeneratorRun { seed } => Dispatch::of("Lab run", Listener, move |engine| {
            engine.run_lab_generator(seed)
        }),
        Command::LabMarkPassage { passage } => {
            Dispatch::of("Lab passage", Listener, move |engine| {
                engine.lab_mark_passage(&passage)
            })
        }
        Command::LabPlay { playing } => {
            Dispatch::of("Lab play", Listener, move |engine| engine.play_lab(playing))
        }
        Command::LabLooping { looping } => Dispatch::of("Lab loop", Listener, move |engine| {
            engine.set_lab_looping(looping);
            Ok(())
        }),
        Command::LabReplay => Dispatch::of("Lab replay", Listener, |engine| engine.replay_lab()),
        Command::LabHear { candidate } => Dispatch::of("Lab hear", Listener, move |engine| {
            engine.hear_lab_candidate(candidate);
            Ok(())
        }),
        Command::LabFaderSet { fader } => {
            Dispatch::of("Lab fader", LabEdit, move |engine| engine.lab_fader(fader))
        }
        Command::LabSettingSet { name, value } => {
            Dispatch::of("Lab setting", Listener, move |engine| {
                engine.lab_setting(&name, value)
            })
        }
        Command::LabRunFreely { run_freely } => {
            Dispatch::of("Lab run freely", Listener, move |engine| {
                engine.set_lab_run_freely(run_freely)
            })
        }
        Command::LabMatchLevels => Dispatch::of("Lab match levels", Listener, |engine| {
            engine.match_lab_levels()
        }),
        Command::LabHoldLevelMatch { hold } => {
            Dispatch::of("Lab hold level match", Listener, move |engine| {
                engine.set_lab_hold_level_match(hold);
                Ok(())
            })
        }
        Command::LabPinNote { text } => Dispatch::of("Lab note", Listener, move |engine| {
            engine.lab_pin_note(&text)
        }),
        Command::LabQuestion { question } => {
            Dispatch::of("Lab question", Listener, move |engine| {
                engine.lab_question(&question)
            })
        }
        Command::LabVerdict { verdict } => Dispatch::of("Lab verdict", Listener, move |engine| {
            engine.lab_verdict(&verdict)
        }),
        Command::LabSave => Dispatch::of("Lab save", File, |engine| engine.save_lab_session()),
        Command::LabReopen => {
            Dispatch::of("Lab reopen", File, |engine| engine.reopen_lab_session())
        }

        Command::EditUndo { document } => Dispatch {
            label: "Undo",
            kind: Travel,
            body: Box::new(move |engine| engine.edit_travel(document, Direction::Back)),
        },
        Command::EditRedo { document } => Dispatch {
            label: "Redo",
            kind: Travel,
            body: Box::new(move |engine| engine.edit_travel(document, Direction::Forward)),
        },

        #[cfg(test)]
        Command::TestPanic { sound, level_db } => Dispatch::of("Test panic", Edit, move |engine| {
            engine.test_panic(&sound, level_db)
        }),
    }
}

/// Whether `command` can run now, or why it is refused: the one place
/// that decides. `Engine::execute` asks it before the body runs, and
/// `Engine::check` asks it and stops there, so the reason a control shows
/// is the reason `execute` gives. It reads the session and changes nothing.
///
/// Every command checks what its parameters say (numbers are numbers, in
/// range; texts not empty or endless) and what the session's state allows
/// (the sound, layer or take it names exists; a voice is free; there is a
/// step to undo). A failure that only running the command can find, such as
/// a file that does not decode or a command ring that is full, is not here.
pub(super) fn can_run(engine: &Engine, command: &Command) -> Result<(), EngineError> {
    match command {
        Command::TransportPause { .. } => Ok(()),
        Command::TransportSeek { seconds } => transport::check_seek(*seconds),
        Command::TransportPlayInStep { anchor, sounds } => {
            engine.check_play_in_step(anchor, sounds)
        }

        Command::SceneKindSet { .. } => Ok(()),
        Command::ScenePlace { place } => scene::check_place(place.as_deref()),
        Command::SceneWeather { weather } => engine.check_weather(weather),
        Command::SceneWeatherSpeed { speed } => scene::check_weather_speed(*speed),
        Command::SceneAtmosphere {
            temperature_c,
            humidity_pct,
        } => engine.check_atmosphere(*temperature_c, *humidity_pct),
        Command::SceneSave { path, title } => scene::check_save(path, title),

        Command::SoundAdd { preset, position } => engine.check_add(preset, *position),
        Command::SoundDuplicate { sound, position } => engine.check_duplicate(sound, *position),
        Command::SoundIdentity {
            sound,
            name,
            color,
            group,
        } => engine.check_identity(sound, name, color.as_deref(), group.as_deref()),
        Command::SoundRemove { sound }
        | Command::SoundMute { sound, .. }
        | Command::SoundAmbient { sound, .. } => engine.check_sound(sound),

        Command::SoundLevel { sound, level_db } => engine.check_level(sound, *level_db),
        Command::SoundPosition { sound, position } => engine.check_position(sound, *position),
        Command::SoundBeam {
            sound,
            width,
            behind,
        } => engine.check_beam(sound, *width, *behind),
        Command::SoundSize { sound, size } => engine.check_size(sound, *size),
        Command::SoundArc { sound, degrees } => engine.check_arc(sound, *degrees),
        Command::SoundFacing { sound, facing } => engine.check_facing(sound, *facing),

        Command::LayerMix {
            sound,
            layer,
            level_db,
            ..
        } => engine.check_layer_mix(sound, layer, *level_db),
        Command::LayerPlace {
            sound,
            layer,
            place,
        } => engine.check_layer_place(sound, layer, *place),
        Command::LayerColor {
            sound,
            layer,
            color,
        } => engine.check_layer_color(sound, layer, color.as_deref()),

        Command::SoundGap {
            sound,
            shortest,
            longest,
        } => engine.check_gap(sound, *shortest, *longest),
        Command::SoundBout {
            sound,
            fewest,
            most,
        } => engine.check_bout(sound, *fewest, *most),
        Command::TakeChance {
            sound,
            take,
            chance,
        } => engine.check_chance(sound, take, *chance),

        Command::ListenerPosition { position } => listener::check_listener_position(*position),
        Command::ListenerFacing { facing } => listener::check_listener_facing(*facing),
        Command::ListenerHeadTracker { tracker } => listener::check_head_tracker(*tracker),
        Command::ListenerHead { yaw_degrees } => listener::check_head(*yaw_degrees),
        Command::ListenerHeadCentre => engine.check_head_centre(),

        Command::OutputSelect { output } => engine.check_output(*output),
        Command::OutputVolume { volume } => output::check_volume(*volume),
        Command::OutputCalibration { full_scale_db_spl } => {
            output::check_calibration(*full_scale_db_spl)
        }
        Command::OutputProbe { .. } => Ok(()),
        Command::OutputListen { setup, play_on } => {
            engine.check_output_listen(setup.as_ref(), play_on.as_deref())
        }
        Command::OutputTestSpeaker { channel } => engine.check_test_speaker(*channel),

        Command::AuditionPreset { preset } => engine.check_audition_preset(preset.as_deref()),
        Command::AuditionTake { sound, take } => engine.check_audition_take(sound, take.as_deref()),

        Command::LabOpenRecording { file } => lab::check_lab_open_recording(file),
        Command::LabGeneratorRun { .. } => Ok(()),
        Command::LabMarkPassage { passage } => engine.check_lab_mark_passage(passage),
        Command::LabPlay { playing } => {
            if *playing {
                engine.require_lab_playable()
            } else {
                Ok(())
            }
        }
        Command::LabLooping { .. } | Command::LabHear { .. } | Command::LabRunFreely { .. } => {
            Ok(())
        }
        Command::LabReplay | Command::LabMatchLevels => engine.require_lab_playable(),
        Command::LabFaderSet { fader } => lab::check_lab_fader(fader),
        Command::LabSettingSet { name, value } => engine.check_lab_setting(name, *value),
        Command::LabHoldLevelMatch { .. } => Ok(()),
        Command::LabPinNote { text } => lab::check_lab_note(text),
        Command::LabQuestion { question } => lab::check_lab_text("question", question),
        Command::LabVerdict { verdict } => lab::check_lab_text("verdict", verdict),
        Command::LabSave | Command::LabReopen => Ok(()),

        Command::EditUndo { document } => engine.check_travel(*document, Direction::Back),
        Command::EditRedo { document } => engine.check_travel(*document, Direction::Forward),

        #[cfg(test)]
        Command::TestPanic { sound, level_db } => engine.check_level(sound, *level_db),
    }
}
