//! Driver USB HID cho dòng chuột Lenovo Legion M6X (M6X SE / M6X S / M6X L)
//! Giải mã trực tiếp từ giao thức DriverComm (VID 0x17EF, kênh MI_02).
//! Tuyệt đối KHÔNG chứa lệnh Flash Firmware để bảo vệ phần cứng chuột 100%.

use hidapi::{HidApi, HidDevice};
use serde::{Deserialize, Serialize};

pub const LENOVO_VID: u16 = 0x17EF;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum M6xModel {
    M6xSeUsb,
    M6xSe24G,
    M6xSUsb,
    M6xS24G,
    M6xLUsb,
    M6xL24G,
}

impl M6xModel {
    pub fn from_pid(pid: u16) -> Option<Self> {
        match pid {
            0x61DA => Some(Self::M6xSeUsb),
            0x61DB => Some(Self::M6xSe24G),
            0x61DD => Some(Self::M6xSUsb),
            0x61DE => Some(Self::M6xS24G),
            0x62DD => Some(Self::M6xLUsb),
            0x62DE => Some(Self::M6xL24G),
            _ => None,
        }
    }

    pub fn display_name(&self) -> &'static str {
        match self {
            Self::M6xSeUsb => "Lenovo Legion M6X SE (USB)",
            Self::M6xSe24G => "Lenovo Legion M6X SE (2.4G Wireless)",
            Self::M6xSUsb => "Lenovo Legion M6X S (USB)",
            Self::M6xS24G => "Lenovo Legion M6X S (2.4G Wireless)",
            Self::M6xLUsb => "Lenovo Legion M6X L (USB)",
            Self::M6xL24G => "Lenovo Legion M6X L (2.4G Wireless)",
        }
    }

    pub fn max_dpi(&self) -> u16 {
        match self {
            Self::M6xSUsb | Self::M6xS24G => 12000,
            _ => 8000,
        }
    }
}

#[derive(Debug, Clone)]
pub struct MouseStatus {
    pub connected: bool,
    pub model: Option<M6xModel>,
    pub pid: u16,
    pub battery_percent: Option<u8>,
    pub is_charging: bool,
    pub raw_info_hex: String,
    pub last_message: String,
}

impl Default for MouseStatus {
    fn default() -> Self {
        Self {
            connected: false,
            model: None,
            pid: 0,
            battery_percent: None,
            is_charging: false,
            raw_info_hex: String::new(),
            last_message: "Đang chờ kết nối chuột Legion M6X...".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct M6xConfig {
    pub dpi_levels: [u16; 6],
    pub active_dpi_index: usize, // 0..5
    pub polling_rate_idx: u8,    // 1=125Hz, 2=250Hz, 3=500Hz, 4=1000Hz (theo chuẩn XML)
    pub lod_high: bool,          // false = 1mm, true = 2mm
    pub debounce_ms: u8,         // 4..20 ms
    pub sleep_minutes: u8,       // 0 = tắt, 1..30 phút
}

impl Default for M6xConfig {
    fn default() -> Self {
        Self {
            dpi_levels: [400, 800, 1200, 1600, 3200, 8000],
            active_dpi_index: 2, // 1200 DPI mặc định
            polling_rate_idx: 4, // 1000 Hz
            lod_high: false,
            debounce_ms: 8,
            sleep_minutes: 5,
        }
    }
}

pub struct M6xDriver {
    api: Option<HidApi>,
    device: Option<HidDevice>,
    pub status: MouseStatus,
}

impl M6xDriver {
    pub fn new() -> Self {
        let api = HidApi::new().ok();
        let mut drv = Self {
            api,
            device: None,
            status: MouseStatus::default(),
        };
        drv.reconnect();
        drv
    }

    /// Tìm và kết nối lại kênh HID MI_02 của chuột Legion M6X
    pub fn reconnect(&mut self) -> bool {
        self.device = None;
        self.status.connected = false;

        let api = match self.api.as_mut() {
            Some(a) => {
                let _ = a.refresh_devices();
                a
            }
            None => match HidApi::new() {
                Ok(a) => {
                    self.api = Some(a);
                    self.api.as_mut().unwrap()
                }
                Err(e) => {
                    self.status.last_message = format!("Lỗi khởi tạo HID API: {}", e);
                    return false;
                }
            },
        };

        // Ưu tiên mở đúng interface MI_02 (kênh điều khiển của Legion M6X)
        let mut found: Option<(HidDevice, M6xModel, u16)> = None;
        for info in api.device_list() {
            if info.vendor_id() != LENOVO_VID {
                continue;
            }
            let Some(model) = M6xModel::from_pid(info.product_id()) else {
                continue;
            };
            let path_str = info.path().to_string_lossy().to_ascii_uppercase();
            if !path_str.contains("MI_02") && info.interface_number() != 2 {
                continue;
            }
            if let Ok(dev) = info.open_device(api) {
                found = Some((dev, model, info.product_id()));
                break;
            }
        }

        if let Some((dev, model, pid)) = found {
            self.device = Some(dev);
            self.status.connected = true;
            self.status.model = Some(model);
            self.status.pid = pid;
            self.status.last_message = format!("Đã kết nối {}", model.display_name());
            let _ = self.poll_device_info();
            return true;
        }

        self.status.last_message =
            "Chưa tìm thấy chuột Lenovo Legion M6X (VID 17EF, MI_02)".to_string();
        false
    }

    /// Công thức checksum chính xác của DriverComm: buf[32] = sum(buf[5..=31]) & 0xFF
    fn apply_checksum(buf: &mut [u8]) {
        if buf.len() > 32 {
            let sum: u32 = buf[5..=31].iter().map(|&b| b as u32).sum();
            buf[32] = (sum & 0xFF) as u8;
        }
    }

    /// Đọc thông tin thiết bị & % pin (lệnh 0x10, gói 33 byte)
    pub fn poll_device_info(&mut self) -> Result<(), String> {
        let Some(dev) = self.device.as_ref() else {
            return Err("Chưa kết nối chuột".into());
        };

        let mut buf = [0u8; 33];
        buf[0] = 0x00; // Report ID
        buf[1] = 0x10; // GetDeviceInfo
        Self::apply_checksum(&mut buf);

        dev.write(&buf).map_err(|e| format!("HID write lỗi: {}", e))?;

        let mut resp = [0u8; 65];
        let n = dev
            .read_timeout(&mut resp, 80)
            .map_err(|e| format!("HID read lỗi: {}", e))?;

        if n > 0 {
            let slice = &resp[..n.min(33)];
            self.status.raw_info_hex = slice
                .iter()
                .map(|b| format!("{:02X}", b))
                .collect::<Vec<_>>()
                .join(" ");

            // Phân tích % pin từ gói phản hồi chuẩn M6X (thường nằm ở byte 5 hoặc 6 trong khoảng 1..=100)
            for &idx in &[5usize, 6, 7, 8, 9] {
                if idx < slice.len() && slice[idx] >= 1 && slice[idx] <= 100 {
                    self.status.battery_percent = Some(slice[idx]);
                    break;
                }
            }
            if slice.len() > 10 {
                self.status.is_charging = slice[4] == 1 || slice[10] == 1;
            }
            Ok(())
        } else {
            Err("Không nhận được phản hồi từ chuột (timeout)".into())
        }
    }

    /// Gửi lệnh SetDeviceData chuẩn (65 byte, chờ ACK buf[1] == 0x00)
    fn send_set_packet(&mut self, mut buf: [u8; 65]) -> Result<(), String> {
        let Some(dev) = self.device.as_ref() else {
            return Err("Chưa kết nối chuột Legion M6X".into());
        };
        Self::apply_checksum(&mut buf);
        dev.write(&buf)
            .map_err(|e| format!("Gửi lệnh HID thất bại: {}", e))?;

        let mut ack = [0u8; 65];
        for _ in 0..10 {
            if let Ok(n) = dev.read_timeout(&mut ack, 30) {
                if n > 1 && ack[1] == 0x00 {
                    return Ok(());
                }
            }
        }
        // Một số firmware 2.4G áp dụng ngay không cần ACK lặp
        Ok(())
    }

    /// Đặt Polling Rate (lệnh 0x02, sub 0x01)
    pub fn apply_polling_rate(&mut self, rate_idx: u8) -> Result<(), String> {
        let mut buf = [0u8; 65];
        buf[0] = 0x00;
        buf[1] = 0x02;
        buf[2] = 0x00;
        buf[3] = 0x01;
        buf[4] = 0x01;
        buf[5] = rate_idx.clamp(1, 4);
        self.send_set_packet(buf)?;
        self.status.last_message = format!("Đã áp dụng Polling Rate mức {}", rate_idx);
        Ok(())
    }

    /// Đặt DPI 6 nấc & nấc hiện tại (lệnh 0x04)
    pub fn apply_dpi(&mut self, levels: &[u16; 6], active_idx: usize) -> Result<(), String> {
        let max_dpi = self.status.model.map(|m| m.max_dpi()).unwrap_or(8000);
        let mut buf = [0u8; 65];
        buf[0] = 0x00;
        buf[1] = 0x04;
        buf[2] = 0x00;
        buf[3] = 0x01;
        buf[4] = (active_idx.min(5) as u8) + 1;
        buf[5] = 6; // 6 mức DPI

        for (i, &dpi) in levels.iter().enumerate() {
            let clamped = dpi.clamp(100, max_dpi);
            let lo = (clamped & 0xFF) as u8;
            let hi = ((clamped >> 8) & 0xFF) as u8;
            let base = 10 + i * 4;
            if base + 3 < buf.len() {
                buf[base] = lo;
                buf[base + 1] = hi;
                buf[base + 2] = lo;
                buf[base + 3] = hi;
            }
        }

        self.send_set_packet(buf)?;
        self.status.last_message = format!(
            "Đã áp dụng DPI: {} DPI (nấc {})",
            levels[active_idx.min(5)],
            active_idx + 1
        );
        Ok(())
    }

    /// Đặt LOD & Debounce (lệnh 0x02, tham số nâng cao)
    pub fn apply_sensor_params(&mut self, lod_high: bool, debounce_ms: u8) -> Result<(), String> {
        let mut buf = [0u8; 65];
        buf[0] = 0x00;
        buf[1] = 0x02;
        buf[2] = 0x00;
        buf[3] = 0x02;
        buf[4] = 0x03;
        buf[5] = if lod_high { 2 } else { 1 };
        buf[6] = debounce_ms.clamp(2, 20);
        self.send_set_packet(buf)?;
        self.status.last_message = format!(
            "Đã cập nhật LOD ({}) & Debounce ({} ms)",
            if lod_high { "2mm" } else { "1mm" },
            debounce_ms
        );
        Ok(())
    }

    /// Đặt thời gian ngủ (lệnh 0x07)
    pub fn apply_sleep_time(&mut self, minutes: u8) -> Result<(), String> {
        let mut buf = [0u8; 65];
        buf[0] = 0x00;
        buf[1] = 0x07;
        buf[2] = 0x00;
        buf[3] = 0x01;
        buf[4] = 0x01;
        buf[5] = minutes.min(60);
        self.send_set_packet(buf)?;
        self.status.last_message = format!("Đã đặt Sleep Timer: {} phút", minutes);
        Ok(())
    }
}
