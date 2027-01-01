#[cfg(target_os = "linux")]
use libpulse_binding::callbacks::ListResult;
#[cfg(target_os = "linux")]
use libpulse_binding::context::subscribe::{Facility, InterestMaskSet};
#[cfg(target_os = "linux")]
use libpulse_binding::context::{Context, FlagSet, State};
#[cfg(target_os = "linux")]
use libpulse_binding::mainloop::threaded::Mainloop;
#[cfg(target_os = "linux")]
use libpulse_binding::sample::{Format, Spec};
#[cfg(target_os = "linux")]
use libpulse_binding::stream::Direction;
#[cfg(target_os = "linux")]
use libpulse_binding::volume::Volume;
#[cfg(target_os = "linux")]
use libpulse_simple_binding::Simple;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

const MIX_RATE: u32 = 44_100;
#[cfg(target_os = "linux")]
const CHUNK_FRAMES: usize = 256;
const MAX_VOICES: usize = 8;

struct ActiveVoice {
    pcm: Arc<Vec<i16>>,
    pos: usize,
    gain: f32,
}

struct MixState {
    voices: Vec<ActiveVoice>,
    stopping: bool,
}

pub struct SoundEngine {
    samples: HashMap<&'static str, Arc<Vec<i16>>>,
    enabled: AtomicBool,
    volume_bits: AtomicU32,
    last_played: Mutex<HashMap<&'static str, Instant>>,
    mix: Arc<(Mutex<MixState>, Condvar)>,
}

impl SoundEngine {
    pub fn new(on_volume_change: impl Fn(f64) + Send + Sync + 'static) -> Arc<Self> {
        let mut samples = HashMap::new();
        let files: [(&'static str, &'static [u8]); 11] = [
            ("tap", include_bytes!("../../../assets/Sounds/tap.wav")),
            ("tap2", include_bytes!("../../../assets/Sounds/tap2.wav")),
            ("roll", include_bytes!("../../../assets/Sounds/roll.wav")),
            ("purr", include_bytes!("../../../assets/Sounds/purr.wav")),
            ("fall", include_bytes!("../../../assets/Sounds/fall.wav")),
            ("voice-cat", include_bytes!("../../../assets/Sounds/voice-cat.wav")),
            ("voice-fox", include_bytes!("../../../assets/Sounds/voice-fox.wav")),
            ("voice-bunny", include_bytes!("../../../assets/Sounds/voice-bunny.wav")),
            ("voice-bear", include_bytes!("../../../assets/Sounds/voice-bear.wav")),
            ("voice-dog", include_bytes!("../../../assets/Sounds/voice-dog.wav")),
            ("voice-picture", include_bytes!("../../../assets/Sounds/voice-picture.wav")),
        ];
        for (name, bytes) in files {
            if let Some(pcm) = parse_wav_44k_mono(bytes) {
                samples.insert(name, Arc::new(pcm));
            }
        }

        let mix = Arc::new((
            Mutex::new(MixState {
                voices: Vec::new(),
                stopping: false,
            }),
            Condvar::new(),
        ));

        let mix_clone = mix.clone();
        std::thread::Builder::new()
            .name("cat-audio-mixer".into())
            .spawn(move || audio_worker_loop(mix_clone))
            .ok();

        let cb = Arc::new(on_volume_change);
        std::thread::Builder::new()
            .name("cat-vol-watcher".into())
            .spawn(move || volume_watcher_loop(cb))
            .ok();

        Arc::new(Self {
            samples,
            enabled: AtomicBool::new(true),
            volume_bits: AtomicU32::new(0.5f32.to_bits()),
            last_played: Mutex::new(HashMap::new()),
            mix,
        })
    }

    pub fn set_enabled(&self, enabled: bool) {
        self.enabled.store(enabled, Ordering::Relaxed);
    }

    pub fn set_volume(&self, vol: f64) {
        let v = (vol as f32).clamp(0.0, 1.0);
        self.volume_bits.store(v.to_bits(), Ordering::Relaxed);
    }

    pub fn play_cue(&self, act_id: i32, animal_id: i32) {
        let name = match act_id {
            7 | 9 => "tap",
            8 => "tap2",
            15 => "roll",
            12 => "purr",
            11 => "fall",
            14 => match animal_id {
                1 | 6 => "voice-fox",
                2 | 8 => "voice-bunny",
                3 => "voice-bear",
                4 => "voice-dog",
                5 => "voice-picture",
                7 => return,
                _ => "voice-cat",
            },
            _ => return,
        };
        self.play_named(name);
    }

    fn play_named(&self, name: &'static str) {
        if !self.enabled.load(Ordering::Relaxed) {
            return;
        }
        let vol = f32::from_bits(self.volume_bits.load(Ordering::Relaxed));
        if vol <= 0.005 {
            return;
        }
        let Some(pcm) = self.samples.get(name).cloned() else {
            return;
        };

        let now = Instant::now();
        let min_gap = if name.starts_with("tap") {
            Duration::from_millis(40)
        } else {
            Duration::from_millis(350)
        };
        if let Ok(mut lp) = self.last_played.lock() {
            if let Some(prev) = lp.get(name) {
                if now.duration_since(*prev) < min_gap {
                    return;
                }
            }
            lp.insert(name, now);
        }

        let (lock, cv) = &*self.mix;
        if let Ok(mut st) = lock.lock() {
            if st.voices.len() >= MAX_VOICES {
                st.voices.remove(0);
            }
            st.voices.push(ActiveVoice {
                pcm,
                pos: 0,
                gain: vol,
            });
            cv.notify_one();
        }
    }
}

impl Drop for SoundEngine {
    fn drop(&mut self) {
        let (lock, cv) = &*self.mix;
        if let Ok(mut st) = lock.lock() {
            st.stopping = true;
            cv.notify_all();
        }
    }
}

fn parse_wav_44k_mono(data: &[u8]) -> Option<Vec<i16>> {
    if data.len() < 44 || &data[0..4] != b"RIFF" || &data[8..12] != b"WAVE" {
        return None;
    }
    let u16_at = |o: usize| u16::from_le_bytes([data[o], data[o + 1]]);
    let u32_at = |o: usize| u32::from_le_bytes([data[o], data[o + 1], data[o + 2], data[o + 3]]);

    let mut pos = 12usize;
    let mut audio_fmt = 0u16;
    let mut channels = 1u16;
    let mut sample_rate = MIX_RATE;
    let mut bits_per_sample = 0u16;
    let mut got_fmt = false;
    let mut raw: Vec<i16> = Vec::new();

    while pos + 8 <= data.len() {
        let chunk_size = u32_at(pos + 4) as usize;
        let body = pos + 8;
        if body + chunk_size > data.len() {
            break;
        }
        if &data[pos..pos + 4] == b"fmt " && chunk_size >= 16 {
            audio_fmt = u16_at(body);
            channels = u16_at(body + 2).max(1);
            sample_rate = u32_at(body + 4).max(8000);
            bits_per_sample = u16_at(body + 14);
            got_fmt = true;
        } else if &data[pos..pos + 4] == b"data" && got_fmt && audio_fmt == 1 && bits_per_sample == 16
        {
            raw.reserve(chunk_size / 2);
            for c in data[body..body + chunk_size].chunks_exact(2) {
                raw.push(i16::from_le_bytes([c[0], c[1]]));
            }
            break;
        }
        pos = body + chunk_size + (chunk_size & 1);
    }
    if raw.is_empty() {
        return None;
    }

    let ch = channels as usize;
    let frames = raw.len() / ch;
    let mut mono = Vec::with_capacity(frames);
    for i in 0..frames {
        let mut acc = 0i32;
        for c in 0..ch {
            acc += raw[i * ch + c] as i32;
        }
        mono.push((acc / ch as i32) as i16);
    }

    if sample_rate == MIX_RATE {
        Some(mono)
    } else {
        let dst_frames = ((frames as f64) * (MIX_RATE as f64) / (sample_rate as f64))
            .round()
            .max(1.0) as usize;
        let ratio = (sample_rate as f64) / (MIX_RATE as f64);
        let mut out = Vec::with_capacity(dst_frames);
        for i in 0..dst_frames {
            let src = (i as f64) * ratio;
            let idx = (src as usize).min(frames - 1);
            let idx2 = (idx + 1).min(frames - 1);
            let frac = src - idx as f64;
            let v = (mono[idx] as f64) * (1.0 - frac) + (mono[idx2] as f64) * frac;
            out.push(v.round() as i16);
        }
        Some(out)
    }
}

#[cfg(target_os = "linux")]
fn audio_worker_loop(mix: Arc<(Mutex<MixState>, Condvar)>) {
    let mut stream: Option<Simple> = None;
    let mut mix_bytes = [0u8; CHUNK_FRAMES * 2];

    let open_stream = |s: &mut Option<Simple>| -> bool {
        if s.is_some() {
            return true;
        }
        let spec = Spec {
            format: Format::S16le,
            channels: 1,
            rate: MIX_RATE,
        };
        *s = Simple::new(
            None,
            "Cat Cursor",
            Direction::Playback,
            None,
            "sfx",
            &spec,
            None,
            None,
        )
        .ok();
        s.is_some()
    };

    loop {
        let has_voices = {
            let (lock, cv) = &*mix;
            let mut st = match lock.lock() {
                Ok(g) => g,
                Err(_) => break,
            };
            while st.voices.is_empty() && !st.stopping {
                if stream.is_some() {
                    let (guard, res) = match cv.wait_timeout(st, Duration::from_millis(1500)) {
                        Ok(r) => r,
                        Err(_) => return,
                    };
                    st = guard;
                    if res.timed_out() && st.voices.is_empty() && !st.stopping {
                        drop(st);
                        if let Some(s) = stream.take() {
                            let _ = s.drain();
                        }
                        st = match lock.lock() {
                            Ok(g) => g,
                            Err(_) => return,
                        };
                    }
                } else {
                    st = match cv.wait(st) {
                        Ok(g) => g,
                        Err(_) => return,
                    };
                }
            }
            if st.stopping {
                break;
            }

            let mut accum = [0.0f32; CHUNK_FRAMES];
            st.voices.retain_mut(|v| {
                let avail = CHUNK_FRAMES.min(v.pcm.len().saturating_sub(v.pos));
                for i in 0..avail {
                    accum[i] += (v.pcm[v.pos + i] as f32) * v.gain;
                }
                v.pos += avail;
                v.pos < v.pcm.len()
            });
            for i in 0..CHUNK_FRAMES {
                let sample = accum[i].round().clamp(-32768.0, 32767.0) as i16;
                let le = sample.to_le_bytes();
                mix_bytes[i * 2] = le[0];
                mix_bytes[i * 2 + 1] = le[1];
            }
            true
        };

        if has_voices && open_stream(&mut stream) {
            if let Some(ref s) = stream {
                if s.write(&mix_bytes).is_err() {
                    stream = None;
                }
            }
        }
    }

    if let Some(s) = stream {
        let _ = s.drain();
    }
}

#[cfg(target_os = "linux")]
fn volume_watcher_loop(cb: Arc<dyn Fn(f64) + Send + Sync>) {
    let Some(mut ml) = Mainloop::new() else {
        return;
    };
    let Some(mut ctx) = Context::new(&ml, "Cat Cursor Volume Watcher") else {
        return;
    };
    if ctx.connect(None, FlagSet::NOFLAGS, None).is_err() {
        return;
    }
    if ml.start().is_err() {
        return;
    }

    // Wait for context ready
    loop {
        ml.lock();
        let st = ctx.get_state();
        ml.unlock();
        match st {
            State::Ready => break,
            State::Failed | State::Terminated => {
                ml.stop();
                return;
            }
            _ => std::thread::sleep(Duration::from_millis(25)),
        }
    }

    let last_vol = Arc::new(Mutex::new(-1.0f64));
    let default_sink = Arc::new(Mutex::new(String::new()));

    let query_default = {
        let default_sink = default_sink.clone();
        let last_vol = last_vol.clone();
        let cb = cb.clone();
        move |c: &Context| {
            let intro = c.introspect();
            let ds = default_sink.clone();
            let lv = last_vol.clone();
            let cb2 = cb.clone();
            let intro2 = c.introspect();
            intro.get_server_info(move |info| {
                if let Some(name) = info.default_sink_name.as_deref() {
                    if let Ok(mut g) = ds.lock() {
                        *g = name.to_string();
                    }
                    let lv2 = lv.clone();
                    let cb3 = cb2.clone();
                    intro2.get_sink_info_by_name(name, move |res| {
                        if let ListResult::Item(si) = res {
                            let v = if si.mute {
                                0.0
                            } else {
                                (si.volume.avg().0 as f64 / Volume::NORMAL.0 as f64).clamp(0.0, 1.0)
                            };
                            if let Ok(mut prev) = lv2.lock() {
                                if *prev >= 0.0 && (v - *prev).abs() > 0.004 {
                                    cb3(v);
                                }
                                *prev = v;
                            }
                        }
                    });
                }
            });
        }
    };

    ml.lock();
    query_default(&ctx);
    let intro_sub = ctx.introspect();
    let ds_sub = default_sink.clone();
    let lv_sub = last_vol.clone();
    let cb_sub = cb.clone();
    ctx.set_subscribe_callback(Some(Box::new(move |fac, _op, idx| {
        if fac == Some(Facility::Sink) {
            let ds = ds_sub.clone();
            let lv = lv_sub.clone();
            let cb2 = cb_sub.clone();
            intro_sub.get_sink_info_by_index(idx, move |res| {
                if let ListResult::Item(si) = res {
                    let matches = ds
                        .lock()
                        .ok()
                        .map(|d| d.is_empty() || si.name.as_deref() == Some(d.as_str()))
                        .unwrap_or(true);
                    if !matches {
                        return;
                    }
                    let v = if si.mute {
                        0.0
                    } else {
                        (si.volume.avg().0 as f64 / Volume::NORMAL.0 as f64).clamp(0.0, 1.0)
                    };
                    if let Ok(mut prev) = lv.lock() {
                        if *prev >= 0.0 && (v - *prev).abs() > 0.004 {
                            cb2(v);
                        }
                        *prev = v;
                    }
                }
            });
        }
    })));
    ctx.subscribe(InterestMaskSet::SINK | InterestMaskSet::SERVER, |_| {});
    ml.unlock();

    // Keep mainloop alive for process lifetime
    loop {
        std::thread::sleep(Duration::from_secs(60));
    }
}

#[cfg(target_os = "windows")]
fn audio_worker_loop(mix: Arc<(Mutex<MixState>, Condvar)>) {
    use windows_sys::Win32::Media::Audio::{
        waveOutClose, waveOutOpen, waveOutPrepareHeader, waveOutUnprepareHeader, waveOutWrite,
        HWAVEOUT, WAVEFORMATEX, WAVEHDR, WAVE_FORMAT_PCM, WAVE_MAPPER, WHDR_DONE,
    };

    const RING_BUFS: usize = 4;
    const WIN_CHUNK_FRAMES: usize = 1024;

    let fmt = WAVEFORMATEX {
        wFormatTag: WAVE_FORMAT_PCM as u16,
        nChannels: 1,
        nSamplesPerSec: MIX_RATE,
        nAvgBytesPerSec: MIX_RATE * 2,
        nBlockAlign: 2,
        wBitsPerSample: 16,
        cbSize: 0,
    };

    let mut hwo: HWAVEOUT = std::ptr::null_mut();
    let opened = unsafe {
        waveOutOpen(
            &mut hwo,
            WAVE_MAPPER,
            &fmt,
            0,
            0,
            0,
        ) == 0
    };
    if !opened || hwo.is_null() {
        return;
    }

    let mut buffers: Vec<Box<[u8; WIN_CHUNK_FRAMES * 2]>> = (0..RING_BUFS)
        .map(|_| Box::new([0u8; WIN_CHUNK_FRAMES * 2]))
        .collect();
    let mut headers: Vec<WAVEHDR> = buffers
        .iter_mut()
        .map(|b| WAVEHDR {
            lpData: b.as_mut_ptr() as *mut u8,
            dwBufferLength: (WIN_CHUNK_FRAMES * 2) as u32,
            dwBytesRecorded: 0,
            dwUser: 0,
            dwFlags: 0,
            dwLoops: 0,
            lpNext: std::ptr::null_mut(),
            reserved: 0,
        })
        .collect();

    let mut prepared = [false; RING_BUFS];
    let mut ring_idx = 0usize;

    'outer: loop {
        let mixed = {
            let (lock, cv) = &*mix;
            let mut st = match lock.lock() {
                Ok(g) => g,
                Err(_) => break 'outer,
            };
            while st.voices.is_empty() && !st.stopping {
                st = match cv.wait(st) {
                    Ok(g) => g,
                    Err(_) => break 'outer,
                };
            }
            if st.stopping {
                break 'outer;
            }

            let mut accum = [0.0f32; WIN_CHUNK_FRAMES];
            st.voices.retain_mut(|v| {
                let avail = WIN_CHUNK_FRAMES.min(v.pcm.len().saturating_sub(v.pos));
                for i in 0..avail {
                    accum[i] += (v.pcm[v.pos + i] as f32) * v.gain;
                }
                v.pos += avail;
                v.pos < v.pcm.len()
            });
            accum
        };

        // Wait if this ring slot is still playing
        if prepared[ring_idx] {
            while (headers[ring_idx].dwFlags & WHDR_DONE) == 0 {
                std::thread::sleep(Duration::from_millis(4));
            }
            unsafe {
                waveOutUnprepareHeader(
                    hwo,
                    &mut headers[ring_idx],
                    std::mem::size_of::<WAVEHDR>() as u32,
                );
            }
            prepared[ring_idx] = false;
        }

        for i in 0..WIN_CHUNK_FRAMES {
            let sample = mixed[i].round().clamp(-32768.0, 32767.0) as i16;
            let le = sample.to_le_bytes();
            buffers[ring_idx][i * 2] = le[0];
            buffers[ring_idx][i * 2 + 1] = le[1];
        }
        headers[ring_idx].dwFlags = 0;

        unsafe {
            if waveOutPrepareHeader(
                hwo,
                &mut headers[ring_idx],
                std::mem::size_of::<WAVEHDR>() as u32,
            ) == 0
            {
                prepared[ring_idx] = true;
                let _ = waveOutWrite(
                    hwo,
                    &mut headers[ring_idx],
                    std::mem::size_of::<WAVEHDR>() as u32,
                );
            }
        }
        ring_idx = (ring_idx + 1) % RING_BUFS;
    }

    for i in 0..RING_BUFS {
        if prepared[i] {
            while (headers[i].dwFlags & WHDR_DONE) == 0 {
                std::thread::sleep(Duration::from_millis(4));
            }
            unsafe {
                waveOutUnprepareHeader(
                    hwo,
                    &mut headers[i],
                    std::mem::size_of::<WAVEHDR>() as u32,
                );
            }
        }
    }
    unsafe {
        waveOutClose(hwo);
    }
}

#[cfg(target_os = "windows")]
fn volume_watcher_loop(_cb: Arc<dyn Fn(f64) + Send + Sync>) {
    // On Windows, VK_VOLUME_UP / VK_VOLUME_DOWN are intercepted directly by the
    // Win32 keyboard hook in win_backend.rs to trigger companion voice cues.
}

#[cfg(target_os = "macos")]
fn audio_worker_loop(mix: Arc<(Mutex<MixState>, Condvar)>) {
    use std::ffi::c_void;
    use std::ptr;

    const BUF_FRAMES: usize = 512;
    const NUM_BUFS: usize = 3;
    const BUF_BYTES: u32 = (BUF_FRAMES * 2) as u32;

    #[repr(C)]
    struct AudioStreamBasicDescription {
        m_sample_rate: f64,
        m_format_id: u32,
        m_format_flags: u32,
        m_bytes_per_packet: u32,
        m_frames_per_packet: u32,
        m_bytes_per_frame: u32,
        m_channels_per_frame: u32,
        m_bits_per_channel: u32,
        m_reserved: u32,
    }

    #[repr(C)]
    struct AudioQueueBuffer {
        m_audio_data_bytes_capacity: u32,
        m_audio_data: *mut c_void,
        m_audio_data_byte_size: u32,
        m_user_data: *mut c_void,
        m_packet_description_capacity: u32,
        m_packet_descriptions: *mut c_void,
        m_packet_description_count: u32,
    }

    type AudioQueueRef = *mut c_void;
    type AudioQueueBufferRef = *mut AudioQueueBuffer;
    type AudioQueueOutputCallback =
        extern "C" fn(*mut c_void, AudioQueueRef, AudioQueueBufferRef);

    #[link(name = "AudioToolbox", kind = "framework")]
    unsafe extern "C" {
        fn AudioQueueNewOutput(
            in_format: *const AudioStreamBasicDescription,
            in_callback_proc: AudioQueueOutputCallback,
            in_user_data: *mut c_void,
            in_callback_run_loop: *mut c_void,
            in_callback_run_loop_mode: *mut c_void,
            in_flags: u32,
            out_aq: *mut AudioQueueRef,
        ) -> i32;
        fn AudioQueueAllocateBuffer(
            in_aq: AudioQueueRef,
            in_buffer_byte_size: u32,
            out_buffer: *mut AudioQueueBufferRef,
        ) -> i32;
        fn AudioQueueEnqueueBuffer(
            in_aq: AudioQueueRef,
            in_buffer: AudioQueueBufferRef,
            in_num_packet_descs: u32,
            in_packet_descs: *const c_void,
        ) -> i32;
        fn AudioQueueStart(in_aq: AudioQueueRef, in_start_time: *const c_void) -> i32;
        fn AudioQueueStop(in_aq: AudioQueueRef, in_immediate: u8) -> i32;
        fn AudioQueueDispose(in_aq: AudioQueueRef, in_immediate: u8) -> i32;
    }

    struct AqCtx {
        mix: Arc<(Mutex<MixState>, Condvar)>,
    }

    extern "C" fn fill_callback(
        user_data: *mut c_void,
        aq: AudioQueueRef,
        buf: AudioQueueBufferRef,
    ) {
        if user_data.is_null() || buf.is_null() {
            return;
        }
        unsafe {
            let ctx = &*(user_data as *const AqCtx);
            let mut accum = [0.0f32; BUF_FRAMES];
            let mut stopping = false;
            if let Ok(mut st) = ctx.mix.0.lock() {
                stopping = st.stopping;
                st.voices.retain_mut(|v| {
                    let avail = BUF_FRAMES.min(v.pcm.len().saturating_sub(v.pos));
                    for i in 0..avail {
                        accum[i] += (v.pcm[v.pos + i] as f32) * v.gain;
                    }
                    v.pos += avail;
                    v.pos < v.pcm.len()
                });
            }
            if stopping {
                return;
            }
            let out = std::slice::from_raw_parts_mut((*buf).m_audio_data as *mut i16, BUF_FRAMES);
            for i in 0..BUF_FRAMES {
                out[i] = accum[i].round().clamp(-32768.0, 32767.0) as i16;
            }
            (*buf).m_audio_data_byte_size = BUF_BYTES;
            let _ = AudioQueueEnqueueBuffer(aq, buf, 0, ptr::null());
        }
    }

    // 'lpcm' = 0x6C70636D, SignedInteger (1<<2) | Packed (1<<3) = 12
    let fmt = AudioStreamBasicDescription {
        m_sample_rate: MIX_RATE as f64,
        m_format_id: 0x6C70_636D,
        m_format_flags: 12,
        m_bytes_per_packet: 2,
        m_frames_per_packet: 1,
        m_bytes_per_frame: 2,
        m_channels_per_frame: 1,
        m_bits_per_channel: 16,
        m_reserved: 0,
    };

    let ctx = Box::new(AqCtx { mix: mix.clone() });
    let ctx_ptr = Box::into_raw(ctx);

    unsafe {
        let mut aq: AudioQueueRef = ptr::null_mut();
        if AudioQueueNewOutput(
            &fmt,
            fill_callback,
            ctx_ptr as *mut c_void,
            ptr::null_mut(),
            ptr::null_mut(),
            0,
            &mut aq,
        ) != 0
            || aq.is_null()
        {
            drop(Box::from_raw(ctx_ptr));
            return;
        }

        let mut bufs: [AudioQueueBufferRef; NUM_BUFS] = [ptr::null_mut(); NUM_BUFS];
        for slot in &mut bufs {
            if AudioQueueAllocateBuffer(aq, BUF_BYTES, slot) != 0 || slot.is_null() {
                let _ = AudioQueueDispose(aq, 1);
                drop(Box::from_raw(ctx_ptr));
                return;
            }
            ptr::write_bytes((*(*slot)).m_audio_data as *mut u8, 0, BUF_BYTES as usize);
            (*(*slot)).m_audio_data_byte_size = BUF_BYTES;
            let _ = AudioQueueEnqueueBuffer(aq, *slot, 0, ptr::null());
        }

        let _ = AudioQueueStart(aq, ptr::null());

        let (lock, cv) = &*mix;
        if let Ok(mut st) = lock.lock() {
            while !st.stopping {
                st = match cv.wait(st) {
                    Ok(g) => g,
                    Err(_) => break,
                };
            }
        }

        let _ = AudioQueueStop(aq, 1);
        let _ = AudioQueueDispose(aq, 1);
        drop(Box::from_raw(ctx_ptr));
    }
}

#[cfg(target_os = "macos")]
fn volume_watcher_loop(_cb: Arc<dyn Fn(f64) + Send + Sync>) {}

#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
fn audio_worker_loop(_mix: Arc<(Mutex<MixState>, Condvar)>) {}

#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
fn volume_watcher_loop(_cb: Arc<dyn Fn(f64) + Send + Sync>) {}
