//! Windows playback through WASAPI shared mode, polled like the ALSA sink:
//! nonblocking writes into a 100 ms endpoint buffer, the queued frames as
//! the delay, Stop/Start as a pause that keeps the queue, Stop/Reset as a
//! clear. The audio engine converts the stream's 16-bit PCM rate and
//! channel count to the endpoint's mix format.
use windows::core::{Error, HSTRING};
use windows::Win32::Media::Audio::{
    eConsole, eRender, IAudioClient, IAudioRenderClient, IMMDeviceEnumerator, MMDeviceEnumerator,
    AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM,
    AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, WAVEFORMATEX, WAVE_FORMAT_PCM,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_MULTITHREADED,
};

/// The requested endpoint buffer, in 100 ns units (100 ms, as with ALSA).
const BUFFER_DURATION: i64 = 1_000_000;

fn text(error: Error) -> String {
    format!("WASAPI: {error}")
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum State {
    /// Opened or cleared: the stream starts with its first accepted write.
    Prepared,
    Running,
    /// Stopped with the queued frames kept.
    Paused,
}

/// Balances this thread's COM initialization; dropped after the interfaces.
struct Com;
impl Drop for Com {
    fn drop(&mut self) {
        // SAFETY: paired with the successful CoInitializeEx in `Sink::open`
        // on this same (worker) thread, after every interface is released.
        unsafe { CoUninitialize() }
    }
}

pub(super) struct Sink {
    buffer_frames: usize,
    block: usize,
    state: State,
    // Field order is drop order: the interfaces go before COM is released.
    render: IAudioRenderClient,
    client: IAudioClient,
    _com: Com,
}

impl Sink {
    /// `device` is `default` (the default console render endpoint) or a
    /// WASAPI endpoint ID string.
    pub(super) fn open(device: &str, channels: u16, rate: u32) -> Result<Self, String> {
        // SAFETY: COM is initialized for this worker thread before any COM
        // call and released by `Com` after the interfaces; every pointer
        // passed below outlives its call.
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED)
                .ok()
                .map_err(text)?;
            let com = Com;
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).map_err(text)?;
            let endpoint = if device == "default" {
                enumerator.GetDefaultAudioEndpoint(eRender, eConsole)
            } else {
                enumerator.GetDevice(&HSTRING::from(device))
            }
            .map_err(text)?;
            let client: IAudioClient = endpoint.Activate(CLSCTX_ALL, None).map_err(text)?;
            let block = usize::from(channels) * 2;
            let format = WAVEFORMATEX {
                wFormatTag: WAVE_FORMAT_PCM as u16,
                nChannels: channels,
                nSamplesPerSec: rate,
                nAvgBytesPerSec: rate * block as u32,
                nBlockAlign: block as u16,
                wBitsPerSample: 16,
                cbSize: 0,
            };
            client
                .Initialize(
                    AUDCLNT_SHAREMODE_SHARED,
                    AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY,
                    BUFFER_DURATION,
                    0,
                    &format,
                    None,
                )
                .map_err(text)?;
            let buffer_frames = client.GetBufferSize().map_err(text)? as usize;
            let render: IAudioRenderClient = client.GetService().map_err(text)?;
            Ok(Self {
                buffer_frames,
                block,
                state: State::Prepared,
                render,
                client,
                _com: com,
            })
        }
    }
    fn queued(&self) -> Result<usize, String> {
        // SAFETY: an initialized client owned by this worker thread.
        unsafe { self.client.GetCurrentPadding() }
            .map(|frames| frames as usize)
            .map_err(text)
    }
}

impl super::checkpoint::DeviceQueue for Sink {
    fn clear(&mut self) -> Result<(), String> {
        // SAFETY: an initialized client owned by this worker thread; Reset
        // requires the stream stopped.
        unsafe {
            self.client.Stop().map_err(text)?;
            self.client.Reset().map_err(text)?;
        }
        self.state = State::Prepared;
        Ok(())
    }
    fn delay(&self) -> Result<usize, String> {
        self.queued()
    }
    fn pause(&mut self, paused: bool) -> Result<(), String> {
        // SAFETY: an initialized client owned by this worker thread. Stop
        // keeps the queued frames, so Start resumes exactly where it paused.
        match (self.state, paused) {
            (State::Running, true) => {
                unsafe { self.client.Stop() }.map_err(text)?;
                self.state = State::Paused;
            }
            (State::Paused, false) => {
                unsafe { self.client.Start() }.map_err(text)?;
                self.state = State::Running;
            }
            _ => {}
        }
        Ok(())
    }
    fn capacity(&self) -> usize {
        self.buffer_frames
    }
}

impl super::Device for Sink {
    fn write(&mut self, pcm: &[i16], channels: usize) -> Result<usize, String> {
        if self.state == State::Paused {
            return Ok(0);
        }
        debug_assert_eq!(channels * 2, self.block);
        let free = self.buffer_frames.saturating_sub(self.queued()?);
        let frames = (pcm.len() / channels).min(free);
        if frames == 0 {
            return Ok(0);
        }
        // SAFETY: GetBuffer returns room for `frames` whole blocks of
        // `block` bytes; exactly that many interleaved native-endian S16
        // bytes are copied before ReleaseBuffer hands them to the engine.
        unsafe {
            let data = self.render.GetBuffer(frames as u32).map_err(text)?;
            std::ptr::copy_nonoverlapping(pcm.as_ptr().cast::<u8>(), data, frames * self.block);
            self.render.ReleaseBuffer(frames as u32, 0).map_err(text)?;
            if self.state == State::Prepared {
                self.client.Start().map_err(text)?;
                self.state = State::Running;
            }
        }
        Ok(frames)
    }
}

impl Drop for Sink {
    fn drop(&mut self) {
        // SAFETY: an initialized client owned by this worker thread.
        let _ = unsafe { self.client.Stop() };
    }
}
