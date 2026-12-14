#[cfg(test)]
fn prepare(samples: &[f32]) -> Vec<f32> {
    prepare_unless_cancelled(samples, &|| false).unwrap()
}

/// Input is mono 16 kHz. Keep the original available for history and fallback.
pub fn prepare_unless_cancelled(samples: &[f32], cancel: &dyn Fn() -> bool) -> Option<Vec<f32>> {
    if cancel() {
        return None;
    }
    if samples.len() < 1600 || samples.iter().any(|x| !x.is_finite() || x.abs() > 1.0) {
        return Some(samples.to_vec());
    }
    let mut filtered = samples.to_vec();
    // Two passes in opposite directions avoid phase shift and remove low rumble.
    let alpha = (-std::f32::consts::TAU * 110.0 / 16000.0).exp();
    for _ in 0..2 {
        if cancel() {
            return None;
        }
        let mut low = 0.;
        for x in &mut filtered {
            low += (1. - alpha) * (*x - low);
            *x -= low;
        }
        filtered.reverse();
    }
    // Avoid gating quiet speech when the floor is already being suppressed.
    if !suppress_floor(&mut filtered, cancel)? {
        attenuate_pauses(&mut filtered);
    }
    Some(filtered)
}

// Use relative level so a soft speaker in a quiet room is not gated out.
// Surrounding frames protect consonants before and after a louder vowel.
fn attenuate_pauses(samples: &mut [f32]) {
    const FRAME: usize = 320;
    let levels: Vec<_> = samples
        .chunks(FRAME)
        .map(|c| (c.iter().map(|v| v * v).sum::<f32>() / c.len() as f32).sqrt())
        .collect();
    let mut sorted = levels.clone();
    let index = sorted.len() * 95 / 100;
    let reference = *sorted.select_nth_unstable_by(index, f32::total_cmp).1;
    if reference <= f32::EPSILON {
        return;
    }
    let mut gain = 1.;
    for (i, frame) in samples.chunks_mut(FRAME).enumerate() {
        let neighborhood = &levels[i.saturating_sub(7)..(i + 5).min(levels.len())];
        let level =
            (neighborhood.iter().map(|v| v * v).sum::<f32>() / neighborhood.len() as f32).sqrt();
        let target = ((level / reference - 0.22) * 5.).clamp(0.02, 1.);
        for sample in frame {
            gain += (target - gain) * 0.006;
            *sample = (*sample * gain).clamp(-1., 1.);
        }
    }
}

// Estimate persistent broadband noise from the quietest fifth of each
// frequency band. Sample at most 96 windows to bound scratch memory.
fn suppress_floor(audio: &mut [f32], cancel: &dyn Fn() -> bool) -> Option<bool> {
    use rustfft::{num_complex::Complex32, FftPlanner};
    const N: usize = 512;
    const H: usize = N / 2;
    if audio.len() < N * 8 {
        return Some(false);
    }
    let mut planner = FftPlanner::new();
    let forward = planner.plan_fft_forward(N);
    let inverse = planner.plan_fft_inverse(N);
    let window: Vec<_> = (0..N)
        .map(|i| (i as f32 * std::f32::consts::PI / N as f32).sin())
        .collect();
    let mut buf = vec![Complex32::default(); N];
    let mut scratch = vec![
        Complex32::default();
        forward
            .get_inplace_scratch_len()
            .max(inverse.get_inplace_scratch_len())
    ];
    let mut powers = vec![Vec::new(); H + 1];
    let count = (audio.len() / H - 1).min(96);
    for i in 0..count {
        if cancel() {
            return None;
        }
        let offset = i * (audio.len() - N) / (count - 1);
        for j in 0..N {
            buf[j] = Complex32::from(audio[offset + j] * window[j]);
        }
        forward.process_with_scratch(&mut buf, &mut scratch);
        for (bin, z) in powers.iter_mut().zip(&buf) {
            bin.push(z.norm_sqr());
        }
    }
    let floor: Vec<_> = powers
        .iter_mut()
        .map(|v| *v.select_nth_unstable_by(count / 5, f32::total_cmp).1)
        .collect();
    // Avoid suppressing steady voiced tones or processing quiet recordings.
    if floor.iter().filter(|&&x| x > 1e-5).count() < H / 2 {
        return Some(false);
    }
    let mut tail = [0.; H];
    for end in (0..audio.len() + H).step_by(H) {
        if cancel() {
            return None;
        }
        for j in 0..N {
            let x = if end + j >= H {
                audio.get(end + j - H).copied().unwrap_or_default()
            } else {
                0.
            };
            buf[j] = Complex32::from(x * window[j]);
        }
        forward.process_with_scratch(&mut buf, &mut scratch);
        for (k, z) in buf.iter_mut().enumerate() {
            let p = z.norm_sqr();
            let noise = floor[k.min(N - k)];
            *z *= (p / (p + 6. * noise + 1e-12)).max(0.15);
        }
        inverse.process_with_scratch(&mut buf, &mut scratch);
        // Sine windows at half overlap sum to unity after analysis and synthesis.
        for j in 0..H {
            if end >= H && end - H + j < audio.len() {
                audio[end - H + j] = tail[j] + buf[j].re * window[j] / N as f32;
            }
            tail[j] = buf[j + H].re * window[j + H] / N as f32;
        }
    }
    Some(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reduces_traffic_rumble_under_a_voiced_tone() {
        let tone = |i: usize, hz: f32| (std::f32::consts::TAU * i as f32 * hz / 16000.).sin();
        let input: Vec<_> = (0..16000)
            .map(|i| 0.2 * (tone(i, 50.) + tone(i, 440.)))
            .collect();
        let output = prepare(&input);
        let amplitude = |hz| {
            output
                .iter()
                .enumerate()
                .map(|(i, x)| x * tone(i, hz))
                .sum::<f32>()
                .abs()
                / 8000.
        };
        assert!(amplitude(50.) < 0.05);
        assert!(amplitude(440.) > 0.15);
    }

    #[test]
    fn lowers_quieter_background_between_foreground_phrases() {
        let input: Vec<_> = (0..48000)
            .map(|i| {
                (i as f32 * 0.2).sin()
                    * if (16000..32000).contains(&i) {
                        0.04
                    } else {
                        0.3
                    }
            })
            .collect();
        let output = prepare(&input);
        assert_eq!(input.len(), output.len());
        let peak = |a: usize| output[a..a + 800].iter().copied().fold(0., f32::max);
        assert!(peak(24000) < 0.015);
        assert!(peak(0) > 0.24 && peak(47200) > 0.24);
    }

    #[test]
    fn suppresses_stationary_hiss_without_erasing_intermittent_speech() {
        let mut seed = 42u32;
        let input: Vec<_> = (0..32000)
            .map(|i| {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                let noise = (seed as f32 / u32::MAX as f32 - 0.5) * 0.2;
                noise
                    + if i % 8000 < 4000 {
                        0.08 * (i as f32 * 0.25).sin()
                    } else {
                        0.
                    }
            })
            .collect();
        let output = prepare(&input);
        let rms = |s: &[f32]| (s.iter().map(|v| v * v).sum::<f32>() / s.len() as f32).sqrt();
        assert!(rms(&output[5000..7500]) < 0.04);
        assert!(rms(&output[500..3500]) > 0.045);
    }

    #[test]
    fn fallback_preserves_unusable_input_and_repeated_takes_are_independent() {
        let mut clipped = vec![0.3; 16000];
        clipped[120] = 1.2;
        assert_eq!(prepare(&clipped), clipped);
        let quiet = vec![0.; 16000];
        assert_eq!(prepare(&quiet), quiet);
    }
}
