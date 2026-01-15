use eframe::egui::{self, Color32, Key, Pos2, Rect, RichText, Rounding, Sense, Stroke, Vec2};
use std::collections::VecDeque;
use std::time::Instant;

#[derive(Clone, Copy, PartialEq, Eq)]
enum EventType {
    APress,
    ARelease,
    DPress,
    DRelease,
    Click,
}

#[derive(Clone)]
struct InputEvent {
    event_type: EventType,
    timestamp: Instant,
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([900.0, 700.0])
            .with_title("Strafe Practice"),
        ..Default::default()
    };

    eframe::run_native(
        "Strafe Practice",
        options,
        Box::new(|_cc| Ok(Box::new(StrafeApp::new()))),
    )
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Direction {
    Left,  // A key (A->D sequence)
    Right, // D key (D->A sequence)
}

#[derive(Clone)]
struct StrafeSequence {
    direction: Direction,
    initial_duration: f64,      // ms - how long initial key was held
    counter_duration: f64,      // ms - how long counter key was held until click
    counter_strafe_delay: f64,  // ms from initial release to counter press
    click_delay: f64,           // ms from counter press to click
}

#[derive(Default, Clone)]
struct KeyStates {
    w: bool,
    a: bool,
    s: bool,
    d: bool,
    lmb: bool,
    rmb: bool,
}

struct InputTimestamps {
    sequence_start: Option<Instant>,  // When first key was pressed
    a_press: Option<Instant>,
    a_release: Option<Instant>,
    d_press: Option<Instant>,
    d_release: Option<Instant>,
}

impl Default for InputTimestamps {
    fn default() -> Self {
        Self {
            sequence_start: None,
            a_press: None,
            a_release: None,
            d_press: None,
            d_release: None,
        }
    }
}

struct StrafeApp {
    keys: KeyStates,
    prev_keys: KeyStates,
    timestamps: InputTimestamps,
    sequences: VecDeque<StrafeSequence>,
    last_sequence: Option<StrafeSequence>,
    perfect_window_ms: f64,
    max_sequences: usize,
    timeline_scale_ms: f64,
    // Event buffer for scrolling timeline
    events: VecDeque<InputEvent>,
    timeline_window_ms: f64,  // How much history to show
}

impl StrafeApp {
    fn new() -> Self {
        Self {
            keys: KeyStates::default(),
            prev_keys: KeyStates::default(),
            timestamps: InputTimestamps::default(),
            sequences: VecDeque::new(),
            last_sequence: None,
            perfect_window_ms: 30.0,
            max_sequences: 50,
            timeline_scale_ms: 300.0,
            events: VecDeque::new(),
            timeline_window_ms: 2000.0,  // Show last 2 seconds
        }
    }

    fn add_event(&mut self, event_type: EventType, timestamp: Instant) {
        self.events.push_back(InputEvent { event_type, timestamp });
        // Prune old events (keep last 10 seconds)
        let cutoff = timestamp.checked_sub(std::time::Duration::from_secs(10));
        if let Some(cutoff) = cutoff {
            while let Some(front) = self.events.front() {
                if front.timestamp < cutoff {
                    self.events.pop_front();
                } else {
                    break;
                }
            }
        }
    }

    fn process_inputs(&mut self, ctx: &egui::Context) {
        let now = Instant::now();

        ctx.input(|i| {
            self.keys.w = i.key_down(Key::W);
            self.keys.a = i.key_down(Key::A);
            self.keys.s = i.key_down(Key::S);
            self.keys.d = i.key_down(Key::D);
            self.keys.lmb = i.pointer.primary_down();
            self.keys.rmb = i.pointer.secondary_down();
        });

        // Detect A press
        if self.keys.a && !self.prev_keys.a {
            if self.timestamps.sequence_start.is_none() {
                self.timestamps.sequence_start = Some(now);
            }
            self.timestamps.a_press = Some(now);
            self.add_event(EventType::APress, now);
        }

        // Detect A release
        if !self.keys.a && self.prev_keys.a {
            self.timestamps.a_release = Some(now);
            self.add_event(EventType::ARelease, now);
        }

        // Detect D press
        if self.keys.d && !self.prev_keys.d {
            if self.timestamps.sequence_start.is_none() {
                self.timestamps.sequence_start = Some(now);
            }
            self.timestamps.d_press = Some(now);
            self.add_event(EventType::DPress, now);
        }

        // Detect D release
        if !self.keys.d && self.prev_keys.d {
            self.timestamps.d_release = Some(now);
            self.add_event(EventType::DRelease, now);
        }

        // Detect mouse click
        if self.keys.lmb && !self.prev_keys.lmb {
            self.add_event(EventType::Click, now);
            self.try_complete_sequence(now);
        }

        self.prev_keys = self.keys.clone();
    }

    fn try_complete_sequence(&mut self, now: Instant) {
        // Check for A->D->Click sequence
        if let (Some(a_press), Some(a_release), Some(d_press)) =
            (self.timestamps.a_press, self.timestamps.a_release, self.timestamps.d_press)
        {
            if d_press > a_release && a_release > a_press {
                let initial_duration = a_release.duration_since(a_press).as_secs_f64() * 1000.0;
                let counter_strafe_delay = d_press.duration_since(a_release).as_secs_f64() * 1000.0;
                let click_delay = now.duration_since(d_press).as_secs_f64() * 1000.0;
                let counter_duration = click_delay; // Duration until click

                if counter_strafe_delay < 500.0 && click_delay < 500.0 {
                    let seq = StrafeSequence {
                        direction: Direction::Left,
                        initial_duration,
                        counter_duration,
                        counter_strafe_delay,
                        click_delay,
                    };
                    self.add_sequence(seq);
                    self.reset_timestamps();
                    return;
                }
            }
        }

        // Check for D->A->Click sequence
        if let (Some(d_press), Some(d_release), Some(a_press)) =
            (self.timestamps.d_press, self.timestamps.d_release, self.timestamps.a_press)
        {
            if a_press > d_release && d_release > d_press {
                let initial_duration = d_release.duration_since(d_press).as_secs_f64() * 1000.0;
                let counter_strafe_delay = a_press.duration_since(d_release).as_secs_f64() * 1000.0;
                let click_delay = now.duration_since(a_press).as_secs_f64() * 1000.0;
                let counter_duration = click_delay;

                if counter_strafe_delay < 500.0 && click_delay < 500.0 {
                    let seq = StrafeSequence {
                        direction: Direction::Right,
                        initial_duration,
                        counter_duration,
                        counter_strafe_delay,
                        click_delay,
                    };
                    self.add_sequence(seq);
                    self.reset_timestamps();
                    return;
                }
            }
        }
    }

    fn add_sequence(&mut self, seq: StrafeSequence) {
        self.last_sequence = Some(seq.clone());
        self.sequences.push_back(seq);
        if self.sequences.len() > self.max_sequences {
            self.sequences.pop_front();
        }
    }

    fn reset_timestamps(&mut self) {
        self.timestamps = InputTimestamps::default();
    }

    fn get_stats(&self) -> (f64, f64, f64, usize) {
        if self.sequences.is_empty() {
            return (0.0, 0.0, 0.0, 0);
        }

        let click_delays: Vec<f64> = self.sequences.iter().map(|s| s.click_delay).collect();
        let n = click_delays.len();
        let mean = click_delays.iter().sum::<f64>() / n as f64;

        let mut sorted = click_delays.clone();
        sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let median = if n % 2 == 0 {
            (sorted[n / 2 - 1] + sorted[n / 2]) / 2.0
        } else {
            sorted[n / 2]
        };

        let variance = click_delays.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / n as f64;
        let std_dev = variance.sqrt();

        (mean, median, std_dev, n)
    }

    fn draw_key_box(ui: &mut egui::Ui, label: &str, pressed: bool, size: f32) {
        let (rect, _response) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());

        let bg_color = if pressed {
            Color32::from_rgb(100, 180, 100)
        } else {
            Color32::from_rgb(60, 60, 60)
        };

        let stroke_color = if pressed {
            Color32::from_rgb(150, 255, 150)
        } else {
            Color32::from_rgb(100, 100, 100)
        };

        ui.painter().rect(
            rect,
            Rounding::same(4.0),
            bg_color,
            Stroke::new(2.0, stroke_color),
        );

        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            label,
            egui::FontId::proportional(size * 0.5),
            Color32::WHITE,
        );
    }

    fn draw_mouse_button(ui: &mut egui::Ui, label: &str, pressed: bool, width: f32, height: f32) {
        let (rect, _response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());

        let bg_color = if pressed {
            Color32::from_rgb(180, 100, 100)
        } else {
            Color32::from_rgb(60, 60, 60)
        };

        let stroke_color = if pressed {
            Color32::from_rgb(255, 150, 150)
        } else {
            Color32::from_rgb(100, 100, 100)
        };

        ui.painter().rect(
            rect,
            Rounding::same(4.0),
            bg_color,
            Stroke::new(2.0, stroke_color),
        );

        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            label,
            egui::FontId::proportional(height * 0.4),
            Color32::WHITE,
        );
    }

    fn draw_scrolling_timeline(&self, ui: &mut egui::Ui) {
        let now = Instant::now();
        let available_width = ui.available_width() - 40.0;
        let height = 80.0;

        let (rect, _response) = ui.allocate_exact_size(
            Vec2::new(available_width + 40.0, height),
            Sense::hover(),
        );

        let painter = ui.painter();

        // Background
        painter.rect_filled(rect, Rounding::same(4.0), Color32::from_rgb(25, 25, 25));

        // Labels on left
        let a_y = rect.top() + 20.0;
        let mid_y = rect.top() + 40.0;  // Middle row for clicks
        let d_y = rect.top() + 60.0;

        painter.text(
            Pos2::new(rect.left() + 5.0, a_y),
            egui::Align2::LEFT_CENTER,
            "A",
            egui::FontId::proportional(12.0),
            Color32::from_rgb(100, 180, 100),
        );
        painter.text(
            Pos2::new(rect.left() + 5.0, d_y),
            egui::Align2::LEFT_CENTER,
            "D",
            egui::FontId::proportional(12.0),
            Color32::from_rgb(100, 140, 200),
        );

        let timeline_left = rect.left() + 25.0;
        let timeline_right = rect.right() - 10.0;
        let timeline_width = timeline_right - timeline_left;

        // Timeline shows [now - window_ms, now]
        // Right edge = now, left edge = now - window_ms
        let window_ms = self.timeline_window_ms;
        let pixels_per_ms = timeline_width as f64 / window_ms;

        // Draw grid lines every 500ms
        for i in 0..((window_ms / 500.0) as i32 + 1) {
            let ms_from_now = i as f64 * 500.0;
            let x = timeline_right - (ms_from_now * pixels_per_ms) as f32;
            if x >= timeline_left {
                painter.line_segment(
                    [Pos2::new(x, rect.top() + 10.0), Pos2::new(x, rect.bottom() - 5.0)],
                    Stroke::new(1.0, Color32::from_rgb(50, 50, 50)),
                );
                // Label
                painter.text(
                    Pos2::new(x, rect.top() + 5.0),
                    egui::Align2::CENTER_TOP,
                    &format!("-{}ms", ms_from_now as i32),
                    egui::FontId::proportional(8.0),
                    Color32::from_rgb(80, 80, 80),
                );
            }
        }

        // Draw "now" line at right edge
        painter.line_segment(
            [Pos2::new(timeline_right, rect.top() + 10.0), Pos2::new(timeline_right, rect.bottom() - 5.0)],
            Stroke::new(2.0, Color32::from_rgb(255, 255, 100)),
        );

        // Process events to find A and D bars, and analyze clicks
        let mut a_bars: Vec<(f64, f64)> = Vec::new(); // (start_ms_from_now, end_ms_from_now)
        let mut d_bars: Vec<(f64, f64)> = Vec::new();
        let mut clicks: Vec<(f64, bool)> = Vec::new(); // (ms_from_now, is_good_click)

        let mut a_start: Option<Instant> = None;
        let mut d_start: Option<Instant> = None;
        let mut last_direction: Option<bool> = None; // true = A, false = D
        let mut last_release: Option<Instant> = None;

        for event in &self.events {
            let ms_from_now = now.duration_since(event.timestamp).as_secs_f64() * 1000.0;
            if ms_from_now > window_ms {
                // Still process to track state, but don't add bars
                match event.event_type {
                    EventType::APress => { a_start = Some(event.timestamp); }
                    EventType::ARelease => { a_start = None; last_direction = Some(true); last_release = Some(event.timestamp); }
                    EventType::DPress => { d_start = Some(event.timestamp); }
                    EventType::DRelease => { d_start = None; last_direction = Some(false); last_release = Some(event.timestamp); }
                    EventType::Click => {}
                }
                continue;
            }

            match event.event_type {
                EventType::APress => {
                    a_start = Some(event.timestamp);
                }
                EventType::ARelease => {
                    if let Some(start) = a_start {
                        let start_ms = now.duration_since(start).as_secs_f64() * 1000.0;
                        let end_ms = ms_from_now;
                        a_bars.push((start_ms, end_ms));
                    }
                    a_start = None;
                    last_direction = Some(true); // Was moving with A
                    last_release = Some(event.timestamp);
                }
                EventType::DPress => {
                    d_start = Some(event.timestamp);
                }
                EventType::DRelease => {
                    if let Some(start) = d_start {
                        let start_ms = now.duration_since(start).as_secs_f64() * 1000.0;
                        let end_ms = ms_from_now;
                        d_bars.push((start_ms, end_ms));
                    }
                    d_start = None;
                    last_direction = Some(false); // Was moving with D
                    last_release = Some(event.timestamp);
                }
                EventType::Click => {
                    // Determine if this is a good click (deadzone)
                    let a_held = a_start.is_some();
                    let d_held = d_start.is_some();

                    let is_good = if !a_held && !d_held {
                        // No movement - good click
                        true
                    } else if a_held && !d_held {
                        // A is held - check if it's a valid counter-strafe from D
                        if let (Some(a_press), Some(last_dir), Some(last_rel)) = (a_start, last_direction, last_release) {
                            // Must be opposite direction AND opposite released within 100ms of this press
                            let ms_since_opposite_release = a_press.duration_since(last_rel).as_secs_f64() * 1000.0;
                            if !last_dir && ms_since_opposite_release <= 100.0 {
                                // Valid counter-strafe, check click timing
                                let ms_since_press = event.timestamp.duration_since(a_press).as_secs_f64() * 1000.0;
                                ms_since_press >= 20.0 && ms_since_press <= 100.0
                            } else {
                                false // Not a valid counter-strafe
                            }
                        } else {
                            false
                        }
                    } else if d_held && !a_held {
                        // D is held - check if it's a valid counter-strafe from A
                        if let (Some(d_press), Some(last_dir), Some(last_rel)) = (d_start, last_direction, last_release) {
                            // Must be opposite direction AND opposite released within 100ms of this press
                            let ms_since_opposite_release = d_press.duration_since(last_rel).as_secs_f64() * 1000.0;
                            if last_dir && ms_since_opposite_release <= 100.0 {
                                // Valid counter-strafe, check click timing
                                let ms_since_press = event.timestamp.duration_since(d_press).as_secs_f64() * 1000.0;
                                ms_since_press >= 20.0 && ms_since_press <= 100.0
                            } else {
                                false // Not a valid counter-strafe
                            }
                        } else {
                            false
                        }
                    } else {
                        // Both held - not good
                        false
                    };

                    clicks.push((ms_from_now, is_good));
                }
            }
        }

        // If key is currently held, draw bar to now
        if let Some(start) = a_start {
            let start_ms = now.duration_since(start).as_secs_f64() * 1000.0;
            if start_ms <= window_ms {
                a_bars.push((start_ms, 0.0));
            }
        }
        if let Some(start) = d_start {
            let start_ms = now.duration_since(start).as_secs_f64() * 1000.0;
            if start_ms <= window_ms {
                d_bars.push((start_ms, 0.0));
            }
        }

        // Draw A bars
        for (start_ms, end_ms) in &a_bars {
            let x_start = timeline_right - (*start_ms * pixels_per_ms) as f32;
            let x_end = timeline_right - (*end_ms * pixels_per_ms) as f32;
            let bar_rect = Rect::from_min_max(
                Pos2::new(x_start.max(timeline_left), a_y - 6.0),
                Pos2::new(x_end.min(timeline_right), a_y + 6.0),
            );
            let color = if *end_ms == 0.0 {
                Color32::from_rgb(120, 220, 120) // Currently held
            } else {
                Color32::from_rgb(80, 160, 80)
            };
            painter.rect_filled(bar_rect, Rounding::same(2.0), color);
        }

        // Draw D bars
        for (start_ms, end_ms) in &d_bars {
            let x_start = timeline_right - (*start_ms * pixels_per_ms) as f32;
            let x_end = timeline_right - (*end_ms * pixels_per_ms) as f32;
            let bar_rect = Rect::from_min_max(
                Pos2::new(x_start.max(timeline_left), d_y - 6.0),
                Pos2::new(x_end.min(timeline_right), d_y + 6.0),
            );
            let color = if *end_ms == 0.0 {
                Color32::from_rgb(120, 180, 240)
            } else {
                Color32::from_rgb(80, 130, 200)
            };
            painter.rect_filled(bar_rect, Rounding::same(2.0), color);
        }

        // Draw clicks - position based on whether click falls within A or D bar
        // Color based on whether it's a good (deadzone) click or bad click
        for (ms_from_now, is_good) in &clicks {
            let x = timeline_right - (*ms_from_now * pixels_per_ms) as f32;
            if x >= timeline_left {
                // Check if click falls within an A bar (start_ms >= click >= end_ms, since time flows backward)
                let in_a_bar = a_bars.iter().any(|(start_ms, end_ms)| {
                    *ms_from_now <= *start_ms && *ms_from_now >= *end_ms
                });
                // Check if click falls within a D bar
                let in_d_bar = d_bars.iter().any(|(start_ms, end_ms)| {
                    *ms_from_now <= *start_ms && *ms_from_now >= *end_ms
                });

                let click_draw_y = if in_a_bar {
                    a_y  // Draw on A bar
                } else if in_d_bar {
                    d_y  // Draw on D bar
                } else {
                    mid_y  // Draw in middle
                };

                // Green = good deadzone click, Red = bad click
                let click_color = if *is_good {
                    Color32::from_rgb(80, 255, 80)  // Green for good
                } else {
                    Color32::from_rgb(255, 80, 80)  // Red for bad
                };

                painter.circle_filled(Pos2::new(x, click_draw_y), 5.0, click_color);
                painter.circle_stroke(Pos2::new(x, click_draw_y), 5.0, Stroke::new(1.0, Color32::WHITE));
            }
        }
    }

    fn draw_timeline(&self, ui: &mut egui::Ui) {
        let now = Instant::now();
        let available_width = ui.available_width() - 60.0;
        let band_height = 30.0;
        let row_spacing = 8.0;
        let row_height = band_height + row_spacing;
        let num_sequences = self.sequences.len().min(20);
        // Add extra space for live row
        let total_height = (num_sequences as f32 * row_height) + 80.0;

        let (rect, _response) = ui.allocate_exact_size(
            Vec2::new(available_width + 60.0, total_height.max(140.0)),
            Sense::hover(),
        );

        let painter = ui.painter();

        // Background
        painter.rect_filled(rect, Rounding::same(4.0), Color32::from_rgb(30, 30, 30));

        // Labels
        painter.text(
            Pos2::new(rect.left() + 5.0, rect.top() + 15.0),
            egui::Align2::LEFT_CENTER,
            "A",
            egui::FontId::proportional(14.0),
            Color32::from_rgb(100, 180, 100),
        );
        painter.text(
            Pos2::new(rect.left() + 5.0, rect.top() + 35.0),
            egui::Align2::LEFT_CENTER,
            "D",
            egui::FontId::proportional(14.0),
            Color32::from_rgb(100, 140, 200),
        );

        // Time scale indicator
        painter.text(
            Pos2::new(rect.right() - 5.0, rect.top() + 15.0),
            egui::Align2::RIGHT_CENTER,
            &format!("{}ms", self.timeline_scale_ms as i32),
            egui::FontId::proportional(12.0),
            Color32::GRAY,
        );

        let timeline_left = rect.left() + 30.0;
        let timeline_width = available_width - 30.0;
        let pixels_per_ms = timeline_width / self.timeline_scale_ms as f32;

        // Draw LIVE indicator
        painter.text(
            Pos2::new(rect.left() + 5.0, rect.top() + 55.0),
            egui::Align2::LEFT_CENTER,
            "LIVE",
            egui::FontId::proportional(10.0),
            Color32::from_rgb(255, 100, 100),
        );

        // Live A and D bars - positioned relative to sequence start
        let live_a_y = rect.top() + 48.0;
        let live_d_y = rect.top() + 60.0;

        if let Some(seq_start) = self.timestamps.sequence_start {
            // Draw A bar if we have a press
            if let Some(a_press) = self.timestamps.a_press {
                let start_offset = a_press.duration_since(seq_start).as_secs_f64() * 1000.0;
                let end_time = if let Some(a_release) = self.timestamps.a_release {
                    a_release.duration_since(seq_start).as_secs_f64() * 1000.0
                } else if self.keys.a {
                    now.duration_since(seq_start).as_secs_f64() * 1000.0
                } else {
                    start_offset // Zero width if released but no release timestamp
                };
                let duration = end_time - start_offset;

                let a_x = timeline_left + (start_offset as f32 * pixels_per_ms);
                let a_width = (duration as f32 * pixels_per_ms).min(timeline_width - (start_offset as f32 * pixels_per_ms));

                if a_width > 0.0 {
                    let a_rect = Rect::from_min_size(
                        Pos2::new(a_x, live_a_y),
                        Vec2::new(a_width.max(2.0), band_height * 0.35),
                    );
                    let color = if self.keys.a {
                        Color32::from_rgb(120, 200, 120)
                    } else {
                        Color32::from_rgb(80, 150, 80)
                    };
                    painter.rect_filled(a_rect, Rounding::same(2.0), color);
                }
            }

            // Draw D bar if we have a press
            if let Some(d_press) = self.timestamps.d_press {
                let start_offset = d_press.duration_since(seq_start).as_secs_f64() * 1000.0;
                let end_time = if let Some(d_release) = self.timestamps.d_release {
                    d_release.duration_since(seq_start).as_secs_f64() * 1000.0
                } else if self.keys.d {
                    now.duration_since(seq_start).as_secs_f64() * 1000.0
                } else {
                    start_offset
                };
                let duration = end_time - start_offset;

                let d_x = timeline_left + (start_offset as f32 * pixels_per_ms);
                let d_width = (duration as f32 * pixels_per_ms).min(timeline_width - (start_offset as f32 * pixels_per_ms));

                if d_width > 0.0 {
                    let d_rect = Rect::from_min_size(
                        Pos2::new(d_x, live_d_y),
                        Vec2::new(d_width.max(2.0), band_height * 0.35),
                    );
                    let color = if self.keys.d {
                        Color32::from_rgb(120, 160, 220)
                    } else {
                        Color32::from_rgb(80, 120, 180)
                    };
                    painter.rect_filled(d_rect, Rounding::same(2.0), color);
                }
            }
        }

        // Separator line between live and history
        painter.line_segment(
            [
                Pos2::new(timeline_left, rect.top() + 78.0),
                Pos2::new(rect.right() - 10.0, rect.top() + 78.0),
            ],
            Stroke::new(1.0, Color32::from_rgb(60, 60, 60)),
        );

        // Draw perfect zone indicator (vertical band at 0-perfect_window)
        let perfect_zone_width = self.perfect_window_ms as f32 * pixels_per_ms;
        painter.rect_filled(
            Rect::from_min_size(
                Pos2::new(timeline_left, rect.top() + 85.0),
                Vec2::new(perfect_zone_width, total_height - 90.0),
            ),
            Rounding::ZERO,
            Color32::from_rgba_unmultiplied(100, 200, 100, 30),
        );

        // Draw each sequence
        for (i, seq) in self.sequences.iter().rev().take(20).enumerate() {
            let y_base = rect.top() + 85.0 + (i as f32 * row_height);
            let a_y = y_base;
            let d_y = y_base + band_height * 0.5;

            match seq.direction {
                Direction::Left => {
                    // A->D sequence: A bar first (going left from 0), D bar after (going right from 0)
                    let a_width = (seq.initial_duration as f32 * pixels_per_ms).min(timeline_width * 0.4);
                    let d_width = (seq.counter_duration as f32 * pixels_per_ms).min(timeline_width * 0.6);

                    // A bar (initial strafe)
                    let a_rect = Rect::from_min_size(
                        Pos2::new(timeline_left, a_y),
                        Vec2::new(a_width, band_height * 0.4),
                    );
                    painter.rect_filled(a_rect, Rounding::same(2.0), Color32::from_rgb(80, 150, 80));

                    // D bar (after counter-strafe)
                    let d_start = timeline_left + a_width + (seq.counter_strafe_delay as f32 * pixels_per_ms);
                    let d_rect = Rect::from_min_size(
                        Pos2::new(d_start, d_y),
                        Vec2::new(d_width, band_height * 0.4),
                    );
                    painter.rect_filled(d_rect, Rounding::same(2.0), Color32::from_rgb(80, 120, 180));

                    // Click marker (red circle on D bar)
                    let click_x = d_start + (seq.click_delay as f32 * pixels_per_ms);
                    let click_y = d_y + band_height * 0.2;
                    let is_perfect = seq.click_delay <= self.perfect_window_ms;
                    let click_color = if is_perfect {
                        Color32::from_rgb(100, 255, 100)
                    } else {
                        Color32::from_rgb(255, 80, 80)
                    };
                    painter.circle_filled(Pos2::new(click_x, click_y), 5.0, click_color);
                    painter.circle_stroke(Pos2::new(click_x, click_y), 5.0, Stroke::new(1.0, Color32::WHITE));
                }
                Direction::Right => {
                    // D->A sequence: D bar first, A bar after
                    let d_width = (seq.initial_duration as f32 * pixels_per_ms).min(timeline_width * 0.4);
                    let a_width = (seq.counter_duration as f32 * pixels_per_ms).min(timeline_width * 0.6);

                    // D bar (initial)
                    let d_rect = Rect::from_min_size(
                        Pos2::new(timeline_left, d_y),
                        Vec2::new(d_width, band_height * 0.4),
                    );
                    painter.rect_filled(d_rect, Rounding::same(2.0), Color32::from_rgb(80, 120, 180));

                    // A bar (counter-strafe)
                    let a_start = timeline_left + d_width + (seq.counter_strafe_delay as f32 * pixels_per_ms);
                    let a_rect = Rect::from_min_size(
                        Pos2::new(a_start, a_y),
                        Vec2::new(a_width, band_height * 0.4),
                    );
                    painter.rect_filled(a_rect, Rounding::same(2.0), Color32::from_rgb(80, 150, 80));

                    // Click marker (red circle on A bar)
                    let click_x = a_start + (seq.click_delay as f32 * pixels_per_ms);
                    let click_y = a_y + band_height * 0.2;
                    let is_perfect = seq.click_delay <= self.perfect_window_ms;
                    let click_color = if is_perfect {
                        Color32::from_rgb(100, 255, 100)
                    } else {
                        Color32::from_rgb(255, 80, 80)
                    };
                    painter.circle_filled(Pos2::new(click_x, click_y), 5.0, click_color);
                    painter.circle_stroke(Pos2::new(click_x, click_y), 5.0, Stroke::new(1.0, Color32::WHITE));
                }
            }
        }

        if self.sequences.is_empty() {
            painter.text(
                Pos2::new(rect.center().x, rect.top() + 110.0),
                egui::Align2::CENTER_CENTER,
                "Complete a sequence: A → D → Click (or D → A → Click)",
                egui::FontId::proportional(12.0),
                Color32::GRAY,
            );
        }
    }
}

impl eframe::App for StrafeApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // ESC to quit
        ctx.input(|i| {
            if i.key_pressed(Key::Escape) {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        });

        self.process_inputs(ctx);

        ctx.request_repaint();

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("Strafe Practice Tool");
            ui.separator();

            // WASD Display
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label("Keyboard");
                    let key_size = 50.0;

                    ui.horizontal(|ui| {
                        ui.add_space(key_size + 4.0);
                        Self::draw_key_box(ui, "W", self.keys.w, key_size);
                    });

                    ui.horizontal(|ui| {
                        Self::draw_key_box(ui, "A", self.keys.a, key_size);
                        Self::draw_key_box(ui, "S", self.keys.s, key_size);
                        Self::draw_key_box(ui, "D", self.keys.d, key_size);
                    });
                });

                ui.add_space(40.0);

                ui.vertical(|ui| {
                    ui.label("Mouse");
                    ui.horizontal(|ui| {
                        Self::draw_mouse_button(ui, "LMB", self.keys.lmb, 50.0, 70.0);
                        ui.add_space(4.0);
                        Self::draw_mouse_button(ui, "RMB", self.keys.rmb, 50.0, 70.0);
                    });
                });

                ui.add_space(40.0);

                // Last sequence info (compact)
                if let Some(seq) = &self.last_sequence {
                    ui.vertical(|ui| {
                        let dir_str = match seq.direction {
                            Direction::Left => "A → D → Click",
                            Direction::Right => "D → A → Click",
                        };
                        ui.label(RichText::new(dir_str).strong());

                        let is_perfect = seq.click_delay <= self.perfect_window_ms;
                        let click_text = format!("{:.1}ms", seq.click_delay);
                        let click_color = if is_perfect {
                            Color32::from_rgb(100, 255, 100)
                        } else {
                            Color32::from_rgb(255, 200, 100)
                        };
                        ui.horizontal(|ui| {
                            ui.label("Click:");
                            ui.label(RichText::new(click_text).color(click_color).strong());
                            if is_perfect {
                                ui.label(RichText::new("✓").color(click_color));
                            }
                        });
                    });
                }
            });

            ui.separator();

            // Scrolling timeline (live view of last N seconds)
            ui.heading("Live Timeline");
            ui.horizontal(|ui| {
                ui.label("Window:");
                ui.add(egui::Slider::new(&mut self.timeline_window_ms, 500.0..=5000.0).suffix("ms"));
            });
            self.draw_scrolling_timeline(ui);

            ui.separator();

            // Sequence history
            ui.heading("Sequence History (A=green, D=blue, click=circle)");
            ui.horizontal(|ui| {
                ui.label("Scale:");
                ui.add(egui::Slider::new(&mut self.timeline_scale_ms, 100.0..=1000.0).suffix("ms"));
            });

            egui::ScrollArea::vertical()
                .max_height(200.0)
                .show(ui, |ui| {
                    self.draw_timeline(ui);
                });

            ui.separator();

            // Statistics
            ui.heading("Statistics");
            let (mean, median, std_dev, n) = self.get_stats();
            if n > 0 {
                ui.horizontal(|ui| {
                    ui.label(format!("Mean: {:.1}ms", mean));
                    ui.separator();
                    ui.label(format!("Median: {:.1}ms", median));
                    ui.separator();
                    ui.label(format!("Std Dev: {:.1}ms", std_dev));
                    ui.separator();
                    ui.label(format!("Count: {}", n));
                });

                let perfect_count = self
                    .sequences
                    .iter()
                    .filter(|s| s.click_delay <= self.perfect_window_ms)
                    .count();
                let perfect_pct = (perfect_count as f64 / n as f64) * 100.0;
                ui.label(format!(
                    "Perfect shots (≤{:.0}ms): {} ({:.1}%)",
                    self.perfect_window_ms, perfect_count, perfect_pct
                ));
            } else {
                ui.label("No data recorded");
            }

            ui.separator();

            // Settings
            ui.collapsing("Settings", |ui| {
                ui.horizontal(|ui| {
                    ui.label("Perfect window (ms):");
                    ui.add(egui::Slider::new(&mut self.perfect_window_ms, 10.0..=100.0));
                });

                if ui.button("Clear Data").clicked() {
                    self.sequences.clear();
                    self.last_sequence = None;
                }
            });
        });
    }
}
