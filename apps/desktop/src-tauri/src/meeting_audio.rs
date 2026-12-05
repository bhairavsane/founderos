use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

pub const SAMPLE_RATE_HZ: usize = 16_000;
pub const PRE_ROLL_SECONDS: usize = 30;
pub const MAX_PRE_ROLL_SAMPLES_PER_CH: usize = SAMPLE_RATE_HZ * PRE_ROLL_SECONDS;

#[derive(Debug, Clone, Copy, Default)]
pub struct AudioChunkMetrics {
    pub ch0_rms: f32,
    pub ch1_rms: f32,
    pub turn_latency_ms: Option<u32>,
    pub ch1_energy_ratio: Option<f32>,
}

/// Dual-channel circular RAM buffer holding up to 30s of Ch0 (You/Mic) and Ch1 (Them/Loopback).
/// Explicitly overwrites freed/wiped samples with zeros so dismissed audio never lingers in RAM.
pub struct DualChannelPreRollBuffer {
    ch0_mic: VecDeque<i16>,
    ch1_loopback: VecDeque<i16>,
    max_samples: usize,
}

impl DualChannelPreRollBuffer {
    pub fn new(seconds: usize) -> Self {
        let cap = SAMPLE_RATE_HZ * seconds.max(1);
        Self {
            ch0_mic: VecDeque::with_capacity(cap),
            ch1_loopback: VecDeque::with_capacity(cap),
            max_samples: cap,
        }
    }

    pub fn push_frames(&mut self, ch0: &[i16], ch1: &[i16]) {
        Self::push_channel(&mut self.ch0_mic, ch0, self.max_samples);
        Self::push_channel(&mut self.ch1_loopback, ch1, self.max_samples);
    }

    fn push_channel(buf: &mut VecDeque<i16>, samples: &[i16], cap: usize) {
        for &s in samples {
            if buf.len() >= cap {
                if let Some(old) = buf.front_mut() {
                    *old = 0;
                }
                buf.pop_front();
            }
            buf.push_back(s);
        }
    }

    pub fn drain_all(&mut self) -> (Vec<i16>, Vec<i16>) {
        let a: Vec<i16> = self.ch0_mic.iter().copied().collect();
        let b: Vec<i16> = self.ch1_loopback.iter().copied().collect();
        self.zeroize_wipe();
        (a, b)
    }

    pub fn zeroize_wipe(&mut self) {
        for s in self.ch0_mic.iter_mut() {
            unsafe { std::ptr::write_volatile(s, 0); }
        }
        for s in self.ch1_loopback.iter_mut() {
            unsafe { std::ptr::write_volatile(s, 0); }
        }
        std::sync::atomic::compiler_fence(Ordering::SeqCst);
        self.ch0_mic.clear();
        self.ch1_loopback.clear();
    }

    pub fn incinerate_tail_seconds(&mut self, seconds: usize) -> usize {
        let target = SAMPLE_RATE_HZ * seconds;
        let wiped0 = Self::zero_tail(&mut self.ch0_mic, target);
        let wiped1 = Self::zero_tail(&mut self.ch1_loopback, target);
        std::sync::atomic::compiler_fence(Ordering::SeqCst);
        wiped0.max(wiped1)
    }

    fn zero_tail(buf: &mut VecDeque<i16>, count: usize) -> usize {
        let n = count.min(buf.len());
        let start = buf.len() - n;
        for s in buf.range_mut(start..) {
            unsafe { std::ptr::write_volatile(s, 0); }
        }
        buf.truncate(start);
        n
    }

    pub fn buffered_seconds(&self) -> f64 {
        (self.ch0_mic.len().max(self.ch1_loopback.len()) as f64) / (SAMPLE_RATE_HZ as f64)
    }

    pub fn raw_slices(&self) -> (&[i16], &[i16]) {
        (self.ch0_mic.as_slices().0, self.ch1_loopback.as_slices().0)
    }
}

pub fn compute_rms(samples: &[i16]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let sum_sq: f64 = samples.iter().map(|&s| f64::from(s) * f64::from(s)).sum();
    ((sum_sq / samples.len() as f64).sqrt() as f32) / (i16::MAX as f32)
}

pub struct LiveAudioState {
    pub pre_roll: Mutex<DualChannelPreRollBuffer>,
    pub ch1_baseline_rms: Mutex<f32>,
    pub is_capturing: AtomicBool,
    pub is_paused: AtomicBool,
    pub is_preroll_capturing: AtomicBool,
}

impl Default for LiveAudioState {
    fn default() -> Self {
        Self {
            pre_roll: Mutex::new(DualChannelPreRollBuffer::new(PRE_ROLL_SECONDS)),
            ch1_baseline_rms: Mutex::new(0.08),
            is_capturing: AtomicBool::new(false),
            is_paused: AtomicBool::new(false),
            is_preroll_capturing: AtomicBool::new(false),
        }
    }
}

impl LiveAudioState {
    pub fn record_probe_chunk(&self, ch0: &[i16], ch1: &[i16], turn_latency_ms: Option<u32>) -> AudioChunkMetrics {
        let ch0_rms = compute_rms(ch0);
        let ch1_rms = compute_rms(ch1);
        let ratio = if let Ok(mut base) = self.ch1_baseline_rms.lock() {
            let r = if *base > 0.001 && ch1_rms > 0.001 { Some(ch1_rms / *base) } else { None };
            if ch1_rms > 0.01 {
                *base = (*base * 0.85) + (ch1_rms * 0.15);
            }
            r
        } else {
            None
        };
        if let Ok(mut buf) = self.pre_roll.lock() {
            buf.push_frames(ch0, ch1);
        }
        AudioChunkMetrics { ch0_rms, ch1_rms, turn_latency_ms, ch1_energy_ratio: ratio }
    }
}

pub fn shared_audio_state() -> Arc<LiveAudioState> {
    Arc::new(LiveAudioState::default())
}

pub fn now_epoch_secs_i64() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

impl LiveAudioState {
    pub fn incinerate_tail_seconds_safe(&self, seconds: usize) -> usize {
        self.pre_roll.lock().map(|mut b| b.incinerate_tail_seconds(seconds)).unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pre_roll_buffers_30s_zeroizes_on_dismiss_and_incinerates_tail() {
        let mut buf = DualChannelPreRollBuffer::new(PRE_ROLL_SECONDS);
        let half_sec = vec![1200i16; SAMPLE_RATE_HZ / 2];
        for _ in 0..70 {
            buf.push_frames(&half_sec, &half_sec);
        }
        assert!((buf.buffered_seconds() - 30.0).abs() < 0.01);

        let wiped = buf.incinerate_tail_seconds(10);
        assert_eq!(wiped, SAMPLE_RATE_HZ * 10);
        assert!((buf.buffered_seconds() - 20.0).abs() < 0.01);

        buf.zeroize_wipe();
        assert_eq!(buf.buffered_seconds(), 0.0);
        let (s0, s1) = buf.raw_slices();
        assert!(s0.is_empty() && s1.is_empty());
    }
}
