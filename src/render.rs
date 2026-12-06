//! Draws the visualizer into a premultiplied BGRA pixel buffer.

use crate::config::Style;

const WAVE_POINTS: usize = 384;

/// Width of the fade at the edges of a masked taskbar region, in pixels.
const MASK_FEATHER: f32 = 24.0;

#[derive(Clone, Debug)]
pub struct VisualSettings {
    pub style: Style,
    pub bar_count: usize,
    pub sensitivity: f32,
    pub opacity: f32,
    pub max_height: f32,
    pub line_width: f32,
    pub color: [u8; 3],
    pub idle_line: bool,
    pub peaks: bool,
    pub glow: bool,
    pub glow_intensity: f32,
    pub icon_opacity: f32,
    pub rainbow: bool,
}

pub struct Visualizer {
    pub settings: VisualSettings,
    display: Vec<f32>,
    peaks: Vec<f32>,
    peak_hold: Vec<f32>,
    peak_speed: Vec<f32>,
    bass: f32,
    phase: f32,
    wave_display: Vec<f32>,
    wave_peak: f32,
}

impl Visualizer {
    pub fn new(settings: VisualSettings) -> Self {
        Self {
            settings,
            display: vec![0.0; 512],
            peaks: vec![0.0; 512],
            peak_hold: vec![0.0; 512],
            peak_speed: vec![0.0; 512],
            bass: 0.0,
            phase: 0.0,
            wave_display: vec![0.0; WAVE_POINTS],
            wave_peak: 0.05,
        }
    }

    fn active_count(&self) -> usize {
        if self.settings.style == Style::Wave {
            self.settings.bar_count.clamp(8, 512)
        } else {
            self.settings.bar_count.clamp(2, 512)
        }
    }

    pub fn update(&mut self, bands: &[f32], waveform: &[f32], dt: f32) {
        let count = self.active_count();
        let dt = dt.clamp(0.0, 0.1);
        let spectrum = self.settings.style == Style::Spectrum;
        self.phase = (self.phase + dt * 2.2) % (std::f32::consts::TAU * 100.0);

        for index in 0..count {
            let x = index as f32 / count.saturating_sub(1).max(1) as f32;
            let mut target = sample_band(bands, index, count) * self.settings.sensitivity;

            if spectrum {
                // Kick the lows hard and lift quiet detail so the bars never
                // sit in a mushy middle.
                let weight = 1.45 - 0.45 * x;
                target = (target * weight).powf(0.72);
            }

            let target = target.clamp(0.0, 1.0);
            let (attack, release) = if spectrum { (55.0, 6.0) } else { (30.0, 7.0) };
            let speed = if target > self.display[index] {
                attack
            } else {
                release
            };
            let blend = 1.0 - (-speed * dt).exp();
            self.display[index] += (target - self.display[index]) * blend;

            if self.display[index] >= self.peaks[index] {
                self.peaks[index] = self.display[index];
                self.peak_hold[index] = 0.0;
                self.peak_speed[index] = 0.0;
            } else if self.peak_hold[index] < 0.35 {
                self.peak_hold[index] += dt;
            } else {
                self.peak_speed[index] += 2.4 * dt;
                self.peaks[index] =
                    (self.peaks[index] - self.peak_speed[index] * dt).max(self.display[index]);
            }
            if self.peaks[index] < 0.01 {
                self.peaks[index] = 0.0;
            }
        }

        // One bang envelope for both looks: the low bands drive the kick.
        let bass_count = (count / 7).max(3).min(count);
        let target = self.display[..bass_count].iter().sum::<f32>() / bass_count as f32;
        let speed = if target > self.bass { 38.0 } else { 12.0 };
        let blend = 1.0 - (-speed * dt).exp();
        self.bass += (target - self.bass) * blend;

        if !spectrum {
            self.update_waveform(waveform, dt);
        }
    }

    fn update_waveform(&mut self, waveform: &[f32], dt: f32) {
        if waveform.is_empty() {
            return;
        }

        // A gentle low-pass keeps the bass swings readable while the raw mix
        // preserves the jagged, lightning-like jitter.
        let mut filtered = 0.0f32;
        for point in 0..WAVE_POINTS {
            let start = point * waveform.len() / WAVE_POINTS;
            let end = ((point + 1) * waveform.len() / WAVE_POINTS)
                .max(start + 1)
                .min(waveform.len());
            for &sample in &waveform[start..end] {
                filtered += (sample - filtered) * 0.30;
            }
            let raw = waveform[end - 1];
            let target = (filtered * 0.55 + raw * 0.45).clamp(-1.0, 1.0);
            let blend = 1.0 - (-110.0 * dt).exp();
            self.wave_display[point] += (target - self.wave_display[point]) * blend;
        }

        let peak = self
            .wave_display
            .iter()
            .fold(0.0f32, |peak, value| peak.max(value.abs()));
        let speed = if peak > self.wave_peak { 40.0 } else { 4.0 };
        let blend = 1.0 - (-speed * dt).exp();
        self.wave_peak += (peak - self.wave_peak) * blend;
        self.wave_peak = self.wave_peak.max(0.02);
    }

    pub fn draw(
        &mut self,
        buffer: &mut [u32],
        width: usize,
        height: usize,
        span: (i32, i32),
        blocked: &[(i32, i32)],
    ) {
        if width == 0 || height == 0 || buffer.len() < width * height {
            return;
        }
        buffer.fill(0);

        match self.settings.style {
            Style::Spectrum => self.draw_spectrum(buffer, width, height, span, blocked),
            Style::Wave => self.draw_wave(buffer, width, height, span, blocked),
        }
    }

    /// Glowing, bass-heavy spectrum bars: a colour sweep from bass to treble,
    /// hanging peak caps, a soft halo and a pulse along the foot that follows
    /// the kick.
    fn draw_spectrum(
        &mut self,
        buffer: &mut [u32],
        width: usize,
        height: usize,
        span: (i32, i32),
        blocked: &[(i32, i32)],
    ) {
        let (start, end) = (span.0.max(0), span.1.min(width as i32));
        if end - start < 8 {
            return;
        }

        let left = start as f32;
        let right = end as f32;
        if right - left < 8.0 {
            return;
        }

        let count = self.settings.bar_count.clamp(2, 512);
        let slot = (right - left) / count as f32;
        let bar_width = (slot * 0.58).clamp(1.5, 9.0);
        let bottom = height as f32 - 1.0;
        let reach = (height as f32 * self.settings.max_height - 4.0).max(4.0);
        let opacity = self.settings.opacity;
        let accent = self.settings.color;
        let bass_color = mix(accent, [255, 255, 255], 0.10);
        let treble_color = hue_shift(accent, 0.16);
        let bass = self.bass.clamp(0.0, 1.0);
        let icon_opacity = self.settings.icon_opacity.clamp(0.0, 1.0);
        let glow = if self.settings.glow {
            self.settings.glow_intensity.clamp(0.0, 2.0)
        } else {
            0.0
        };
        let rainbow = self.settings.rainbow;
        let phase = self.phase;
        let span_width = (right - left).max(1.0);
        let hue_at = |position: f32| rainbow_color(position + phase * 0.05);

        if self.settings.idle_line {
            for x in left as i32..right as i32 {
                let mask = mask_at(x as f32 + 0.5, blocked, icon_opacity);
                if mask <= 0.0 {
                    continue;
                }
                let base = if rainbow {
                    hue_at((x as f32 - left) / span_width)
                } else {
                    bass_color
                };
                fill_rect(
                    buffer,
                    width,
                    height,
                    x as f32,
                    bottom - 1.0,
                    x as f32 + 1.0,
                    bottom,
                    base,
                    base,
                    0.16 * opacity * mask,
                    0.16 * opacity * mask,
                );
            }
        }

        // The bass pulse: a coloured wash and a bright foot line.
        if bass > 0.02 {
            let pulse_top = bottom - height as f32 * 0.55;
            for x in left as i32..right as i32 {
                let mask = mask_at(x as f32 + 0.5, blocked, icon_opacity);
                if mask <= 0.0 {
                    continue;
                }
                let base = if rainbow {
                    hue_at((x as f32 - left) / span_width)
                } else {
                    bass_color
                };
                let kick = mix(base, [255, 255, 255], 0.55);
                fill_rect(
                    buffer,
                    width,
                    height,
                    x as f32,
                    pulse_top,
                    x as f32 + 1.0,
                    bottom,
                    base,
                    base,
                    0.0,
                    0.34 * opacity * bass * bass * mask * glow,
                );
                fill_rect(
                    buffer,
                    width,
                    height,
                    x as f32,
                    bottom - 1.5,
                    x as f32 + 1.0,
                    bottom,
                    kick,
                    kick,
                    0.55 * opacity * bass * mask,
                    0.55 * opacity * bass * mask,
                );
            }
        }

        for index in 0..count {
            let level = self.display[index].clamp(0.0, 1.0);
            if level < 0.01 {
                continue;
            }

            let x = index as f32 / count.saturating_sub(1).max(1) as f32;
            let color = if rainbow {
                hue_at(x)
            } else {
                mix(bass_color, treble_color, x)
            };
            let top_color = mix(color, [255, 255, 255], 0.28);
            let cap_color = mix(color, [255, 255, 255], 0.80);
            let centre = left + (index as f32 + 0.5) * slot;
            let mask = mask_at(centre, blocked, icon_opacity);
            if mask <= 0.0 {
                continue;
            }
            let x0 = centre - bar_width * 0.5;
            let x1 = centre + bar_width * 0.5;
            let bar_height = 1.0 + level * reach;
            let top = bottom - bar_height;
            let radius = (bar_width * 0.5).min(2.0);

            // Halo.
            let halo = 1.8;
            fill_round_rect(
                buffer,
                width,
                height,
                x0 - halo,
                top - halo,
                x1 + halo,
                bottom + 1.0,
                radius + halo,
                color,
                color,
                0.22 * opacity * mask * glow,
                0.08 * opacity * mask * glow,
            );

            // The bar, fading towards its foot.
            fill_round_rect(
                buffer,
                width,
                height,
                x0,
                top,
                x1,
                bottom + 1.0,
                radius,
                top_color,
                color,
                0.98 * opacity * mask,
                0.55 * opacity * mask,
            );

            if self.settings.peaks && self.peaks[index] > 0.01 {
                let cap_y = bottom - self.peaks[index] * reach - 2.5;
                if cap_y - 2.0 > 0.0 {
                    fill_round_rect(
                        buffer,
                        width,
                        height,
                        x0,
                        cap_y - 2.0,
                        x1,
                        cap_y,
                        1.0,
                        cap_color,
                        cap_color,
                        0.95 * opacity * mask,
                        0.85 * opacity * mask,
                    );
                }
            }
        }
    }

    /// A neon oscilloscope trace around a straight axis: a jagged,
    /// bass-driven waveform with a soft fill, a mirrored echo and a drifting
    /// ghost line.
    fn draw_wave(
        &mut self,
        buffer: &mut [u32],
        width: usize,
        height: usize,
        span: (i32, i32),
        blocked: &[(i32, i32)],
    ) {
        let (start, end) = (span.0.max(0), span.1.min(width as i32));
        if end - start < 8 {
            return;
        }

        let left = start as f32;
        let right = end as f32;
        if right - left < 8.0 {
            return;
        }

        let axis = height as f32 * 0.5;
        let height_scale = (self.settings.max_height / 0.80).clamp(0.2, 1.4);
        let max_amplitude = (height as f32 * 0.46 * height_scale)
            .min(axis - 1.0)
            .max(1.0);
        let opacity = self.settings.opacity;
        let accent = self.settings.color;
        let rainbow = self.settings.rainbow;
        let phase = self.phase;
        let span_width = (right - left).max(1.0);
        let color_at = move |position: f32| -> [u8; 3] {
            if rainbow {
                rainbow_color(position + phase * 0.05)
            } else {
                accent
            }
        };
        let bass = self.bass.clamp(0.0, 1.0);
        let icon_opacity = self.settings.icon_opacity.clamp(0.0, 1.0);
        let glow = if self.settings.glow {
            self.settings.glow_intensity.clamp(0.0, 2.0)
        } else {
            0.0
        };
        let line_width = self.settings.line_width.clamp(0.5, 4.0);

        // Normalise the trace so quiet songs still jump, then exaggerate the
        // bass hits and the user's sensitivity.
        let sensitivity = (0.85 + 0.25 * self.settings.sensitivity).clamp(0.6, 1.8);
        let compressed_peak = self.wave_peak.max(0.02).powf(0.76);
        let auto = (max_amplitude * 0.55 / compressed_peak)
            .clamp(max_amplitude * 1.2, max_amplitude * 8.0);
        let scale = auto * (0.90 + 0.35 * bass) * sensitivity;
        let drift = (self.phase * 1.7).sin() * max_amplitude * 0.06 * bass;

        let pixel_count = (right - left).max(8.0) as usize;
        let step = (right - left) / pixel_count as f32;
        let mut ys = Vec::with_capacity(pixel_count);
        for index in 0..pixel_count {
            let position = index as f32 / (pixel_count - 1).max(1) as f32;
            let raw = sample_wave(&self.wave_display, position);
            // Keep some dynamics, then soft-clip the loudest peaks so they arc
            // instead of flat-topping.
            let value = raw.abs().min(1.0).powf(0.76) * raw.signum() * scale;
            let value = (value / max_amplitude).tanh() * max_amplitude;
            let y = (axis - value + drift).clamp(1.0, height as f32 - 1.0);
            ys.push(y);
        }

        // A faint halo around the axis gives the taskbar a soft glow. Its
        // horizontal edges fade out so it blends into the masked regions.
        let glow_height = height as f32 * 0.42;
        let glow_alpha = (0.07 + 0.05 * bass) * opacity * glow;
        for x in left as i32..right as i32 {
            let mask = mask_at(x as f32 + 0.5, blocked, icon_opacity);
            if mask <= 0.0 {
                continue;
            }
            let base = color_at((x as f32 - left) / span_width);
            fill_rect(
                buffer,
                width,
                height,
                x as f32,
                axis - glow_height,
                x as f32 + 1.0,
                axis,
                base,
                base,
                0.0,
                glow_alpha * mask,
            );
            fill_rect(
                buffer,
                width,
                height,
                x as f32,
                axis,
                x as f32 + 1.0,
                axis + glow_height,
                base,
                base,
                glow_alpha * mask,
                0.0,
            );
        }

        // Soft fill between the trace and the axis.
        for (index, &y) in ys.iter().enumerate() {
            let x = left + index as f32 * step;
            let mask = mask_at(x, blocked, icon_opacity);
            if mask <= 0.0 {
                continue;
            }
            let (top, bottom) = if y < axis { (y, axis) } else { (axis, y) };
            let fill_color = mix(color_at((x - left) / span_width), [255, 255, 255], 0.05);
            fill_rect(
                buffer,
                width,
                height,
                x,
                top,
                (x + step).max(x + 1.0),
                bottom,
                fill_color,
                fill_color,
                0.035 * opacity * mask,
                0.035 * opacity * mask,
            );
        }

        // The straight line the bolts cross.
        if self.settings.idle_line {
            let axis_alpha = (0.45 + 0.15 * bass) * opacity;
            let x0 = left.max(0.0) as i32;
            let x1 = right.min(width as f32) as i32;
            for x in x0..x1 {
                let mask = mask_at(x as f32 + 0.5, blocked, icon_opacity);
                if mask <= 0.0 {
                    continue;
                }
                let axis_color = mix(
                    color_at((x as f32 - left) / span_width),
                    [255, 255, 255],
                    0.80,
                );
                plot_capsule(
                    buffer,
                    width,
                    height,
                    x,
                    axis,
                    axis,
                    axis_color,
                    0.18 * opacity * mask * glow,
                    5.0 * line_width,
                );
                plot_capsule(
                    buffer,
                    width,
                    height,
                    x,
                    axis,
                    axis,
                    axis_color,
                    axis_alpha * mask,
                    0.8 * line_width,
                );
            }
        }

        // Mirrored echo.
        let mirror = |y: f32| axis + (y - axis) * 0.55;
        for index in 1..pixel_count {
            let x = (left + index as f32 * step).min(width as f32 - 1.0) as i32;
            let mask = mask_at(x as f32 + 0.5, blocked, icon_opacity);
            if mask <= 0.0 {
                continue;
            }
            let echo_color = mix(
                color_at((x as f32 - left) / span_width),
                [255, 255, 255],
                0.12,
            );
            plot_capsule(
                buffer,
                width,
                height,
                x,
                mirror(ys[index - 1]),
                mirror(ys[index]),
                echo_color,
                0.035 * opacity * mask,
                2.0 * line_width,
            );
            plot_capsule(
                buffer,
                width,
                height,
                x,
                mirror(ys[index - 1]),
                mirror(ys[index]),
                echo_color,
                0.15 * opacity * mask,
                0.8 * line_width,
            );
        }

        // A second line that drifts sideways through the waveform.
        let ghost_shift = (self.phase * 0.03).fract();
        let mut previous_ghost: Option<f32> = None;
        for index in 0..pixel_count {
            let position = (index as f32 / (pixel_count - 1).max(1) as f32 + ghost_shift).fract();
            let value = sample_wave(&self.wave_display, position) * scale * 0.35;
            let y = (axis - value + drift * 0.7).clamp(1.0, height as f32 - 1.0);
            if let Some(previous) = previous_ghost {
                let x = (left + index as f32 * step).min(width as f32 - 1.0) as i32;
                let mask = mask_at(x as f32 + 0.5, blocked, icon_opacity);
                if mask > 0.0 {
                    let echo_color = mix(
                        color_at((x as f32 - left) / span_width),
                        [255, 255, 255],
                        0.12,
                    );
                    plot_capsule(
                        buffer,
                        width,
                        height,
                        x,
                        previous,
                        y,
                        echo_color,
                        0.05 * opacity * mask,
                        0.75 * line_width,
                    );
                }
            }
            previous_ghost = Some(y);
        }

        // The bright core with its glow.
        for index in 1..pixel_count {
            let x = (left + index as f32 * step).min(width as f32 - 1.0) as i32;
            let mask = mask_at(x as f32 + 0.5, blocked, icon_opacity);
            if mask <= 0.0 {
                continue;
            }
            let main_color = mix(
                color_at((x as f32 - left) / span_width),
                [255, 255, 255],
                0.42,
            );
            plot_capsule(
                buffer,
                width,
                height,
                x,
                ys[index - 1],
                ys[index],
                main_color,
                0.035 * opacity * mask * glow,
                8.0 * line_width,
            );
            plot_capsule(
                buffer,
                width,
                height,
                x,
                ys[index - 1],
                ys[index],
                main_color,
                0.10 * opacity * mask * glow,
                5.0 * line_width,
            );
            plot_capsule(
                buffer,
                width,
                height,
                x,
                ys[index - 1],
                ys[index],
                main_color,
                0.18 * opacity * mask * glow,
                2.2 * line_width,
            );
            plot_capsule(
                buffer,
                width,
                height,
                x,
                ys[index - 1],
                ys[index],
                main_color,
                0.95 * opacity * mask,
                0.9 * line_width,
            );
        }
    }
}

/// Horizontal visibility at `x`: `floor` inside a masked region, ramping
/// smoothly back to 1 over [`MASK_FEATHER`] pixels outside it, so cutoffs look
/// seamless.
fn mask_at(x: f32, blocked: &[(i32, i32)], floor: f32) -> f32 {
    let floor = floor.clamp(0.0, 1.0);
    let mut mask = 1.0f32;
    for &(start, end) in blocked {
        let (start, end) = (start as f32, end as f32);
        if x >= start && x < end {
            return floor;
        }
        let distance = if x < start { start - x } else { x - end };
        if distance < MASK_FEATHER {
            let t = (distance / MASK_FEATHER).clamp(0.0, 1.0);
            let eased = t * t * (3.0 - 2.0 * t);
            mask = mask.min(floor + (1.0 - floor) * eased);
        }
    }
    mask
}

/// Picks a band for a bar, interpolating when there are more bars than bands
/// and taking the strongest band when there are fewer.
fn sample_band(bands: &[f32], index: usize, count: usize) -> f32 {
    if bands.is_empty() {
        return 0.0;
    }
    if count >= bands.len() {
        let position = if count == 1 {
            0.0
        } else {
            index as f32 / (count - 1) as f32 * (bands.len() - 1) as f32
        };
        let low = position.floor() as usize;
        let high = (low + 1).min(bands.len() - 1);
        let fraction = position - low as f32;
        bands[low] * (1.0 - fraction) + bands[high] * fraction
    } else {
        let start = index * bands.len() / count;
        let end = ((index + 1) * bands.len() / count)
            .max(start + 1)
            .min(bands.len());
        bands[start..end].iter().copied().fold(0.0, f32::max)
    }
}

fn sample_wave(points: &[f32], position: f32) -> f32 {
    if points.is_empty() {
        return 0.0;
    }
    let position = position.clamp(0.0, 1.0) * (points.len() - 1) as f32;
    let low = position.floor() as usize;
    let high = (low + 1).min(points.len() - 1);
    let fraction = position - low as f32;
    points[low] * (1.0 - fraction) + points[high] * fraction
}

#[inline]
fn mix(a: [u8; 3], b: [u8; 3], t: f32) -> [u8; 3] {
    [
        (a[0] as f32 + (b[0] as f32 - a[0] as f32) * t) as u8,
        (a[1] as f32 + (b[1] as f32 - a[1] as f32) * t) as u8,
        (a[2] as f32 + (b[2] as f32 - a[2] as f32) * t) as u8,
    ]
}

/// A fully saturated colour from a hue in turns (0.0 - 1.0).
fn rainbow_color(turns: f32) -> [u8; 3] {
    let hue = (turns.fract() + 1.0).fract() * 6.0;
    let x = 1.0 - (hue % 2.0 - 1.0).abs();
    let (r, g, b) = match hue as i32 {
        0 => (1.0, x, 0.0),
        1 => (x, 1.0, 0.0),
        2 => (0.0, 1.0, x),
        3 => (0.0, x, 1.0),
        4 => (x, 0.0, 1.0),
        _ => (1.0, 0.0, x),
    };
    [(r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8]
}

/// Rotates the hue of `rgb` by `amount` turns of the colour wheel, keeping it
/// vivid.
fn hue_shift(rgb: [u8; 3], amount: f32) -> [u8; 3] {
    let r = rgb[0] as f32 / 255.0;
    let g = rgb[1] as f32 / 255.0;
    let b = rgb[2] as f32 / 255.0;
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let delta = max - min;
    if delta < 0.02 {
        return rgb;
    }

    let mut hue = if max == r {
        (g - b) / delta
    } else if max == g {
        (b - r) / delta + 2.0
    } else {
        (r - g) / delta + 4.0
    };
    if hue < 0.0 {
        hue += 6.0;
    }
    hue = (hue + amount * 6.0) % 6.0;

    let value = max.max(0.85);
    let saturation = delta / max.max(1e-6);
    let chroma = value * saturation;
    let second = chroma * (1.0 - ((hue % 2.0) - 1.0).abs());
    let base = value - chroma;
    let (red, green, blue) = match hue as i32 {
        0 => (chroma, second, 0.0),
        1 => (second, chroma, 0.0),
        2 => (0.0, chroma, second),
        3 => (0.0, second, chroma),
        4 => (second, 0.0, chroma),
        _ => (chroma, 0.0, second),
    };

    [
        ((red + base) * 255.0).round().clamp(0.0, 255.0) as u8,
        ((green + base) * 255.0).round().clamp(0.0, 255.0) as u8,
        ((blue + base) * 255.0).round().clamp(0.0, 255.0) as u8,
    ]
}

/// Draws a soft capsule between two y values in a single pixel column.
#[allow(clippy::too_many_arguments)]
fn plot_capsule(
    buffer: &mut [u32],
    width: usize,
    height: usize,
    x: i32,
    y0: f32,
    y1: f32,
    color: [u8; 3],
    alpha: f32,
    radius: f32,
) {
    if x < 0 || x >= width as i32 || alpha <= 0.0 {
        return;
    }

    let (low, high) = if y0 < y1 { (y0, y1) } else { (y1, y0) };
    let start = (low - radius - 1.0).floor().max(0.0) as usize;
    let end = (high + radius + 1.0).ceil().min(height as f32) as usize;
    let column = x as usize;
    let color = [color[0] as f32, color[1] as f32, color[2] as f32];

    for y in start..end {
        let py = y as f32 + 0.5;
        let distance = if py < low {
            low - py
        } else if py > high {
            py - high
        } else {
            0.0
        };
        let coverage = (1.0 - distance / radius).clamp(0.0, 1.0);
        if coverage > 0.0 {
            let weight = coverage * coverage * (3.0 - 2.0 * coverage);
            blend(buffer, y * width + column, color, alpha * weight);
        }
    }
}

/// Sources a straight-alpha colour over a premultiplied BGRA destination.
#[inline]
fn blend(buffer: &mut [u32], index: usize, color: [f32; 3], alpha: f32) {
    if alpha <= 0.0 {
        return;
    }
    let alpha = alpha.min(1.0);
    let dst = buffer[index];
    let inv = 1.0 - alpha;
    let dst_a = ((dst >> 24) & 0xff) as f32;
    let out_a = alpha * 255.0 + dst_a * inv;
    if out_a < 0.5 {
        buffer[index] = 0;
        return;
    }
    let out_r = color[0] * alpha + ((dst >> 16) & 0xff) as f32 * inv;
    let out_g = color[1] * alpha + ((dst >> 8) & 0xff) as f32 * inv;
    let out_b = color[2] * alpha + (dst & 0xff) as f32 * inv;
    buffer[index] = ((out_a.round() as u32) << 24)
        | ((out_r.round() as u32).min(255) << 16)
        | ((out_g.round() as u32).min(255) << 8)
        | (out_b.round() as u32).min(255);
}

#[allow(clippy::too_many_arguments)]
fn fill_rect(
    buffer: &mut [u32],
    width: usize,
    height: usize,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    top_color: [u8; 3],
    bottom_color: [u8; 3],
    top_alpha: f32,
    bottom_alpha: f32,
) {
    let left = x0.floor().max(0.0) as usize;
    let right = x1.ceil().min(width as f32).max(0.0) as usize;
    let top = y0.floor().max(0.0) as usize;
    let bottom = y1.ceil().min(height as f32).max(0.0) as usize;
    let span = (y1 - y0).max(1.0);

    for y in top..bottom {
        let t = ((y as f32 + 0.5 - y0) / span).clamp(0.0, 1.0);
        let color = [
            top_color[0] as f32 + (bottom_color[0] as f32 - top_color[0] as f32) * t,
            top_color[1] as f32 + (bottom_color[1] as f32 - top_color[1] as f32) * t,
            top_color[2] as f32 + (bottom_color[2] as f32 - top_color[2] as f32) * t,
        ];
        let alpha = top_alpha + (bottom_alpha - top_alpha) * t;
        let row = y * width;
        for x in left..right {
            blend(buffer, row + x, color, alpha);
        }
    }
}

/// Antialiased rounded rectangle using a signed distance field.
#[allow(clippy::too_many_arguments)]
fn fill_round_rect(
    buffer: &mut [u32],
    width: usize,
    height: usize,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    radius: f32,
    top_color: [u8; 3],
    bottom_color: [u8; 3],
    top_alpha: f32,
    bottom_alpha: f32,
) {
    if x1 <= x0 || y1 <= y0 {
        return;
    }

    let left = x0.floor().max(0.0) as usize;
    let right = x1.ceil().min(width as f32).max(0.0) as usize;
    let top = y0.floor().max(0.0) as usize;
    let bottom = y1.ceil().min(height as f32).max(0.0) as usize;
    if left >= right || top >= bottom {
        return;
    }

    let half_w = (x1 - x0) * 0.5;
    let half_h = (y1 - y0) * 0.5;
    let cx = x0 + half_w;
    let cy = y0 + half_h;
    let radius = radius.min(half_w).min(half_h).max(0.0);
    let inner_w = half_w - radius;
    let inner_h = half_h - radius;
    let span = (y1 - y0).max(1.0);

    for y in top..bottom {
        let py = y as f32 + 0.5;
        let t = ((py - y0) / span).clamp(0.0, 1.0);
        let color = [
            top_color[0] as f32 + (bottom_color[0] as f32 - top_color[0] as f32) * t,
            top_color[1] as f32 + (bottom_color[1] as f32 - top_color[1] as f32) * t,
            top_color[2] as f32 + (bottom_color[2] as f32 - top_color[2] as f32) * t,
        ];
        let alpha = top_alpha + (bottom_alpha - top_alpha) * t;
        let qy = (py - cy).abs() - inner_h;
        let row = y * width;

        for x in left..right {
            let px = x as f32 + 0.5;
            let qx = (px - cx).abs() - inner_w;
            let outside = (qx.max(0.0) * qx.max(0.0) + qy.max(0.0) * qy.max(0.0)).sqrt();
            let distance = outside + qx.max(qy).min(0.0) - radius;
            let coverage = (0.5 - distance).clamp(0.0, 1.0);
            if coverage > 0.0 {
                blend(buffer, row + x, color, alpha * coverage);
            }
        }
    }
}
