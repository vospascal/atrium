//! `atrium-cli play`'s command line.

pub(super) const USAGE: &str = "\
usage: atrium-cli play [scene.yaml] [options]

Play a scene on the default sound device until interrupted (Ctrl+C). The scene
is scenes/default.yaml when none is named. The options may come before or after it.

  --headphones            hear the scene binaurally on two channels, whatever speakers it names
  --head-tracking[=<t>]   turn the listener with your head: `--head-tracking` listens for any
                          tracker that sends OpenTrack UDP to port 4242; `=sony` and `=airpods`
                          also start that headphone's bridge (macOS)
  --full-scale <dB SPL>   how loud this device plays full scale where you sit, with the
                          computer's volume at its top (about 80 for a laptop's speakers, 100
                          for headphones): the scene is raised so each sound is heard at its
                          real level, and held under full scale where the device cannot play it
  --receiver <name>       play on a receiver on the network instead of this device
                          (`atrium-cli receivers` lists them; part of the name is enough): an
                          AirPlay music input in stereo, an Apple TV in the scene's own speaker
                          layout (5.1, quad as 4.0, stereo) as Dolby Digital, once paired with
                          `atrium-cli pair`. Its own volume is left where it is
  --ui                    a terminal dashboard of the output's channels and sources
  --profile <mode>        time the audio render's spans: fmt (in the terminal), perfetto
                          (trace.pftrace) or flame (tracing.folded); needs a build with
                          `--features profiler`
  --control <port>        let a program drive this session over JSON lines on 127.0.0.1:<port>
                          (0 picks a free port; it is printed). `atrium-cli send` is a client
  --control-read-root <dir>   files a control request may read: this folder (default: the repository)
  --control-write-root <dir>  files a control request may write: this folder (default: target/)
";

/// What the command line asked for.
#[derive(Debug, PartialEq)]
pub(super) struct Arguments {
    pub(super) scene: String,
    pub(super) headphones: bool,
    pub(super) head_tracker: Option<atrium_session::HeadTracker>,
    pub(super) full_scale_db_spl: Option<f32>,
    pub(super) receiver: Option<String>,
    pub(super) dashboard: bool,
    pub(super) profile: Option<String>,
    pub(super) control: Option<Control>,
}

/// `--control` and the folders its requests are held to.
#[derive(Debug, PartialEq)]
pub(super) struct Control {
    pub(super) port: u16,
    pub(super) read_root: Option<String>,
    pub(super) write_root: Option<String>,
}

/// The scene played when none is named.
const DEFAULT_SCENE: &str = "scenes/default.yaml";

pub(super) fn parse(arguments: &[String]) -> Result<Arguments, String> {
    let mut scene = None;
    let mut headphones = false;
    let mut head_tracker = None;
    let mut full_scale_db_spl = None;
    let mut receiver = None;
    let mut dashboard = false;
    let mut profile = None;
    let mut port = None;
    let mut read_root = None;
    let mut write_root = None;

    let mut remaining = arguments.iter();
    while let Some(argument) = remaining.next() {
        let (flag, attached) = match argument.split_once('=') {
            Some((flag, value)) if argument.starts_with("--") => (flag, Some(value.to_owned())),
            _ => (argument.as_str(), None),
        };
        // A flag's value: attached with `=`, or the next word.
        let mut value = |flag: &str| {
            attached
                .clone()
                .or_else(|| remaining.next().cloned())
                .ok_or_else(|| format!("{flag} needs a value"))
        };
        match flag {
            "--headphones" => headphones = true,
            "--ui" => dashboard = true,
            "--head-tracking" => {
                head_tracker = Some(match attached.as_deref() {
                    None => atrium_session::HeadTracker::External,
                    Some("sony") => atrium_session::HeadTracker::Sony,
                    Some("airpods") => atrium_session::HeadTracker::AirPods,
                    Some(other) => {
                        return Err(format!(
                            "unknown head tracker in `--head-tracking={other}`: use \
                             --head-tracking, --head-tracking=sony or --head-tracking=airpods"
                        ))
                    }
                });
            }
            "--full-scale" => {
                let text = value("--full-scale")?;
                full_scale_db_spl = Some(text.parse::<f32>().map_err(|_| {
                    format!("--full-scale takes a level in dB SPL, such as 80, not `{text}`")
                })?);
            }
            "--receiver" => receiver = Some(value("--receiver")?),
            "--profile" => profile = Some(value("--profile")?),
            "--control" => {
                let text = value("--control")?;
                port =
                    Some(text.parse::<u16>().map_err(|_| {
                        format!("--control takes a port, 0 to 65535, not `{text}`")
                    })?);
            }
            "--control-read-root" => read_root = Some(value("--control-read-root")?),
            "--control-write-root" => write_root = Some(value("--control-write-root")?),
            other if other.starts_with('-') => return Err(format!("`{other}` is not an option")),
            _ => {
                if scene.replace(argument.clone()).is_some() {
                    return Err(format!("one scene only, and `{argument}` is a second"));
                }
            }
        }
    }
    if port.is_none() && (read_root.is_some() || write_root.is_some()) {
        return Err("--control-read-root and --control-write-root need --control <port>".into());
    }
    Ok(Arguments {
        scene: scene.unwrap_or_else(|| DEFAULT_SCENE.to_owned()),
        headphones,
        head_tracker,
        full_scale_db_spl,
        receiver,
        dashboard,
        profile,
        control: port.map(|port| Control {
            port,
            read_root,
            write_root,
        }),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use atrium_session::HeadTracker;

    fn read(words: &[&str]) -> Result<Arguments, String> {
        parse(
            &words
                .iter()
                .map(|word| (*word).to_owned())
                .collect::<Vec<_>>(),
        )
    }

    /// Every option the engine binary had, in either order with the scene:
    /// the old documentation put them before it and after it.
    #[test]
    fn the_options_come_before_or_after_the_scene() {
        let flags_first =
            read(&["--head-tracking=sony", "--headphones", "scenes/frog.yaml"]).expect("reads");
        let scene_first =
            read(&["scenes/frog.yaml", "--headphones", "--head-tracking=sony"]).expect("reads");
        assert_eq!(flags_first, scene_first);
        assert_eq!(flags_first.scene, "scenes/frog.yaml");
        assert!(flags_first.headphones);
        assert_eq!(flags_first.head_tracker, Some(HeadTracker::Sony));

        let defaults = read(&[]).expect("reads");
        assert_eq!(defaults.scene, "scenes/default.yaml");
        assert_eq!(
            (
                defaults.headphones,
                defaults.dashboard,
                defaults.head_tracker
            ),
            (false, false, None)
        );
        assert_eq!(
            read(&["--head-tracking"]).expect("reads").head_tracker,
            Some(HeadTracker::External)
        );
        assert_eq!(
            read(&["--head-tracking=airpods"])
                .expect("reads")
                .head_tracker,
            Some(HeadTracker::AirPods)
        );
        assert!(read(&["--head-tracking=apple"]).is_err());
        assert!(read(&["--ui"]).expect("reads").dashboard);
        assert_eq!(defaults.full_scale_db_spl, None);
        assert_eq!(
            read(&["--full-scale", "80"])
                .expect("reads")
                .full_scale_db_spl,
            Some(80.0)
        );
        assert!(read(&["--full-scale=loud"]).is_err());
        let to_denon = read(&["--receiver", "denon"]).expect("reads");
        assert_eq!(to_denon.receiver.as_deref(), Some("denon"));
        assert_eq!(defaults.receiver, None);
    }

    #[test]
    fn a_value_is_attached_or_the_next_word() {
        let spaced = read(&["--profile", "flame", "scenes/frog.yaml"]).expect("reads");
        let attached = read(&["--profile=flame", "scenes/frog.yaml"]).expect("reads");
        assert_eq!(spaced, attached);
        assert_eq!(spaced.profile.as_deref(), Some("flame"));
        assert_eq!(
            spaced.scene, "scenes/frog.yaml",
            "the value is not the scene"
        );
        let control = read(&["--control", "0", "--control-write-root=/tmp/x"]).expect("reads");
        assert_eq!(
            control.control,
            Some(Control {
                port: 0,
                read_root: None,
                write_root: Some("/tmp/x".into())
            })
        );
        assert!(read(&["--control", "http"]).is_err());
        assert!(read(&["--control"]).is_err());
        assert!(
            read(&["--control-write-root", "/tmp"]).is_err(),
            "roots without a channel"
        );
        assert!(read(&["--nope"]).is_err());
        assert!(read(&["a.yaml", "b.yaml"]).is_err());
    }
}
