//! Động cơ Auto Swarm Click siêu nhẹ & chính xác cao (Win32 SendInput)
//! Hỗ trợ chỉnh CPS, Jitter ngẫu nhiên tự nhiên, chọn nút chuột, Hold/Toggle và dừng khẩn cấp.

use rand::Rng;
use std::sync::{
    atomic::{AtomicBool, AtomicU64, Ordering},
    Arc, Mutex,
};
use std::thread;
use std::time::{Duration, Instant};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, SendInput, INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_LEFTDOWN,
    MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, MOUSEEVENTF_RIGHTDOWN,
    MOUSEEVENTF_RIGHTUP, MOUSEINPUT, VK_ESCAPE, VK_F6, VK_F8,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClickButton {
    Left,
    Right,
    Middle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TriggerMode {
    Toggle, // Bấm phím nóng để Bật / Tắt
    Hold,   // Giữ phím nóng để bắn click liên tục
}

#[derive(Debug, Clone)]
pub struct SwarmClickConfig {
    pub armed: bool,          // Cho phép lắng nghe phím nóng
    pub cps: f32,             // Clicks per second (1.0 .. 100.0)
    pub jitter_ms: u32,       // Độ lệch ngẫu nhiên +- ms
    pub button: ClickButton,  // Trái / Phải / Giữa
    pub mode: TriggerMode,    // Toggle / Hold
    pub hotkey_vk: i32,       // Mặc định F6 (0x75)
}

impl Default for SwarmClickConfig {
    fn default() -> Self {
        Self {
            armed: false,
            cps: 15.0,
            jitter_ms: 4,
            button: ClickButton::Left,
            mode: TriggerMode::Toggle,
            hotkey_vk: VK_F6 as i32,
        }
    }
}

pub struct SwarmClickEngine {
    pub config: Arc<Mutex<SwarmClickConfig>>,
    pub active: Arc<AtomicBool>,
    pub total_clicks: Arc<AtomicU64>,
    stop_signal: Arc<AtomicBool>,
}

impl SwarmClickEngine {
    pub fn start() -> Self {
        let config = Arc::new(Mutex::new(SwarmClickConfig::default()));
        let active = Arc::new(AtomicBool::new(false));
        let total_clicks = Arc::new(AtomicU64::new(0));
        let stop_signal = Arc::new(AtomicBool::new(false));

        let cfg_clone = Arc::clone(&config);
        let act_clone = Arc::clone(&active);
        let cnt_clone = Arc::clone(&total_clicks);
        let stop_clone = Arc::clone(&stop_signal);

        thread::spawn(move || {
            let mut prev_hotkey_down = false;
            let mut rng = rand::rng();
            let mut next_click = Instant::now();

            while !stop_clone.load(Ordering::Relaxed) {
                let cfg = cfg_clone.lock().unwrap().clone();

                // Phím dừng khẩn cấp: ESC hoặc F8 luôn tắt Auto Click ngay lập tức
                let panic_down = unsafe {
                    (GetAsyncKeyState(VK_ESCAPE as i32) as u16 & 0x8000) != 0
                        || (GetAsyncKeyState(VK_F8 as i32) as u16 & 0x8000) != 0
                };
                if panic_down && act_clone.load(Ordering::Relaxed) {
                    act_clone.store(false, Ordering::Relaxed);
                }

                if !cfg.armed {
                    act_clone.store(false, Ordering::Relaxed);
                    prev_hotkey_down = false;
                    thread::sleep(Duration::from_millis(25));
                    continue;
                }

                let hotkey_down =
                    unsafe { (GetAsyncKeyState(cfg.hotkey_vk) as u16 & 0x8000) != 0 };

                match cfg.mode {
                    TriggerMode::Toggle => {
                        if hotkey_down && !prev_hotkey_down {
                            let cur = act_clone.load(Ordering::Relaxed);
                            act_clone.store(!cur, Ordering::Relaxed);
                            next_click = Instant::now();
                        }
                    }
                    TriggerMode::Hold => {
                        act_clone.store(hotkey_down, Ordering::Relaxed);
                    }
                }
                prev_hotkey_down = hotkey_down;

                if act_clone.load(Ordering::Relaxed) {
                    let now = Instant::now();
                    if now >= next_click {
                        send_mouse_click(cfg.button);
                        cnt_clone.fetch_add(1, Ordering::Relaxed);

                        let base_ms = (1000.0 / cfg.cps.clamp(1.0, 120.0)) as i64;
                        let jitter = if cfg.jitter_ms > 0 {
                            rng.random_range(-(cfg.jitter_ms as i64)..=(cfg.jitter_ms as i64))
                        } else {
                            0
                        };
                        let delay_ms = (base_ms + jitter).max(4) as u64;
                        next_click = now + Duration::from_millis(delay_ms);
                    }
                    thread::sleep(Duration::from_millis(1));
                } else {
                    thread::sleep(Duration::from_millis(12));
                }
            }
        });

        Self {
            config,
            active,
            total_clicks,
            stop_signal,
        }
    }
}

impl Drop for SwarmClickEngine {
    fn drop(&mut self) {
        self.active.store(false, Ordering::Relaxed);
        self.stop_signal.store(true, Ordering::Relaxed);
    }
}

fn send_mouse_click(button: ClickButton) {
    let (down_flag, up_flag) = match button {
        ClickButton::Left => (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP),
        ClickButton::Right => (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP),
        ClickButton::Middle => (MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP),
    };

    let inputs = [
        INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT {
                    dx: 0,
                    dy: 0,
                    mouseData: 0,
                    dwFlags: down_flag,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        },
        INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT {
                    dx: 0,
                    dy: 0,
                    mouseData: 0,
                    dwFlags: up_flag,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        },
    ];

    unsafe {
        SendInput(2, inputs.as_ptr(), std::mem::size_of::<INPUT>() as i32);
    }
}
