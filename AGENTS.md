---
description: Quy trình tự động kiểm thử, build release và khởi chạy lại viki.exe sau mỗi lần sửa mã nguồn hoặc assets.
---

# Quy trình sau mỗi lần chỉnh sửa `d:\viki`

Sau mỗi lần chỉnh sửa mã nguồn (`src/**`), cấu hình build (`Cargo.toml`, `Cargo.lock`, `build.rs`) hoặc dữ liệu (`assets/**`), luôn tự động thực hiện theo thứ tự:

1. Dừng tiến trình `viki.exe` đang chạy (nếu có):
   ```powershell
   Stop-Process -Name viki -Force -ErrorAction SilentlyContinue
   ```
2. Chạy kiểm thử:
   ```powershell
   cargo test --manifest-path d:\viki\Cargo.toml
   ```
   Chỉ tiếp tục build & chạy lại nếu `cargo test` thành công.
3. Build bản release mới:
   ```powershell
   cargo build --release --manifest-path d:\viki\Cargo.toml
   ```
4. Khởi chạy lại ứng dụng:
   ```powershell
   Start-Process -FilePath 'd:\viki\target\release\viki.exe'
   ```
5. Xác nhận `viki.exe` đang chạy (báo cáo ngắn gọn PID và thời điểm khởi chạy).
