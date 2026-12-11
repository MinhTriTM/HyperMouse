//! Bộ kiểm thử chuột: đo Polling Rate (Hz) kèm lịch sử biểu đồ sóng, CPS và phát hiện Double-Click

use std::collections::VecDeque;
use std::time::{Duration, Instant};

pub struct MouseTester {
    move_timestamps: VecDeque<Instant>,
    click_timestamps: VecDeque<Instant>,
    last_click: Option<Instant>,
    last_sample: Instant,
    pub hz_history: VecDeque<u32>,
    pub current_hz: u32,
    pub peak_hz: u32,
    pub current_cps: f32,
    pub peak_cps: f32,
    pub double_click_warnings: u32,
    pub last_click_gap_ms: Option<u64>,
    pub total_test_clicks: u64,
}

impl Default for MouseTester {
    fn default() -> Self {
        let mut hz_history = VecDeque::with_capacity(64);
        for _ in 0..60 {
            hz_history.push_back(0);
        }
        Self {
            move_timestamps: VecDeque::with_capacity(2048),
            click_timestamps: VecDeque::with_capacity(256),
            last_click: None,
            last_sample: Instant::now(),
            hz_history,
            current_hz: 0,
            peak_hz: 0,
            current_cps: 0.0,
            peak_cps: 0.0,
            double_click_warnings: 0,
            last_click_gap_ms: None,
            total_test_clicks: 0,
        }
    }
}

impl MouseTester {
    pub fn record_move(&mut self) {
        let now = Instant::now();
        self.move_timestamps.push_back(now);
        self.prune_moves(now);
        self.current_hz = self.move_timestamps.len() as u32;
        if self.current_hz > self.peak_hz {
            self.peak_hz = self.current_hz;
        }
    }

    pub fn record_click(&mut self) {
        let now = Instant::now();
        self.total_test_clicks += 1;

        if let Some(prev) = self.last_click {
            let gap = now.duration_since(prev).as_millis() as u64;
            self.last_click_gap_ms = Some(gap);
            if gap > 0 && gap < 80 {
                self.double_click_warnings += 1;
            }
        }
        self.last_click = Some(now);

        self.click_timestamps.push_back(now);
        self.tick();
    }

    pub fn tick(&mut self) {
        let now = Instant::now();
        self.prune_moves(now);
        self.current_hz = self.move_timestamps.len() as u32;

        while let Some(&front) = self.click_timestamps.front() {
            if now.duration_since(front) > Duration::from_secs(1) {
                self.click_timestamps.pop_front();
            } else {
                break;
            }
        }
        self.current_cps = self.click_timestamps.len() as f32;
        if self.current_cps > self.peak_cps {
            self.peak_cps = self.current_cps;
        }

        if now.duration_since(self.last_sample) >= Duration::from_millis(80) {
            self.last_sample = now;
            if self.hz_history.len() >= 60 {
                self.hz_history.pop_front();
            }
            self.hz_history.push_back(self.current_hz);
        }
    }

    fn prune_moves(&mut self, now: Instant) {
        while let Some(&front) = self.move_timestamps.front() {
            if now.duration_since(front) > Duration::from_secs(1) {
                self.move_timestamps.pop_front();
            } else {
                break;
            }
        }
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }
}
