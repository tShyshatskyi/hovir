//! Streaming conversion of a device's audio (any rate, any channel count) to 16 kHz mono for tinyasr.
//!
//! Down-mix by averaging channels, then for each output sample average the input samples within half a step of its
//! position (a box filter: enough anti-aliasing for speech recognition). Upsampling (rare: 8 kHz headsets)
//! falls back to linear interpolation.

pub struct Resampler {
    channels: usize,
    step: f64,
    /// mono input not consumed yet
    buf: Vec<f32>,
    /// position of the next output sample, in samples of `buf`
    pos: f64,
}

impl Resampler {
    pub fn new(in_rate: u32, channels: u16) -> Resampler {
        Resampler { channels: channels.max(1) as usize, step: in_rate as f64 / 16_000.0, buf: vec![], pos: 0.0 }
    }

    /// Feed interleaved samples; returns the 16 kHz mono samples ready so far.
    pub fn push(&mut self, interleaved: &[f32]) -> Vec<f32> {
        let c = self.channels;
        self.buf.extend(interleaved.chunks_exact(c).map(|f| f.iter().sum::<f32>() / c as f32));
        let mut out = Vec::with_capacity((self.buf.len() as f64 / self.step) as usize + 1);
        let half = (self.step / 2.0).max(0.5);
        loop {
            let hi = self.pos + half;
            if hi.ceil() as usize >= self.buf.len() {
                break;
            }
            if self.step <= 1.0 {
                let i = self.pos.floor() as usize;
                let t = (self.pos - i as f64) as f32;
                out.push(self.buf[i] * (1.0 - t) + self.buf[i + 1] * t);
            } else {
                let a = (self.pos - half).max(0.0).round() as usize;
                let b = hi.round() as usize;
                let b = b.max(a + 1);
                let s: f32 = self.buf[a..b].iter().sum();
                out.push(s / (b - a) as f32);
            }
            self.pos += self.step;
        }
        // drop what no future output needs
        let keep_from = ((self.pos - half).floor().max(0.0)) as usize;
        if keep_from > 0 {
            self.buf.drain(..keep_from);
            self.pos -= keep_from as f64;
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rate_is_right() {
        let mut r = Resampler::new(48_000, 2);
        let mut n = 0;
        for _ in 0..100 {
            n += r.push(&vec![0.5f32; 960 * 2]).len();
        }
        // 2 s of audio -> ~32000 samples
        assert!((31_990..=32_000).contains(&n), "{n}");
        let mut r = Resampler::new(44_100, 1);
        let out = r.push(&vec![0.25f32; 44_100]);
        assert!((15_990..=16_000).contains(&out.len()), "{}", out.len());
        assert!(out.iter().all(|&x| (x - 0.25).abs() < 1e-6));
    }
}
