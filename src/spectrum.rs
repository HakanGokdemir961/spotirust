//! Process-only WASAPI loopback. Only band levels leave the audio thread.
use crate::{fail, Result, RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED};
use std::{
    mem::{size_of, ManuallyDrop},
    sync::mpsc,
    time::{Duration, Instant},
};
use windows::Win32::{
    Media::Audio::*,
    System::{
        Com::{StructuredStorage::*, BLOB},
        Variant::VT_BLOB,
    },
};
use windows_core::{implement, Interface, Ref, HRESULT};
use windows_sys::Win32::{
    Foundation::{CloseHandle, INVALID_HANDLE_VALUE},
    System::Diagnostics::ToolHelp::*,
};

const RATE: u32 = 44100;
const N: usize = 4096;
pub const BANDS: usize = 30;
pub type Levels = [f32; BANDS];

#[derive(Default)]
pub struct Meter {
    source: Option<bool>,
    frames: Option<mpsc::Receiver<Levels>>,
    pub levels: Levels,
    last: Option<Instant>,
}
impl Meter {
    pub fn update(&mut self, active: bool, solo: bool) {
        if !active {
            *self = Self::default();
            return;
        }
        if self.source != Some(solo) {
            let (tx, rx) = mpsc::sync_channel(2);
            *self = Self {
                source: Some(solo),
                frames: Some(rx),
                ..Self::default()
            };
            std::thread::spawn(move || {
                if unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.is_err() {
                    return;
                }
                loop {
                    let pid = if solo {
                        Some(std::process::id())
                    } else {
                        root_pid("spotify.exe")
                    };
                    if let Some(pid) = pid {
                        if capture(pid, &tx).is_ok() {
                            break;
                        }
                    }
                    if tx.try_send([0.; BANDS]).is_err() {
                        break;
                    }
                    std::thread::sleep(Duration::from_secs(2));
                }
                unsafe {
                    RoUninitialize();
                }
            });
        }
        if let Some(rx) = &self.frames {
            for levels in rx.try_iter() {
                self.levels = levels;
                self.last = Some(Instant::now());
            }
        }
        if self
            .last
            .is_some_and(|t| t.elapsed() > Duration::from_millis(180))
        {
            self.levels = [0.; BANDS];
        }
    }
}

// Spotify runs multiple processes. Select the root so its renderers are included.
fn root_pid(name: &str) -> Option<u32> {
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot == INVALID_HANDLE_VALUE {
            return None;
        }
        let mut entry = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut found = Vec::new();
        let mut ok = Process32FirstW(snapshot, &mut entry);
        while ok != 0 {
            let len = entry
                .szExeFile
                .iter()
                .position(|v| *v == 0)
                .unwrap_or(entry.szExeFile.len());
            if String::from_utf16_lossy(&entry.szExeFile[..len]).eq_ignore_ascii_case(name) {
                found.push((entry.th32ProcessID, entry.th32ParentProcessID));
            }
            ok = Process32NextW(snapshot, &mut entry);
        }
        CloseHandle(snapshot);
        found
            .iter()
            .find(|(_, parent)| !found.iter().any(|(pid, _)| pid == parent))
            .map(|(pid, _)| *pid)
    }
}

#[implement(IActivateAudioInterfaceCompletionHandler)]
struct Ready(mpsc::Sender<()>);
impl IActivateAudioInterfaceCompletionHandler_Impl for Ready_Impl {
    fn ActivateCompleted(&self, _: Ref<IActivateAudioInterfaceAsyncOperation>) -> Result<()> {
        let _ = self.0.send(());
        Ok(())
    }
}
fn activate(pid: u32) -> Result<IAudioClient> {
    let mut params = AUDIOCLIENT_ACTIVATION_PARAMS {
        ActivationType: AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
        Anonymous: AUDIOCLIENT_ACTIVATION_PARAMS_0 {
            ProcessLoopbackParams: AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS {
                TargetProcessId: pid,
                ProcessLoopbackMode: PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE,
            },
        },
    };
    // The variant borrows the parameters for activation and does not own the blob.
    let prop = ManuallyDrop::new(PROPVARIANT {
        Anonymous: PROPVARIANT_0 {
            Anonymous: ManuallyDrop::new(PROPVARIANT_0_0 {
                vt: VT_BLOB,
                Anonymous: PROPVARIANT_0_0_0 {
                    blob: BLOB {
                        cbSize: size_of::<AUDIOCLIENT_ACTIVATION_PARAMS>() as u32,
                        pBlobData: std::ptr::addr_of_mut!(params).cast(),
                    },
                },
                ..Default::default()
            }),
        },
    });
    let (tx, rx) = mpsc::channel();
    let ready: IActivateAudioInterfaceCompletionHandler = Ready(tx).into();
    unsafe {
        let op = ActivateAudioInterfaceAsync(
            VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK,
            &IAudioClient::IID,
            Some(&*prop),
            &ready,
        )?;
        rx.recv_timeout(Duration::from_secs(4))
            .map_err(|_| fail("Ses aygıtı yanıt vermedi."))?;
        let mut status = HRESULT::default();
        let mut object = None;
        op.GetActivateResult(&mut status, &mut object)?;
        status.ok()?;
        object.ok_or_else(|| fail("Ses aygıtı bulunamadı."))?.cast()
    }
}

fn capture(pid: u32, tx: &mpsc::SyncSender<Levels>) -> Result<()> {
    let client = activate(pid)?;
    let format = WAVEFORMATEX {
        wFormatTag: WAVE_FORMAT_PCM as u16,
        nChannels: 2,
        nSamplesPerSec: RATE,
        nAvgBytesPerSec: RATE * 4,
        nBlockAlign: 4,
        wBitsPerSample: 16,
        cbSize: 0,
    };
    let mut analyzer = Analyzer::new();
    unsafe {
        client.Initialize(
            AUDCLNT_SHAREMODE_SHARED,
            AUDCLNT_STREAMFLAGS_LOOPBACK,
            1_000_000,
            0,
            &format,
            None,
        )?;
        let input: IAudioCaptureClient = client.GetService()?;
        client.Start()?;
        let mut last = Instant::now();
        let mut samples = 0;
        loop {
            std::thread::sleep(Duration::from_millis(10));
            while input.GetNextPacketSize()? != 0 {
                let mut ptr = std::ptr::null_mut();
                let (mut frames, mut flags) = (0, 0);
                input.GetBuffer(&mut ptr, &mut frames, &mut flags, None, None)?;
                if frames == 0 {
                    break;
                }
                if ptr.is_null() || flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 {
                    for _ in 0..frames {
                        analyzer.push([0, 0]);
                    }
                } else {
                    // The requested PCM format is interleaved stereo, 16 bits per channel.
                    for frame in std::slice::from_raw_parts(ptr.cast::<[i16; 2]>(), frames as usize)
                    {
                        analyzer.push(*frame);
                    }
                }
                input.ReleaseBuffer(frames)?;
                samples += frames;
            }
            if last.elapsed() >= Duration::from_millis(32) {
                let levels = if samples > 0 {
                    analyzer.measure()
                } else {
                    analyzer.reset()
                };
                if let Err(mpsc::TrySendError::Disconnected(_)) = tx.try_send(levels) {
                    break;
                }
                last = Instant::now();
                samples = 0;
            }
        }
        client.Stop()
    }
}

struct Analyzer {
    ring: Vec<[i16; 2]>,
    cursor: usize,
    window: Vec<f32>,
    roots: Vec<(f32, f32)>,
    bins: Vec<(f32, f32)>,
    levels: Levels,
}
impl Analyzer {
    fn new() -> Self {
        let step = std::f32::consts::TAU / N as f32;
        Self {
            ring: vec![[0, 0]; N],
            cursor: 0,
            window: (0..N)
                .map(|i| (0.5 - 0.5 * (step * i as f32).cos()) / 32768.)
                .collect(),
            roots: (0..N / 2).map(|i| (-step * i as f32).sin_cos()).collect(),
            bins: vec![(0., 0.); N],
            levels: [0.; BANDS],
        }
    }
    fn push(&mut self, frame: [i16; 2]) {
        self.ring[self.cursor] = frame;
        self.cursor = (self.cursor + 1) % N;
    }
    fn reset(&mut self) -> Levels {
        self.ring.fill([0, 0]);
        self.levels = [0.; BANDS];
        self.levels
    }
    fn measure(&mut self) -> Levels {
        // Pack left and right into one complex FFT. Summing mirrored bin powers
        // preserves stereo energy even when the two channels are out of phase.
        for i in 0..N {
            let [l, r] = self.ring[(self.cursor + i) % N];
            let w = self.window[i];
            self.bins[i.reverse_bits() >> (usize::BITS - N.ilog2())] = (l as f32 * w, r as f32 * w);
        }
        let mut size = 2;
        while size <= N {
            for chunk in self.bins.chunks_exact_mut(size) {
                let (a, b) = chunk.split_at_mut(size / 2);
                for j in 0..size / 2 {
                    let (sin, cos) = self.roots[j * (N / size)];
                    let (u, v) = a[j];
                    let (x, y) = b[j];
                    let (re, im) = (x * cos - y * sin, x * sin + y * cos);
                    a[j] = (u + re, v + im);
                    b[j] = (u - re, v - im);
                }
            }
            size *= 2;
        }
        const EDGES: [usize; BANDS + 1] = [
            30, 45, 60, 75, 95, 120, 150, 190, 235, 290, 360, 450, 550, 680, 840, 1040, 1280, 1570,
            1930, 2370, 2910, 3570, 4380, 5370, 6580, 8070, 9900, 12100, 14800, 18000, 21000,
        ];
        for (level, range) in self.levels.iter_mut().zip(EDGES.windows(2)) {
            let bin = |hz: usize| (hz * N).div_ceil(RATE as usize);
            let mut power = 0.;
            for k in bin(range[0])..bin(range[1]) {
                for (r, i) in [self.bins[k], self.bins[N - k]] {
                    power += r * r + i * i;
                }
            }
            let db = 10. * (power / (N * N) as f32 + 1e-12).log10();
            let target = ((db + 76.) / 62.).clamp(0., 1.);
            *level = target.max(*level - 0.09);
        }
        self.levels
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stereo_tones_and_silence() {
        for (hz, expected) in [(68., 2), (1150., 15), (11000., 26)] {
            let mut a = Analyzer::new();
            for i in 0..N {
                let v =
                    (15000. * (std::f32::consts::TAU * hz * i as f32 / RATE as f32).sin()) as i16;
                a.push([v, -v]);
            }
            let levels = a.measure();
            assert!(levels[expected] > 0.8);
            assert!(levels[(expected + 12) % BANDS] < 0.1);
            for _ in 0..N {
                a.push([0, 0]);
            }
            for _ in 0..12 {
                a.measure();
            }
            assert_eq!(a.levels, [0.; BANDS]);
        }
    }
    #[test]
    #[ignore = "Requires a running Spotirust instance playing through Soloist"]
    fn live_soloist_levels() {
        let pid = root_pid("spotirust.exe").unwrap();
        let (tx, rx) = mpsc::sync_channel(2);
        let worker = std::thread::spawn(move || {
            unsafe {
                RoInitialize(RO_INIT_MULTITHREADED).unwrap();
            }
            let result = capture(pid, &tx);
            unsafe {
                RoUninitialize();
            }
            result.unwrap();
        });
        let mut changes = 0;
        let mut last = [0.; BANDS];
        let mut active = 0;
        for _ in 0..50 {
            let frame = rx.recv_timeout(Duration::from_secs(5)).unwrap();
            if frame != last {
                changes += 1;
            }
            active = active.max(frame.iter().filter(|v| **v > 0.05).count());
            last = frame;
        }
        drop(rx);
        worker.join().unwrap();
        eprintln!("Changing frames: {changes}/50, peak active bands: {active}/{BANDS}");
        assert!(changes > 1);
    }
    #[test]
    #[ignore = "Requires Windows process loopback"]
    fn loopback_smoke() {
        unsafe {
            RoInitialize(RO_INIT_MULTITHREADED).unwrap();
        }
        let (tx, rx) = mpsc::sync_channel(2);
        drop(rx);
        let result = capture(std::process::id(), &tx);
        unsafe {
            RoUninitialize();
        }
        result.unwrap();
    }
}
