use std::{sync::mpsc, thread, time::Duration};
use windows::{
    core::Result,
    Media::Control::{
        GlobalSystemMediaTransportControlsSessionManager as Manager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus as Playback,
    },
    Win32::{
        Media::Audio::{eMultimedia, eRender, Endpoints::IAudioEndpointVolume,
            IMMDeviceEnumerator, MMDeviceEnumerator},
        System::{
            Com::{CoCreateInstance, CLSCTX_ALL},
            WinRT::{RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED},
        },
    },
};

#[derive(Clone, Default)]
pub struct Track {
    pub title: String,
    pub artist: String,
    pub playing: bool,
}

#[derive(Default)]
pub struct Snapshot {
    pub track: Option<Track>,
    pub volume: Option<f32>,
    pub battery: Option<u8>,
}

pub enum Action { Poll, Toggle, Volume(f32) }

pub struct Status {
    tx: mpsc::Sender<Action>,
    rx: mpsc::Receiver<Snapshot>,
    pub current: Snapshot,
}

fn media(manager: &Manager, toggle: bool) -> Result<Track> {
    let session = manager.GetCurrentSession()?;
    if toggle { session.TryTogglePlayPauseAsync()?.get()?; }
    let props = session.TryGetMediaPropertiesAsync()?.get()?;
    Ok(Track {
        title: props.Title()?.to_string_lossy(),
        artist: props.Artist()?.to_string_lossy(),
        playing: session.GetPlaybackInfo()?.PlaybackStatus()? == Playback::Playing,
    })
}

fn volume(set: Option<f32>) -> Result<f32> {
    unsafe {
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let endpoint: IAudioEndpointVolume = devices.GetDefaultAudioEndpoint(eRender, eMultimedia)?
            .Activate(CLSCTX_ALL, None)?;
        if let Some(level) = set {
            endpoint.SetMasterVolumeLevelScalar(level.clamp(0., 1.), std::ptr::null())?;
        }
        endpoint.GetMasterVolumeLevelScalar()
    }
}

fn battery() -> Option<u8> {
    use windows_sys::Win32::System::Power::{SYSTEM_POWER_STATUS, GetSystemPowerStatus};
    let mut state: SYSTEM_POWER_STATUS = unsafe { std::mem::zeroed() };
    if unsafe { GetSystemPowerStatus(&mut state) } == 0 { return None; }
    (state.BatteryLifePercent <= 100 && state.BatteryFlag & 128 == 0).then_some(state.BatteryLifePercent)
}

impl Default for Status {
    fn default() -> Self {
        let (tx, commands) = mpsc::channel();
        let (updates, rx) = mpsc::channel();
        // Keep COM objects and blocking Windows media queries off the paint thread.
        thread::spawn(move || {
            if unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.is_err() { return; }
            {
                let manager = Manager::RequestAsync().and_then(|op| op.get()).ok();
                let mut action = Action::Poll;
                let mut track = None;
                loop {
                    let level = if let Action::Volume(value) = action { Some(value) } else { None };
                    // A slider drag can generate many updates. Skip metadata queries
                    // while dragging so endpoint changes don't wait on a player.
                    if level.is_none() {
                        track = manager.as_ref().and_then(|m| media(m, matches!(action, Action::Toggle)).ok())
                            .filter(|t| !t.title.is_empty());
                    }
                    let snapshot = Snapshot {
                        volume: volume(level).ok(),
                        battery: battery(),
                        track: track.clone(),
                    };
                    if updates.send(snapshot).is_err() { break; }
                    action = match commands.recv_timeout(Duration::from_millis(850)) {
                        Ok(cmd) => cmd,
                        Err(mpsc::RecvTimeoutError::Timeout) => Action::Poll,
                        Err(_) => break,
                    };
                }
            }
            unsafe { RoUninitialize(); }
        });
        Self { tx, rx, current: Snapshot::default() }
    }
}

impl Status {
    pub fn refresh(&mut self) {
        for snapshot in self.rx.try_iter() { self.current = snapshot; }
    }

    pub fn send(&self, cmd: Action) { let _ = self.tx.send(cmd); }
}
