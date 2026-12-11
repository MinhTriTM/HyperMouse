# HyperMouse — Tiện ích bổ sung chuẩn RustyFiles cho chuột Lenovo Legion M6X

**HyperMouse** là ứng dụng native viết bằng **Rust** siêu nhẹ, đồng bộ giao diện kính mờ **Mica / Dark / Accent** trực tiếp từ `%APPDATA%\rustyfiles\settings.toml`, thay thế hoàn toàn phần mềm *Legion Edge for M6X series* và bổ sung các công cụ chuột nâng cao.

## Tính năng nổi bật

- **Điều khiển phần cứng Lenovo Legion M6X (USB & 2.4G Wireless — `VID 0x17EF`, `MI_02`)**:
  - Hỗ trợ **M6X SE**, **M6X S**, **M6X L**.
  - Đọc `% pin` realtime & trạng thái sạc.
  - Tinh chỉnh **6 nấc DPI** (100–8000 / 12000 DPI), **Polling Rate** (125 / 250 / 500 / 1000 Hz), **LOD (1mm / 2mm)**, **Debounce (2–20 ms)** và **Sleep Timer**.
  - *An toàn tuyệt đối*: Không tích hợp lệnh Flash Firmware.
- **Auto Swarm Click**:
  - Chỉnh tốc độ `1 – 100 CPS`, độ lệch ngẫu nhiên (`Jitter +- ms`), chọn nút Trái / Phải / Giữa.
  - Hỗ trợ chế độ `Toggle` (bấm `F6` bật/tắt) hoặc `Hold` (giữ `F6` bắn liên tục), dừng khẩn cấp mọi lúc bằng `ESC` hoặc `F8`.
- **Infinity Scroll (Cuộn chuột vô cực)**:
  - Tạo cảm giác cuộn Free-Spin siêu mượt 60–120Hz bằng phần mềm qua phím `F7` (Toggle hoặc Hold), đảo chiều nhanh lên/xuống.
- **Đo Polling Rate (Hz) & Kiểm tra Double-Click**:
  - Đo tần số phản hồi thực tế (Hz / Peak Hz), tốc độ click (CPS) và phát hiện lỗi double-click `< 80ms`.
- **Siêu nhẹ & Đóng là sạch RAM**:
  - 1 file `.exe` duy nhất, đọc theme live từ RustyFiles, bấm `X` thoát sạch 100% tiến trình và gỡ toàn bộ hook ngay lập tức.

## Biên dịch từ mã nguồn

```bash
cargo build --release
```

File thực thi sau khi build nằm tại `target/release/hypermouse.exe`.
