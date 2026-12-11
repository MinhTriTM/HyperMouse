//! Động cơ Infinity Scroll (Cuộn chuột vô cực siêu mượt)
//! Hỗ trợ cuộn liên tục tốc độ cao (Free-Spin ảo) bằng phím nóng F7 (Toggle/Hold), đảo chiều nhanh và dừng khẩn cấp.

use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};
use std::thread;
use std::time::Duration;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, SendInput, INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_WHEEL, MOUSEINPUT,
    VK_ESCAPE, VK_F7, VK_F8,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScrollDirection {
    Down,
    Up,
}

#[derive(Debug, Clone)]
pub struct InfinityScrollConfig {
    pub armed: bool,
    pub speed: f32,                 // Tốc độ cuộn (1.0 .. 100.0)
    pub smoothness: u32,            // Độ mượt (sub-step mỗi khung hình)
    pub direction: ScrollDirection, // Xuống / Lên
    pub hold_mode: bool,            // true = giữ F7 để cuộn, false = bấm F7 bật/tắt
    pub hotkey_vk: i32,             // Mặc định F7 (0x76)
}

impl Default for InfinityScrollConfig {
    fn default() -> Self {
        Self {
            armed: false,
            speed: 28.0,
            smoothness: 4,
            direction: ScrollDirection::Down,
            hold_mode: false,
            hotkey_vk: VK_F7 as i32,
        }
    }
}

pub struct InfinityScrollEngine {
    pub config: Arc<Mutex<InfinityScrollConfig>>,
    pub active: Arc<AtomicBool>,
    stop_signal: Arc<AtomicBool>,
}

impl InfinityScrollEngine {
    pub fn start() -> Self {
        let config = Arc::new(Mutex::new(InfinityScrollConfig::default()));
        let active = Arc::new(AtomicBool::new(false));
        let stop_signal = Arc::new(AtomicBool::new(false));

        let cfg_clone = Arc::clone(&config);
        let act_clone = Arc::clone(&active);
        let stop_clone = Arc::clone(&stop_signal);

        thread::spawn(move || {
            let mut prev_down = false;

            while !stop_clone.load(Ordering::Relaxed) {
                let cfg = cfg_clone.lock().unwrap().clone();

                let panic_down = unsafe {
                    (GetAsyncKeyState(VK_ESCAPE as i32) as u16 & 0x8000) != 0
                        || (GetAsyncKeyState(VK_F8 as i32) as u16 & 0x8000) != 0
                };
                if panic_down && act_clone.load(Ordering::Relaxed) {
                    act_clone.store(false, Ordering::Relaxed);
                }

                if !cfg.armed {
                    act_clone.store(false, Ordering::Relaxed);
                    prev_down = false;
                    thread::sleep(Duration::from_millis(25));
                    continue;
                }

                let down = unsafe { (GetAsyncKeyState(cfg.hotkey_vk) as u16 & 0x8000) != 0 };
                if cfg.hold_mode {
                    act_clone.store(down, Ordering::Relaxed);
                } else if down && !prev_down {
                    let cur = act_clone.load(Ordering::Relaxed);
                    act_clone.store(!cur, Ordering::Relaxed);
                }
                prev_down = down;

                if act_clone.load(Ordering::Relaxed) {
                    // Gửi các bước cuộn nhỏ liên tục (micro-delta) tạo cảm giác Free-Spin siêu mượt 60-120Hz
                    let sign: i32 = match cfg.direction {
                        ScrollDirection::Down => -1,
                        ScrollDirection::Up => 1,
                    };
                    let delta = (cfg.speed.clamp(1.0, 100.0) * 3.0) as i32 * sign;
                    send_wheel_delta(delta);

                    let interval_ms = (20 / cfg.smoothness.clamp(1, 5)).max(4) as u64;
                    thread::sleep(Duration::from_millis(interval_ms));
                } else {
                    thread::sleep(Duration::from_millis(12));
                }
            }
        });

        Self {
            config,
            active,
            stop_signal,
        }
    }
}

impl Drop for InfinityScrollEngine {
    fn drop(&mut self) {
        self.active.store(false, Ordering::Relaxed);
        self.stop_signal.store(true, Ordering::Relaxed);
    }
}

fn send_wheel_delta(delta: i32) {
    let input = INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx: 0,
                dy: 0,
                mouseData: delta as u32,
                dwFlags: MOUSEEVENTF_WHEEL,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    };
    unsafe {
        SendInput(1, &input, std::mem::size_of::<INPUT>() as i32);
    }
}
