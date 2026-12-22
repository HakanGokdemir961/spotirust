use super::*;
use windows::Win32::{
    Media::Audio::*,
    System::Com::{CoCreateInstance, CLSCTX_ALL},
};

const RATE: u32 = 48000;
#[derive(Default)]
struct Scratch {
    speed: f32,
    phase: f32,
    noise: u32,
    filtered: f32,
}
impl Scratch {
    fn sample(&mut self, target: f32, gain: f32) -> i16 {
        // Smooth abrupt reversals and mix groove noise with a swept, raspy tone.
        self.speed += (target - self.speed) * 0.003;
        let v = self.speed.abs();
        self.phase = (self.phase + self.speed * (340.0 / RATE as f32) * std::f32::consts::TAU)
            .rem_euclid(std::f32::consts::TAU);
        self.noise = self.noise.wrapping_mul(1664525).wrapping_add(1013904223);
        let white = self.noise as i32 as f32 / i32::MAX as f32;
        self.filtered += (white - self.filtered) * (0.04 + 0.1 * v);
        let rough = (self.phase + 2.4 * (self.phase * 3.).sin() + self.filtered * 1.8).sin();
        let mix = rough * 0.48 + self.filtered * 1.25 + self.phase.sin() * 0.24;
        (mix.clamp(-1., 1.) * v.min(1.).sqrt() * gain * 5200.) as i16
    }
}

pub(super) fn start(volume: u32) -> Option<mpsc::Sender<f32>> {
    if cfg!(test) || volume == 0 {
        return None;
    }
    let (tx, rx) = mpsc::channel();
    std::thread::Builder::new()
        .name("vinyl".into())
        .spawn(move || unsafe {
            if RoInitialize(RO_INIT_MULTITHREADED).is_ok() {
                let _ = render(rx, volume.min(100) as f32 / 100.);
                RoUninitialize();
            }
        })
        .ok()?;
    Some(tx)
}

fn render(rx: mpsc::Receiver<f32>, gain: f32) -> Result<()> {
    let format = WAVEFORMATEX {
        wFormatTag: WAVE_FORMAT_PCM as u16,
        nChannels: 2,
        nSamplesPerSec: RATE,
        nAvgBytesPerSec: RATE * 4,
        nBlockAlign: 4,
        wBitsPerSample: 16,
        cbSize: 0,
    };
    let mut synth = Scratch::default();
    unsafe {
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let endpoint = devices.GetDefaultAudioEndpoint(eRender, eMultimedia)?;
        let client: IAudioClient = endpoint.Activate(CLSCTX_ALL, None)?;
        client.Initialize(
            AUDCLNT_SHAREMODE_SHARED,
            AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY,
            300_000,
            0,
            &format,
            None,
        )?;
        let output: IAudioRenderClient = client.GetService()?;
        let size = client.GetBufferSize()?;
        let mut speed = 0.;
        let mut last = Instant::now();
        let mut done = false;
        client.Start()?;
        loop {
            while !done {
                match rx.try_recv() {
                    Ok(value) => {
                        speed = value;
                        last = Instant::now();
                    }
                    Err(mpsc::TryRecvError::Empty) => break,
                    Err(mpsc::TryRecvError::Disconnected) => done = true,
                }
            }
            // A quick flick can end while the device is opening. Still render
            // its attack before fading out instead of dropping it entirely.
            if last.elapsed() > Duration::from_millis(if done { 20 } else { 42 }) {
                speed = 0.;
            }
            let frames = size.saturating_sub(client.GetCurrentPadding()?);
            if frames > 0 {
                let data = output.GetBuffer(frames)?;
                // The shared-mode client supplies interleaved stereo PCM until ReleaseBuffer.
                for frame in
                    std::slice::from_raw_parts_mut(data.cast::<[i16; 2]>(), frames as usize)
                {
                    *frame = [synth.sample(speed, gain); 2];
                }
                output.ReleaseBuffer(frames, 0)?;
                if done && speed == 0. && synth.speed.abs() < 0.001 {
                    break;
                }
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        std::thread::sleep(Duration::from_millis(30));
        client.Stop()?;
    }
    Ok(())
}

#[test]
fn scratch_fades_at_rest_and_reverses() {
    let mut synth = Scratch::default();
    assert_eq!(synth.sample(0., 1.), 0);
    for speed in [1., -2.] {
        let peak = (0..3000)
            .map(|_| synth.sample(speed, 1.).abs())
            .max()
            .unwrap();
        assert!((1000..=5200).contains(&peak));
        assert_eq!(synth.speed.signum(), speed.signum());
    }
    for _ in 0..4000 {
        synth.sample(0., 1.);
    }
    assert!(synth.sample(0., 1.).abs() < 30);
    assert_eq!(synth.sample(1., 0.), 0);
}
