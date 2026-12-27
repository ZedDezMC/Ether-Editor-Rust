<div align="center">
  <img src="assets/logo.png" alt="Ether Editor Logo" width="96" />
  <h1>Ether Editor (Rust)</h1>
  <p><strong>Trình biên tập và dịch thuật Wikitext cho các biên tập viên game nhà HoYoverse</strong></p>

  <p>
    <a href="https://github.com/ZedDezMC/Ether-Editor-Rust/releases/latest">
      <img src="https://img.shields.io/github/v/release/ZedDezMC/Ether-Editor-Rust?label=Release&color=7c3aed" alt="Latest Release" />
    </a>
    <a href="LICENSE">
      <img src="https://img.shields.io/badge/License-MIT-blue.svg" alt="MIT License" />
    </a>
    <img src="https://img.shields.io/badge/Platform-Windows%20x64-0078d4.svg" alt="Windows x64" />
    <img src="https://img.shields.io/badge/Built%20with-Rust%20%2B%20Iced-orange.svg" alt="Rust + Iced" />
  </p>
</div>

---

**Ether Editor (Rust)** là bản fork viết lại và tối ưu hoàn toàn bằng **Rust** từ dự án gốc [AcidCarbonic/EtherEditor](https://github.com/AcidCarbonic/EtherEditor). Ứng dụng gom toàn bộ quy trình biên tập wiki vào một phần mềm desktop nhẹ, nhanh và đồng nhất.

## Tính năng chính

- **Trang chủ tập trung:**
  - Tải, cập nhật và quản lý cơ sở dữ liệu TextMap ngoại tuyến cho **Genshin Impact**, **Honkai: Star Rail** và **Zenless Zone Zero**.
  - Theo dõi biểu đồ tăng trưởng Wiki, lịch phiên bản/livestream HoYoverse, danh sách tệp gần đây và thống kê dung lượng lưu trữ.
- **Không gian dịch thuật đa tab:**
  - Trình soạn thảo Wikitext hỗ trợ tô màu cú pháp, tìm kiếm & thay thế, tự động lưu phiên làm việc.
  - Lấy mã nguồn trực tiếp từ Fandom Wiki EN, hỗ trợ hàng đợi dịch nhiều bài liên tiếp và xem thay đổi gần đây trên Wiki VI.
  - Xem trước giao diện Fandom trực tiếp bằng WebView2 tích hợp (chế độ Soạn thảo / Chia đôi / Xem trước toàn màn hình, tự dự phòng mở trình duyệt nếu thiếu WebView2).
- **Trợ lý dịch:**
  - Phân tích và tự động thay thế `[[Wikilink]]`, Infobox, Template, quy tắc tự động, Interwiki, `<ref>` và đoạn văn.
  - Tra cứu SQLite TextMap ngoại tuyến, quản lý **Từ điển ưu tiên (Priority Glossary)** và tạo/phân tích prompt dịch văn xuôi hàng loạt đánh số `[1], [2]...`.
- **Xuất bản trực tiếp & Bảo mật:**
  - Kiểm tra trang tồn tại trên Wiki VI và xuất bản trực tiếp bằng MediaWiki **BotPassword**.
- **Trải nghiệm Desktop tối ưu:**
  - Hỗ trợ phím tắt đầy đủ, bảng lệnh nhanh (`Ctrl+K`), giao diện Sáng/Tối, tùy chỉnh tỉ lệ UI & hiệu ứng chuyển động, tích hợp tùy chọn Discord Rich Presence, tài liệu hướng dẫn ngay trong app và **tự động cập nhật từ GitHub Releases**.

---

## Cài đặt (Windows x64)

Tải phiên bản mới nhất tại trang [**GitHub Releases**](https://github.com/ZedDezMC/Ether-Editor-Rust/releases/latest):

### Cách 1: File cài đặt (Khuyên dùng)
1. Tải **`EtherEditorRust-vX.Y.Z-Setup.exe`** và chạy cài đặt.
2. Khi cài đè bản mới hoặc tự cập nhật, toàn bộ dữ liệu của bạn (`saves/`, `db/`, `gamedata/`, `data/`, `app_settings.json`) được giữ nguyên.

### Cách 2: Bản Portable
1. Tải **`EtherEditorRust-vX.Y.Z-windows-x64.zip`** và giải nén vào một thư mục bất kỳ để sử dụng ngay
2. Chạy **`EtherEditorRust.exe`**.

> **Lưu ý khi chạy lần đầu trên Windows:**
> - **Windows SmartScreen:** Do phần mềm miễn phí, mã nguồn mở và chúng mình không có tiền để mua chứng chỉ (đỗ nghèo khỉ 😭), Windows có thể hiện cảnh báo *Windows protected your PC*. Bấm **More info → Run anyway** để mở.
> - **WebView2 Runtime:** Đa số máy Windows 10/11 đã cài sẵn. Nếu máy chưa có, màn hình **Thiết lập ban đầu** của ứng dụng sẽ tự phát hiện và hỗ trợ bạn cài đặt thành phần này.
> - **Cập nhật phiên bản mới:** Mở **Cài đặt (`Ctrl+,`) → Kiểm tra cập nhật** để tải cập nhật phiên bản mới.

---

## Tự build từ mã nguồn (cho lập trình viên nếu bạn muốn tự phát triển)

### Yêu cầu môi trường
- **Windows 10/11 (x64)**
- **Rust** (stable toolchain hỗ trợ edition 2024) + **Visual Studio C++ Build Tools (MSVC)**
- *(Tùy chọn)* **Inno Setup 6** nếu muốn tạo file `Setup.exe`.

### Cấu trúc mã nguồn

```text
├── crates/
│   ├── ether-core/        # Logic cốt lõi: TextMap SQLite, API, Wikitext Assistant, Glossary, Updater, DPAPI
│   └── ether-app/         # Ứng dụng GUI native (Iced 0.14 + Wry WebView2) -> EtherEditorRust.exe
├── data/                  # Chuỗi UI (strings.toml), hướng dẫn (guides/), credits.json, glossary & rules mặc định
├── assets/                # Logo, icon (.ico), poster game và font chữ (nhúng trực tiếp vào binary)
├── installer/             # Script Inno Setup Per-User (EtherEditorRust.iss)
├── scripts/               # Script đóng gói release local (package-release.ps1)
└── .github/workflows/     # CI/CD tự động test, build và tạo Draft Release trên GitHub Actions
```

### Các lệnh thường dùng

```powershell
# Chạy ứng dụng ở chế độ phát triển
cargo run -p ether-app --bin EtherEditorRust

# Chạy toàn bộ bộ kiểm thử
cargo test --workspace --locked

# Build bản release & đóng gói vào thư mục dist/ (ZIP + Setup.exe nếu có Inno Setup + SHA256SUMS.txt)
powershell -ExecutionPolicy Bypass -File scripts\package-release.ps1
```
---

## Ghi công

- **[dungbanem / AcidCarbonic](https://github.com/AcidCarbonic)** - Tác giả dự án [EtherEditor](https://github.com/AcidCarbonic/EtherEditor) gốc và ý tưởng ban đầu.
- **meow** - Tham mưu kỹ thuật, phát triển và tối ưu phiên bản Rust.
- **Dimbreath** - Cung cấp dữ liệu TextMap ngoại tuyến cho [Genshin Impact](https://github.com/DimbreathBot/AnimeGameData), [Honkai: Star Rail](https://github.com/DimbreathBot/TurnBasedGameData) và [Zenless Zone Zero](https://git.mero.moe/dimbreath/ZenlessData).

---

## Giấy phép & Miễn trừ trách nhiệm

Phát hành theo giấy phép **[MIT License](LICENSE)**.

*Ether Editor là công cụ miễn phí, mã nguồn mở do cộng đồng phát triển và không có bất kỳ liên kết chính thức nào với HoYoverse / Cognosphere hay Fandom. Toàn bộ tên gọi, hình ảnh và tài nguyên game thuộc bản quyền của chủ sở hữu tương ứng.*
