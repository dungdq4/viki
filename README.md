<div align="center">
  <img src="assets/logo.png" alt="Viki IME Logo" width="128" height="128" />
  <h1>Viki IME</h1>
  <p><strong>Bộ gõ tiếng Việt hiện đại, siêu nhẹ và thông minh dành cho Windows 10/11 — viết bằng 100% Rust</strong></p>
</div>

---

## Giới thiệu

**Viki IME** là ứng dụng bộ gõ tiếng Việt hoạt động ở mức hệ thống trên Windows 10/11, được thiết kế với triết lý **nhanh như UniKey, an toàn bộ nhớ của Rust và tiện dụng theo phong cách hiện đại**. Toàn bộ ứng dụng đóng gói gọn trong **duy nhất 1 tệp `viki.exe` độc lập (~685 KB)**, không cần cài đặt thư viện phụ trợ, không mở cửa sổ Console đen và chiếm cực ít tài nguyên hệ thống.

---

## Tính năng nổi bật

### 1. Xử lý tiếng Việt chính xác & Tự nhiên
- **Bảng mã chuẩn:** Unicode dựng sẵn (**NFC**), tương thích mọi trình duyệt, IDE, bộ ứng dụng Office và phần mềm chat.
- **Đầy đủ 2 kiểu gõ phổ biến:** Hỗ trợ trọn vẹn **Telex** và **VNI**, chuyển đổi tức thì ngay trên khay hệ thống.
- **Gõ tự do (Free-order typing):** Thoải mái bỏ dấu thanh và dấu mũ/móc ở cuối âm tiết (ví dụ: `tieengs` → `tiếng`, `nguoiwf` → `người`, `dangd` → `đang`).
- **2 quy tắc đặt dấu thanh:** Hỗ trợ cả **kiểu cũ** (`oà`, `oá`, `uỷ`, `hoà`, `thuỷ`) và **kiểu mới** (`òa`, `óa`, `ủy`, `hòa`, `thủy`), đồng thời tự động đặt chuẩn khi có phụ âm cuối (`toán`, `hoàn`, `khoét`, `suýt`).
- **Xử lý trọn vẹn các cụm âm khó:** Phân biệt chính xác `gi` (`gì`, `gìn` vs `già`, `giữa`, `giường`), `qu` (`quả`, `quý`, `quơ`, `quốc`, `quỳnh`), `ngh` (`nghĩa`, `nghiêng`), chuẩn hóa thông minh `uơ` (`huơ`, `khuơ`, `thuở`) và `ươ` (`ươ`, `ước`, `thưởng`, `hươu`), cùng địa danh như `Đắk Lắk`.
- **Hoàn tác phím lặp & Sửa dấu linh hoạt:**
  - Gõ lặp phím dấu để khôi phục chữ gốc: `aa` → `â` (+ `a` → `aa`), `as` → `á` (+ `s` → `as`), `dd` → `đ` (+ `d` → `dd`), `w` → `ư` (+ `w` → `w`).
  - Xóa nhanh thanh điệu bằng phím `z` (Telex) hoặc `0` (VNI); chỉnh sửa mượt mà với `Backspace` (tự động dời lại vị trí dấu thanh khi xóa phụ âm cuối).
- **Bảo vệ từ tiếng Anh không bị biến dạng:** Tự động kiểm tra cấu trúc ngữ âm tiếng Việt để giữ nguyên các từ tiếng Anh và từ khóa lập trình khi đang bật chế độ Tiếng Việt (`test`, `issue`, `windows`, `rust`, `view`, `new`, `work`, `select`, `delete`, `offer`, `error`, `class`, `struct`, `function`...).

### 2. Bảng Gõ Tắt Thông Minh (Smart Snippets & Macros)
- **Tự động khớp chữ Hoa / Thường (Smart Case):**
  - Gõ chữ thường (`ko`, `vn`) → giữ nguyên mẫu gốc (`không`, `Việt Nam`).
  - Gõ viết hoa chữ đầu (`Ko`, `Dc`) → viết hoa chữ cái đầu (`Không`, `Được`).
  - Gõ toàn bộ chữ IN HOA (`KO`, `VN`, `TPHCM`) → tự chuyển toàn chuỗi sang IN HOA (`KHÔNG`, `VIỆT NAM`, `THÀNH PHỐ HỒ CHÍ MINH`).
- **Khớp tự nhiên từ viết tắt chứa chữ `đ`:** Định nghĩa `đc=được` (hoặc `đh=Đại học`), gõ `ddc` (Telex) hay `d9c` (VNI) đều tự động nhận diện và bung chính xác.
- **Biến động thời gian thực & Vị trí con trỏ thông minh:** Hỗ trợ chèn ngày giờ hiện tại, dữ liệu Clipboard, văn bản nhiều dòng và đặt sẵn con trỏ soạn thảo sau khi bung.
- **Gõ tắt cả khi tắt Tiếng Việt (`E`):** Cho phép gõ tiếng Anh/lập trình thuần túy mà vẫn tận dụng được bộ từ viết tắt cá nhân.
- **Trình quản lý giao diện Fluent 2 hiện đại:** Hỗ trợ tìm kiếm không dấu theo thời gian thực, dãy nút chèn biến 1 chạm, cảnh báo trùng âm tiết tiếng Việt và nhập trực tiếp tệp gõ tắt từ UniKey (`ukmacro.txt`).

### 3. Trải nghiệm Hệ thống Gọn nhẹ
- **Khay hệ thống (System Tray) trực quan:** Biểu tượng phím cơ 3D sắc nét chuẩn HiDPI — chữ **`V` đỏ san hô** khi bật Tiếng Việt, chữ **`E` xanh sapphire** khi chuyển sang Tiếng Anh.
- **Khởi động cùng Windows:** Bật/tắt tự khởi chạy khi đăng nhập Windows chỉ với 1 cú nhấp chuột (lưu trên `HKCU\...\Run`, không đòi quyền Admin).

---

## Đặc điểm Kiến trúc & Hiệu năng

| Đặc điểm | Thiết kế kỹ thuật trong Viki IME |
| :--- | :--- |
| **Kiến trúc 3 lớp rõ ràng** | **Core Engine** (`src/engine/` - thuần Rust, độc lập OS) ↔ **Windows Hook Layer** (`src/platform/` - Win32 API) ↔ **System Tray & Fluent UI** (`src/tray.rs`, `macro_window.rs`). |
| **Độ trễ siêu thấp (< 0.01 ms)** | Luồng `WH_KEYBOARD_LL` chạy vòng lặp thông điệp `GetMessageW` riêng biệt. Đồng bộ cấu hình & bảng gõ tắt bằng **Lock-free Atomics + Epoch-cached RCU** (0 khóa `Mutex` khi gõ phím, không thể xảy ra deadlock kể cả khi đang mở menu chuột phải). |
| **Chống nháy & Chống lặp vô hạn** | Tính toán chênh lệch tối thiểu (`Minimal Diff`) để chỉ xóa đúng phần ký tự thay đổi hoặc cho phím gốc đi thẳng qua (`PassThrough`). Lô `SendInput` nguyên tử được gắn chữ ký `dwExtraInfo = 0x56494B49` (`"VIKI"`) để Hook bỏ qua tuyệt đối. |
| **Hiển thị chuẩn 4K HiDPI** | Nhúng trực tiếp Application Manifest (`ComCtl32 v6` + `PerMonitorV2`) và icon đa tầng (`16px`–`256px`) vào PE Resource qua `build.rs` thuần Rust; giao diện GDI sử dụng kỹ thuật **Double-Buffering** chống nhấp nháy. |
| **Kiểm thử nghiêm ngặt** | Đi kèm bộ **38 Unit Tests** mô phỏng trình soạn thảo thực tế, bao phủ đầy đủ Telex, VNI, dấu cũ/mới, từ tiếng Anh, `Backspace`, gõ tắt thông minh và kiểm chứng hiệu năng. |

---

## Hướng dẫn sử dụng

### 1. Chuyển đổi chế độ & Phím tắt toàn cục
- **Click chuột trái** vào biểu tượng Viki dưới System Tray: Chuyển nhanh giữa **Tiếng Việt (`V`)** và **Tiếng Anh (`E`)**.
- **Phím tắt bàn phím:** Nhấn **`Ctrl + Shift`** (bấm và nhả không kèm phím thứ ba) hoặc **`Alt + Z`** để chuyển nhanh `V` ↔ `E`.
- **Click chuột phải** vào biểu tượng Viki dưới System Tray để mở menu cấu hình:
  - Chọn **`Kiểu gõ Telex`** hoặc **`Kiểu gõ VNI`**.
  - Bật/tắt **`Đặt dấu kiểu mới (òa, úy)`**.
  - Bật/tắt **`Bật gõ tắt (Macro)`**, **`Gõ tắt cả khi tắt tiếng Việt (E)`** hoặc mở **`Bảng gõ tắt...`**.
  - Bật/tắt **`Khởi động cùng Windows`**.
  - Chọn **`Thoát`** để gỡ Keyboard/Mouse Hook an toàn và đóng ứng dụng.

### 2. Sử dụng tính năng Gõ tắt (Smart Macros)
- **Cách kích hoạt:** Gõ từ viết tắt rồi nhấn **`Space`**, **`Enter`**, **`Tab`** hoặc các dấu câu kết thúc từ (`. , ; : ! ? ) ] }`).
- **Tạm bỏ qua gõ tắt 1 lần:** Nhấn **`Shift + Space`** ngay sau từ viết tắt để giữ nguyên chữ vừa gõ.
- **Thao tác nhanh trong cửa sổ *Bảng Gõ Tắt Thông Minh*:**
  - Nhập *Từ viết tắt* và *Nội dung thay thế* rồi nhấn **`Enter`** để lưu liên hoàn bằng bàn phím (`Tab` để chuyển ô, `Esc` để xóa nhanh ô nhập).
  - **Double-click** vào một dòng trong bảng để nạp lên sửa ngay; chọn dòng và nhấn phím **`Delete`** để xóa.
  - Nhập từ khóa không dấu vào ô **`🔍`** (ví dụ: `thanh pho`) để lọc tức thời danh sách từ tắt.
  - Nhấn **`Nhập file...`** để gộp danh sách từ tệp `ukmacro.txt` của UniKey (`từ_tắt:nội_dung`) hoặc tệp `.txt` khác (`từ_tắt=nội_dung`).
  - Dữ liệu gõ tắt được lưu tự động tại: `%APPDATA%\Viki\macros.txt`.

#### Bảng các biến thông minh hỗ trợ trong nội dung gõ tắt

| Biến / Ký hiệu | Ý nghĩa | Ví dụ mẫu định nghĩa | Kết quả sau khi bung |
| :--- | :--- | :--- | :--- |
| `{date}` | Ngày hiện tại (`DD/MM/YYYY`) | `hnay = Hôm nay ngày {date}` | `Hôm nay ngày 19/12/2026` |
| `{time}` | Giờ hiện tại (`HH:MM`) | `gio = Lúc {time}` | `Lúc 23:20` |
| `{datetime}` | Ngày và giờ hiện tại | `log = [{datetime}] Đã kiểm tra` | `[19/12/2026 23:20] Đã kiểm tra` |
| `{clipboard}` | Văn bản hiện có trong Clipboard | `url = Xem tại: {clipboard}` | `Xem tại: https://example.com` |
| `{|}` | Đặt vị trí con trỏ sau khi bung | `kg = Kính gửi Anh/Chị {|},` | Chèn `Kính gửi Anh/Chị ,` và đặt con trỏ ngay trước dấu `,` |
| `\n` | Xuống dòng an toàn (`Shift+Enter`) | `ck = Trân trọng,\nNguyễn Văn A` | Xuống dòng nhiều dòng mà không làm gửi nhầm tin nhắn chat |

### 3. Lưu ý về quyền Quản trị viên (Windows UIPI)
Theo cơ chế bảo mật **UIPI (User Interface Privilege Isolation)** của Windows, một ứng dụng chạy ở quyền người dùng thường không được phép can thiệp phím vào cửa sổ đang chạy dưới quyền **Administrator** (như *Task Manager*, *Registry Editor*, hoặc *Terminal Admin*). Nếu bạn cần gõ tiếng Việt bên trong các phần mềm chạy quyền Admin, hãy nhấp chuột phải vào `viki.exe` và chọn **Run as administrator**.

---

## Hướng dẫn Biên dịch từ Mã nguồn

### Yêu cầu môi trường
- Hệ điều hành: **Windows 10 / Windows 11**
- Bộ công cụ: **Rust Toolchain** (`stable-x86_64-pc-windows-msvc`, cài đặt qua [rustup.rs](https://rustup.rs))

### Chạy bộ kiểm thử đơn vị (38 Unit Tests)
```powershell
cargo test
```

### Biên dịch bản thực thi tối ưu (`Release`)
```powershell
cargo build --release
```
Tệp thực thi độc lập sau khi biên dịch nằm tại `target\release\viki.exe`.

---

## Cấu trúc thư mục mã nguồn

```text
viki/
├── Cargo.toml                   # Khai báo crate & cấu hình tối ưu hóa Release (LTO, strip)
├── build.rs                     # Nhúng app.ico & Manifest (ComCtl32 v6 + PerMonitorV2) vào PE
├── README.md                    # Tài liệu giới thiệu & hướng dẫn sử dụng
├── assets/
│   ├── logo.png                 # Logo thương hiệu 3D Squircle (512x512 RGBA)
│   ├── app.ico                  # Icon ứng dụng đa phân giải (16px..256px)
│   ├── icon_v.png               # Icon khay hệ thống chế độ Tiếng Việt (V)
│   └── icon_e.png               # Icon khay hệ thống chế độ Tiếng Anh (E)
└── src/
    ├── main.rs                  # Điểm vào ứng dụng & vòng lặp sự kiện chính
    ├── tray.rs                  # Quản lý System Tray Icon & Context Menu
    ├── engine/                  # Core Engine thuần Rust (không phụ thuộc Win32)
    │   ├── mod.rs               # Giao diện Engine & SharedConfig đa luồng không khóa
    │   ├── phonology.rs         # Bảng Unicode NFC, kiểm tra âm tiết & quy tắc đặt dấu
    │   ├── buffer.rs            # Bộ đệm âm tiết Telex/VNI, hoàn tác phím lặp & Backspace
    │   ├── macro_table.rs       # Bộ xử lý gõ tắt thông minh, biến động & tìm kiếm không dấu
    │   └── tests.rs             # 38 bài kiểm thử đơn vị & đo độ trễ phím bấm
    └── platform/                # Tầng tích hợp hệ điều hành Windows (Win32 API)
        ├── mod.rs
        ├── windows_hook.rs      # Luồng riêng WH_KEYBOARD_LL, WH_MOUSE_LL & SendInput
        ├── autostart.rs         # Quản lý Khởi động cùng Windows qua Registry HKCU
        └── macro_window.rs      # Giao diện Bảng Gõ Tắt Thông Minh chuẩn Fluent 2
```
