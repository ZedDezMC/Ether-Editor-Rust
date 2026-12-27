# Thiết kế Hệ thống Animation cho Ether Editor (Rust / Iced 0.14)

> Tài liệu này tổng hợp kết quả nghiên cứu mã nguồn hiện tại của **Ether Editor** (`ether-app` + `ether-core`, Iced `0.14.0`) và chốt kiến trúc kỹ thuật, bảng thông số chuyển động, giải pháp xử lý các ràng buộc đặc thù trên Windows (`wry` WebView2 HWND, reflow Editor) cùng lộ trình triển khai 5 giai đoạn.

---

## 1. Tuyên ngôn chuyển động (Motion Thesis)

Ether Editor là ứng dụng biên tập và dịch thuật Wikitext chuyên dụng chạy lâu dài trên desktop Windows. Hệ thống animation được thiết kế theo hướng **Spring / Expressive (kiểu macOS/iOS)** nhưng vẫn tôn trọng nhịp thao tác năng suất cao:

- **Cảm giác chủ đạo (Feel):** Mềm mại, có độ nảy nhẹ tự nhiên (`220–380 ms`), bảo toàn quán tính vận tốc khi người dùng bấm ngắt giữa chừng (retargetable spring) thay vì giật cục hay khựng lại.
- **Điểm nhấn chữ ký (Focal Moments):**
  1. **Biến hình giao diện Dark ↔ Light toàn app** bằng nội suy màu (`Palette::lerp`) kết hợp xoay/biến đổi icon Mặt trời ↔ Mặt trăng.
  2. **Viên thuốc trượt lò xo (Spring Sliding Pill)** làm ngôn ngữ điều hướng xuyên suốt cho Titlebar (`Home / Dịch`) và các cụm tab (Cài đặt, Trợ lý, Tra cứu).
  3. **Biểu đồ Tăng trưởng Wiki tự vẽ đường & nảy điểm dữ liệu** khi mở Home hoặc đổi game, đi kèm stagger khởi động cho thẻ game & Lịch.
- **Tính liên tục (Continuity):** Mở/đóng 6 Modal, trượt đẩy Sidebar/Trợ lý/Tra cứu và chuyển đổi `Home ↔ Dịch` đều giải thích rõ mối quan hệ không gian (vào từ đâu, thoát đi đâu), với quy tắc **đóng nhanh hơn mở** (`~150 ms`, không nảy ngược lúc đóng).
- **Phản hồi hành động (Feedback):** Mọi thao tác cốt lõi (Áp dụng/Hoàn tác ở Trợ lý, thêm Cờ tra cứu, ghim Từ điển, nhận Thông báo mới, tải dữ liệu game) đều có tín hiệu thị giác tức thì.
- **Ngân sách hiệu năng (Performance Budget):**
  - Đồng bộ trực tiếp tần số quét màn hình (`60 / 120 / 144 / 240 Hz`) qua `iced::window::frames()`.
  - **0% CPU / 0 redraw khi đứng yên:** Tự động hủy subscription frame ngay khi mọi animation đạt trạng thái nghỉ.
  - **0 crate bên ngoài mới:** Tận dụng tối đa `iced::Animation` (`lilt 0.8.2` đã có sẵn trong `iced 0.14.0`), `Renderer::with_transformation`, `Renderer::with_layer` và `svg::Svg::rotation`.

### Hiện trạng mã nguồn cần nâng cấp

Hiện tại `crates/ether-app/src/main.rs` và `crates/ether-app/src/views/home.rs` đã có 2 animation viết tay:
1. **Thanh tải dữ liệu game ở Home** (`dl_anim_t`, `dl_closing`, `display_progress` — bước cộng cố định `+0.08 / -0.10` mỗi tick `16 ms`).
2. **Bảng Thông báo** (`notif_anim_t`, `notif_closing`, `notif_clearing`, `notif_clear_t` — bước cộng cố định `±0.10 / -0.12` mỗi tick `16 ms`, truyền closure `fade(color)` thủ công vào từng widget).

**Hạn chế của cơ chế hiện tại:**
- Phụ thuộc nhịp `16 ms` cố định (bị chậm lại nếu máy tụt frame, và không tận dụng được màn hình 120/144Hz).
- Không có độ nảy spring hay bảo toàn vận tốc khi bấm đóng/mở liên tiếp.
- Mỗi hiệu ứng phải tự quản lý cặp biến `*_open`, `*_closing`, `*_anim_t` và tự tạo timer riêng trong `subscription()`.

---

## 2. Kiến trúc Animation Engine trong Iced 0.14

### 2.1. Tổng quan luồng dữ liệu

```mermaid
flowchart LR
    VSYNC["iced::window::frames() -> Message::AnimFrame(Instant)"] --> CLOCK["MotionState::tick(now, motion_mode)"]
    USER["User Events (Click / Shortcut / Hover)"] --> CLOCK
    CLOCK --> SPRINGS["Spring Solvers (Modals, Panels, Pills, Hover, Badges)"]
    CLOCK --> ANIMS["iced::Animation (Theme Lerp, Chart Draw, Spinners, Pulses)"]
    CLOCK -->|"is_active() == false"| IDLE["Unsubscribe frames() (0% Idle CPU)"]
    SPRINGS --> VIEW["EtherApp::view()"]
    ANIMS --> VIEW
    VIEW --> PAL["Palette::lerp() & Palette::with_alpha()"]
    VIEW --> MBOX["MotionBox Widget (GPU Translate / Scale / Clip)"]
    VIEW --> SVG["Svg::rotation() & Canvas (Chart / Spinner)"]
    VIEW --> WRY["WebView2 Preview Guard (Freeze/Defer HWND bounds)"]
```

### 2.2. Xung nhịp Vsync & Delta-Time chuẩn hóa

Thay toàn bộ các `iced::time::every(Duration::from_millis(16))` (`DownloadAnimTick`, `NotifAnimTick`) bằng **1 subscription duy nhất**:

```rust
// crates/ether-app/src/main.rs -> subscription()
if self.motion.is_active(self.last_frame_at) {
    subs.push(iced::window::frames().map(Message::AnimFrame));
}
```

- Khi bất kỳ tương tác nào kích hoạt animation, cập nhật mục tiêu (`set_target(...)` / `go_mut(...)`) và gọi `self.motion.wake(Instant::now())`.
- Mỗi lần nhận `Message::AnimFrame(now)`:
  - Tính `dt = now.saturating_duration_since(last_frame).as_secs_f32().clamp(0.0, 0.05)`.
  - Giới hạn trần `0.05 s` (50 ms) để lò xo không bao giờ bị overshoot quá đà khi kéo cửa sổ Windows hoặc hệ thống tạm khựng.
  - Bước tiến tất cả các `Spring` đang chạy; các `Spring` thỏa ngưỡng nghỉ tự chốt `value = target; velocity = 0.0`.
  - Khi `self.motion.is_active(now) == false`, Iced tự động ngắt `window::frames()` ở lần đánh giá `subscription()` kế tiếp → **0% CPU khi nhàn rỗi**.

### 2.3. Bộ giải Lò xo vật lý (`Spring`) & Bảng Preset

Tạo module mới `crates/ether-app/src/anim.rs` chứa bộ giải lò xo điều hòa giảm chấn (damped harmonic oscillator) dùng tích phân Semi-Implicit Euler với sub-stepping cố định `MAX_SUBSTEP = 1.0 / 240.0` để đảm bảo ổn định ở mọi tần số quét (60Hz → 240Hz):

```rust
#[derive(Debug, Clone, Copy)]
pub struct SpringConfig {
    pub stiffness: f32,      // độ cứng k
    pub damping: f32,        // hệ số giảm chấn c
    pub epsilon: f32,        // ngưỡng vị trí để chốt nghỉ
    pub vel_epsilon: f32,    // ngưỡng vận tốc để chốt nghỉ
}

#[derive(Debug, Clone, Copy)]
pub struct Spring {
    pub value: f32,
    pub target: f32,
    pub velocity: f32,
    pub config: SpringConfig,
}
```

**Bảng thông số Preset Spring (tinh chỉnh cho cảm giác macOS/iOS ~220–380 ms):**

| Preset | `stiffness (k)` | `damping (c)` | Tỷ số giảm chấn (ζ) | Thời gian ổn định | Ứng dụng cụ thể |
|---|---:|---:|---:|---:|---|
| `MODAL_IN` | `380.0` | `28.0` | `~0.72` (nảy nhẹ 3–4%) | `~280 ms` | Mở 6 Modal & Bảng Thông báo (`scale 0.94→1.0`, `y +10→0`) |
| `MODAL_OUT` | `580.0` | `48.0` | `~1.00` (tới hạn, không nảy) | `~150 ms` | Đóng Modal & Bảng Thông báo nhanh gọn |
| `PANEL` | `320.0` | `30.0` | `~0.84` (rất êm, overshoot <1%) | `~260 ms` | Trượt Sidebar trái, Trợ lý, Ngăn Tra cứu, thanh Tìm/Thay thế, Accordion |
| `PILL` | `420.0` | `30.0` | `~0.73` (nảy iOS đặc trưng) | `~250 ms` | Viên thuốc trượt trên Titlebar, Settings, Assistant, Lookup, Command Palette selection |
| `SCREEN` | `340.0` | `32.0` | `~0.87` (mượt, không chóng mặt) | `~240 ms` | Chuyển `Home ↔ Dịch`, chuyển tháng Lịch |
| `BOUNCY` | `460.0` | `22.0` | `~0.51` (nảy đàn hồi rõ nét) | `~340 ms` | Nảy badge Chuông thông báo, ghim Từ điển, thêm Cờ tra cứu, đỉnh biểu đồ |
| `HOVER` | `500.0` | `34.0` | `~0.76` | `~180 ms` | Nâng thẻ game (`-2px`), phóng nhẹ poster (`1.0→1.04`) |
| `PROGRESS` | `180.0` | `26.0` | `~0.97` (không vượt 100%) | `~300 ms` | Nội suy mượt `display_progress` thanh tải game |

> Với `Spring::set_target(next)`, **không reset `velocity` về `0`**. Nhờ vậy nếu người dùng nhấn `Ctrl+B` mở rồi nhấn lại ngay giữa chừng, Sidebar sẽ hãm quán tính và quay đầu mượt mà theo đúng vật lý giống macOS/iOS.

### 2.4. Custom Widget `MotionBox` (GPU Transform + Clip, 0 re-layout)

Trong Iced 0.14, `iced_core::Transformation` hỗ trợ `translate(x, y)`, `scale(s)`, phép nhân ma trận (`Mul`) và `inverse()`, còn `iced_core::Renderer` hỗ trợ `with_transformation(...)` và `with_layer(bounds, ...)`.

Tạo widget wrapper nhẹ `crates/ether-app/src/motion_box.rs` (~120 dòng) triển khai `iced::advanced::Widget`:

- **Thuộc tính cấu hình:**
  - `offset: Vector` — dịch chuyển GPU (`translate_x`, `translate_y`), không làm thay đổi layout của phần tử lân cận.
  - `scale: f32` — phóng/thu neo tại tâm `bounds.center()`:
    `T = translate(cx + ox, cy + oy) * scale(s) * translate(-cx, -cy)`
  - `clip: bool` — bọc bằng `renderer.with_layer(bounds, ...)` khi cần cắt gọn nội dung trượt (Sidebar, Accordion, Poster zoom trong khung bo góc).
  - `override_width: Option<f32>` / `override_height: Option<f32>` — dành riêng cho chế độ **Smooth Push Clip**: báo kích thước đang trượt ra layout cha (ví dụ `0 → 300px`), nhưng vẫn layout phần tử con theo chiều rộng mục tiêu cố định (`300px`) rồi `clip` phần thừa. Nhờ đó chữ bên trong Sidebar/Drawer/Accordion **tuyệt đối không bị bóp dòng hay nhảy wrap** khi đang trượt.
- **Độ chính xác tương tác chuột:** Khi đang transform, áp dụng `transform.inverse()` lên vị trí `cursor` trong `update()` và `mouse_interaction()` để nút bấm không bị lệch vùng hit-test. Riêng chế độ **Hover nâng thẻ**, chỉ bọc `MotionBox` quanh *nội dung bên trong thẻ* (không bọc vỏ `button`) để tránh rung/flicker khi chuột ở sát mép.
- **Giới hạn kỹ thuật của Iced 0.14 đã xác minh:**
  - `Transformation` không có phép quay (`rotate`) → mọi chuyển động xoay (icon Mặt trời ↔ Mặt trăng, vòng xoay tải, mũi tên Accordion) dùng trực tiếp `svg::Svg::rotation(Radians(angle))` (đã xác minh tồn tại trong `iced_widget 0.14.2`) hoặc `canvas::Frame::rotate`.
  - Iced 0.14 chưa có `renderer.with_opacity(f32)` cho cả cây con → độ mờ (`opacity`) xử lý đồng nhất qua `Palette::with_alpha(alpha)` cho toàn bộ màu nền/viền/chữ/bóng + `.opacity(alpha)` có sẵn trên `image::Image` và `svg::Svg`.

### 2.5. Mở rộng `Palette` cho Dark ↔ Light Morph & Fade

Trong `crates/ether-app/src/theme.rs`, toàn bộ màu sắc ứng dụng đã tập trung hoàn toàn vào struct `Palette` (`Copy`). Bổ sung 2 hàm thuần:

1. `Palette::lerp(from: Palette, to: Palette, t: f32) -> Palette`: nội suy tuyến tính từng kênh `(r, g, b, a)` của cả 24 token màu.
2. `Palette::with_alpha(self, alpha: f32) -> Palette`: nhân hệ số `alpha` vào toàn bộ token màu để bất kỳ modal hay lớp màn hình nào cũng có thể fade mượt chỉ bằng cách truyền `p.with_alpha(ease)` thay vì viết closure `fade()` lặp lại ở từng nút/text.

---

## 3. Chế độ "Giảm hiệu ứng chuyển động" (Reduced Motion)

### 3.1. Lưu cấu hình & Tự nhận diện cài đặt Windows

1. Trong `crates/ether-core/src/settings.rs` (`AppSettingsConfig`), thêm trường tương thích ngược (`#[serde(default)]`, `PascalCase` JSON):
   ```rust
   #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
   #[serde(rename_all = "PascalCase")]
   pub enum MotionPreference {
       #[default]
       System,   // "Theo Windows" (mặc định)
       Full,     // "Đầy đủ"
       Reduced,  // "Giảm chuyển động"
   }
   ```
2. Trong `Cargo.toml`, thêm feature `"Win32_UI_WindowsAndMessaging"` vào `windows-sys` để gọi API chính thống của Windows:
   ```rust
   // ether-core (cfg(windows)): đọc cài đặt "Animation effects" của Windows 10/11
   // SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, &mut enabled as *mut _ as *mut _, 0)
   ```
   - Kiểm tra 1 lần lúc khởi động và cập nhật lại khi mở Modal Cài đặt (không poll nền).
   - Trên non-Windows: `System` mặc định về `Full`.

### 3.2. Ma trận quy đổi hành vi (`Full` vs `Reduced`)

| Loại chuyển động | Chế độ `Full` (Spring / Expressive) | Chế độ `Reduced` (Giảm chuyển động) |
|---|---|---|
| Mở / Đóng 6 Modal & Thông báo | Spring `scale 0.94→1.0` + trượt `10px` + fade (`280ms` mở / `150ms` đóng) | Không scale, không trượt — chỉ cross-fade dịu tại chỗ (`100ms`) |
| Sidebar / Trợ lý / Tra cứu / Tìm kiếm | Smooth Push Clip bằng Spring (`260ms`) | Mở/đóng tức thì hoặc fade nội dung nhanh (`90ms`), không trượt ngang |
| Chuyển `Home ↔ Dịch` & Tab | Sliding Spring Pill + trượt `±20px` + fade | Pill đổi trạng thái + fade nhanh (`90ms`), không trượt ngang |
| Stagger Home & Lịch | Stagger khởi động `≤400ms`, quay lại/đổi tháng `≤140ms` | Tắt stagger, hiển thị đồng thời kèm fade nhanh (`100ms`) |
| Đổi Dark ↔ Light | `Palette::lerp` (`280ms`) + xoay icon `180°` | `Palette::lerp` nhanh (`110ms`), đổi icon trực tiếp không xoay |
| Biểu đồ Wiki (`chart.rs`) | Vẽ path theo tiến độ + nảy điểm dữ liệu | Hiện đường biểu đồ ngay kèm fade nhẹ (`100ms`), hover đổi mượt |
| Hover thẻ game, Badge, Ghim/Cờ | Nâng `-2px`, scale poster, nảy đàn hồi `BOUNCY` | Chỉ đổi màu nền/viền hover & highlight nhẹ, không dịch chuyển/nảy |
| Trạng thái chờ (Spinner / Thanh tải) | Spinner quay mượt + thanh tải nội suy spring | **Giữ nguyên** thanh tiến trình & chỉ báo trạng thái (nhịp pulse chậm nhẹ thay cho xoay nhanh) để đảm bảo phản hồi tác vụ |

### 3.3. Bổ sung UI Cài đặt & Chuỗi i18n

- Đặt dòng chọn **"Hiệu ứng chuyển động"** trong **Cài đặt → Hệ thống** (`crates/ether-app/src/views/settings.rs`), ngay dưới tùy chọn **Tỷ lệ giao diện (`UI Scale`)**, dùng `pick_list` 3 lựa chọn.
- Thêm các khóa chuỗi mới vào `data/strings.toml` (mục `[settings]`):
  - `label_motion = "Hiệu ứng chuyển động"`
  - `desc_motion = "Tùy chỉnh độ mượt và hiệu ứng nảy của giao diện"`
  - `opt_motion_system = "Theo Windows (Mặc định)"`
  - `opt_motion_full = "Đầy đủ"`
  - `opt_motion_reduced = "Giảm chuyển động"`

---

## 4. Đặc tả chi tiết từng nhóm bề mặt

### Nhóm 0 — Di dời 2 hiệu ứng hiện có sang Engine thống nhất

1. **Thanh tải dữ liệu game (`crates/ether-app/src/views/home.rs`):**
   - Thay `dl_anim_t: f32` và `display_progress: f32` bằng `Spring` (`PANEL` cho mở/đóng cụm tiến trình, `PROGRESS` cho % hiển thị).
   - Loại bỏ hoàn toàn `Message::DownloadAnimTick` và timer `16ms` rời rạc trong `main.rs`.
2. **Bảng Thông báo (`crates/ether-app/src/main.rs`):**
   - Thay `notif_anim_t`, `notif_closing`, `notif_clear_t` bằng `ModalAnim` (dùng `MODAL_IN` khi mở từ góc trên-phải `offset_y: -12→0, scale: 0.95→1.0`, `MODAL_OUT` khi đóng) + `Spring` trượt trái khi bấm "Xóa hết".
   - Khi có thông báo mới đẩy vào (`push_notification`), kích hoạt xung nảy `badge_bounce` (`BOUNCY`, `scale 1.0 → 1.28 → 1.0`) trên badge đếm số ở nút Chuông.

---

### Nhóm 1 — 6 Modals & Overlays

Áp dụng chung 1 bộ máy trạng thái `ModalAnim` cho toàn bộ 6 modal:
- **Settings** (`view_settings_modal`)
- **Command Palette `Ctrl+K`** (`view_palette`)
- **Batch Queue** (`view_queue_modal`)
- **Publish Wiki VI** (`view_publish_modal`)
- **Shortcuts `F1`** (`view_shortcuts_modal`)
- **Confirm Dialog** (`view_confirm_modal`) — lưu snapshot `last_confirm_action: Option<ConfirmAction>` trong thời gian đóng `150ms` để nội dung không bị biến mất trước khi modal mờ hết.

```mermaid
stateDiagram-v2
    [*] --> Hidden
    Hidden --> Opening : Open / Shortcut
    Opening --> Open : Spring settled (t >= 0.999)
    Opening --> Closing : Esc / Backdrop click (giữ vận tốc)
    Open --> Closing : Esc / Backdrop / Action
    Closing --> Opening : Mở lại ngay giữa chừng (giữ vận tốc)
    Closing --> Hidden : Spring settled (t <= 0.005)
```

- **Hiệu ứng mở (`MODAL_IN`):** Backdrop alpha `0 → 1.0`; khung hộp thoại bọc `MotionBox` với `scale: 0.94 → 1.0`, `offset_y: +12px → 0px`, `Palette::with_alpha(alpha)`.
- **Hiệu ứng đóng (`MODAL_OUT`):** Chuyển config lò xo sang `MODAL_OUT` (không nảy ngược), `scale → 0.96`, `offset_y → +6px`, `alpha → 0.0` trong `~150ms`.
- **Command Palette (`Ctrl+K`) đặc biệt:**
  - Thanh highlight dòng đang chọn (`palette_selected`) dùng `Spring(PILL)` nội suy tọa độ `y` của thanh nền giữa các dòng khi bấm `↑`/`↓`.
  - Khi đang mở Settings mà bấm `Ctrl+K` (hoặc ngược lại), modal cũ kích hoạt `Closing` song song với modal mới `Opening` (cross-morph mượt thay vì cắt bụp).
- **An toàn WebView2:** Cập nhật `has_overlay_open()` kiểm tra `modal.is_mounted()` (bao gồm cả trạng thái `Closing`) để WebView2 Preview không bao giờ bật đè lên modal đang mờ dần.

---

### Nhóm 2 — Panels, Drawers & Phối hợp WebView2 Preview (`wry`)

Bao gồm 4 vùng đóng/mở động trong màn hình Dịch + các khối Accordion trong Trợ lý:
1. **Sidebar trái (`Ctrl+B`):** Trượt ngang Smooth Push Clip từ `0 → 260px` (`Spring(PANEL)`), giữ cố định chiều rộng con `260px`, dịch nhẹ `offset_x: -16px → 0`.
2. **Ngăn Tra cứu phải (`Ctrl+L`, `lookup_drawer_open`):** Trượt ngang Smooth Push Clip từ `0 → 360px` từ mép phải (`offset_x: +16px → 0`).
3. **Chế độ Trợ lý dịch (`AssistantViewMode`: `Off ↔ Split ↔ Full`):**
   - `Off ↔ Split`: chia tỷ lệ mượt giữa vùng Editor và Trợ lý bằng `Spring(PANEL)` kết hợp `MotionBox` clip.
   - `Split ↔ Full`: thu mượt vùng Editor và mở rộng Trợ lý.
   - **5 khối Accordion (`collapsible_block` trong `views/assistant.rs`):** Wikilinks, Infobox, Templates, Auto Rules, Refs — xoay icon mũi tên `0° → 90°` (`Svg::rotation`) + trượt dọc Smooth Push Clip.
4. **Thanh Tìm/Thay thế (`Ctrl+F` / `Ctrl+H`, `find_open`):** Trượt dọc Smooth Push Clip từ mép trên Editor (`0 → bar_height`, `offset_y: -8px → 0`, `~200ms`).

#### Giải pháp chống giật WebView2 (`wry`) & Editor Reflow

```mermaid
sequenceDiagram
    participant U as Người dùng
    participant M as MotionState (Iced)
    participant P as PreviewAnchor (Canvas)
    participant W as WebView2 HWND (wry)

    U->>M: Nhấn Ctrl+B / Ctrl+L (mở Panel)
    M->>W: Tạm ẩn HWND (set_visible(false))
    Note over P: Canvas nền PreviewAnchor hiện mượt với trạng thái "Đang điều chỉnh bố cục..."
    loop Mỗi frame Vsync (~240ms)
        M->>P: Panel Smooth Push Clip (60-144Hz mượt)
    end
    M->>M: Panel Spring đạt trạng thái nghỉ
    P->>W: Cập nhật 1 lần duy nhất set_bounds(final_rect) + set_visible(true)
```

- **Tại sao phương án này tối ưu:** Trên Windows, `WebView2` là một cửa sổ con Win32 độc lập (`build_as_child`). Gọi `webview.set_bounds()` liên tục 144 lần/giây gây giật khung hình, nháy nền trắng/đen và trễ khung so với WGPU. Bằng cách ẩn tạm HWND đúng `~240ms` khi `any_translate_panel_animating()` là `true` (để lộ `PreviewAnchor` vốn đã vẽ sẵn nền `bg_surface`) rồi cập nhật `set_bounds` đúng **1 lần duy nhất** khi lò xo dừng, chuyển động vừa 144fps tuyệt đối vừa loại bỏ 100% hiện tượng rách/nháy WebView2.
- **Tối ưu reflow Editor dài:** Bổ sung ngưỡng bảo vệ thông minh: nếu bài Wikitext hiện tại dài trên `25.000` ký tự (nguy cơ `cosmic-text` wrap lại gây sụt FPS khi đẩy width từng frame), tự động chuyển Sidebar/Lookup sang chế độ **Overlay Slide-over tạm thời trong lúc mở** rồi chốt layout khi dừng.

---

### Nhóm 3 — Điều hướng & Thanh Tab

1. **Viên thuốc trượt lò xo (`SlidingPill`):**
   - Triển khai helper widget gọn dùng `stack![track_pill, buttons_row]`, trong đó nền viên thuốc (`accent_soft` + viền `accent` mảnh) có vị trí `x` và độ rộng `w` được lái bởi `Spring(PILL)` (nảy nhẹ kiểu iOS).
   - Áp dụng cho 4 cụm tab cố định:
     - **Titlebar:** `Home` ↔ `Dịch`
     - **Settings Modal:** `Hệ thống` ↔ `Bot & Fandom`
     - **Assistant:** `Tự động` ↔ `Interwiki` ↔ `Văn bản`
     - **Lookup Drawer:** `CSDL` ↔ `Từ điển` ↔ `Hàng loạt`
2. **Chuyển màn hình `Home ↔ Dịch`:**
   - Khi chuyển `Home → Dịch`: nội dung Dịch vào từ `offset_x: +20px → 0` kèm fade `0 → 1` (`Spring(SCREEN)`).
   - Khi chuyển `Dịch → Home`: nội dung Home vào từ `offset_x: -20px → 0` kèm fade `0 → 1`.
   - Không render đồng thời cả 2 màn hình nặng (tránh nhân đôi chi phí layout `text_editor` + `calendar`); chỉ trượt ngắn kèm fade ở màn hình đích là đủ tạo cảm giác định hướng tức thì và nhẹ máy.
3. **Thanh tab bài viết Editor (`views/translate.rs`):**
   - Khi chọn tab bài khác: không trượt ngang Editor (tránh mỏi mắt); chỉ dùng fade/highlight thanh chỉ báo màu phía trên tab cực nhanh (`~150ms`) và fade rất nhẹ nội dung (`0.88 → 1.0`).
   - Khi tạo tab mới (`Ctrl+N`): tab mới trượt nở ngang nhanh (`180ms`).

---

### Nhóm 4 — Biểu đồ & Trạng thái chờ (Data Viz & Loading)

1. **Biểu đồ Tăng trưởng Wiki (`crates/ether-app/src/views/chart.rs`):**
   - Bổ sung tham số `reveal_progress: f32` (`0.0 → 1.0`, `~550ms` ease-out cubic) và `point_springs: [f32; 5]` vào `GrowthChart`:
     - **Vẽ đường path dần từ trái sang phải:** Cắt/nội suy đoạn cuối của đường polyline và vùng tô mờ bên dưới theo `reveal_progress`.
     - **Nảy điểm dữ liệu (Vertex Pop):** Khi đầu đường đi qua từng mốc `i / (n - 1)`, hình tròn đỉnh `i` nảy bán kính `0 → 5.4 → 4.2 px` (`BOUNCY`).
     - **Hover Callout mượt:** Trong `ChartState`, nội suy vị trí callout mượt giữa các điểm khi di chuột dọc biểu đồ, kích hoạt lại hiệu ứng khi bấm chọn game khác (GI / HSR / ZZZ).
2. **Hệ thống Loading thống nhất:**
   - **Spinner xoay mượt (`Svg::rotation`):** 1 vòng/0.85s liên tục khi có tác vụ mạng đang chạy (`fetching_en`, `publish_checking`, `publishing`, `checking_app_update`, `bot_verifying`, `calendar_loading`). Tự tắt `window::frames()` ngay khi tất cả cờ loading = `false`.
   - **Thanh Shimmer / Pulse nhẹ:** Hiển thị pulse độ mờ nhịp chậm (`0.35 ↔ 0.75`, chu kỳ `1.4s`) trên các ô trống khi Lịch hoặc Thay đổi gần đây đang tải lần đầu.

---

### Nhóm 5 — Điểm nhấn & Micro-interactions kiểu iOS

1. **Đổi Theme Dark ↔ Light mượt màu toàn app:**
   - `theme_anim: iced::Animation<bool>` (`Duration::from_millis(280)`, `Easing::EaseInOutCubic`).
   - Ở `view()`, tính `p = Palette::lerp(Palette::for_theme(Dark), Palette::for_theme(Light), t)`.
   - Icon Mặt trời / Mặt trăng trên Titlebar xoay góc `0° → 180°` bằng `Svg::rotation(Radians(angle))`, đồng thời cross-fade opacity 2 icon tại điểm giữa `t = 0.5`.
   - Đồng bộ `WikitextHighlighter` và CSS của WebView2 Preview tại `t >= 0.5` (tránh reload HTML WebView2 nhiều lần trong 280ms).
2. **Stagger thông minh ở màn hình Home & Lịch (`views/home.rs`):**
   - **Lúc khởi động app (Cold Start — tổng trần `≤ 400ms`):**
     - 3 thẻ Game (GI, HSR, ZZZ) xuất hiện lệch nhịp `55ms` mỗi thẻ (`offset_y: +14px → 0`, `scale: 0.97 → 1.0`, `fade 0 → 1`).
     - Cụm Biểu đồ Wiki + Hoạt động gần đây xuất hiện sau `110ms`.
     - Lưới Lịch tháng hiện theo từng hàng tuần (5–6 hàng, mỗi hàng lệch `28ms`, thay vì 35 ô riêng lẻ gây rối mắt).
   - **Khi quay lại Home từ Dịch hoặc đổi tháng Lịch (Return / Navigate — tổng `≤ 140ms`):**
     - Chỉ stagger siêu gọn `25ms` giữa 3 thẻ game (hoặc trượt ngang theo hướng tháng trước/sau `±16px` + fade nhanh cho lưới Lịch và danh sách sự kiện khi chọn ngày mới).
   - **Ô ngày được chọn trên Lịch:** Viền/nền chọn có xung scale nhẹ `0.90 → 1.0` (`PILL`) khi click sang ngày khác.
3. **Hover thẻ Game an toàn hit-test:**
   - Dùng `mouse_area` ghi nhận `hovered_game: Option<usize>` vào `MotionState` với 3 `Spring(HOVER)`.
   - Khi hover thẻ `i`: bọc **lớp nội dung bên trong** thẻ bằng `MotionBox::offset(0.0, -2.0 * h)` và bọc ảnh poster trong `MotionBox::scale(1.0 + 0.04 * h).clip(true)` — vỏ khung bấm ngoài giữ cố định tọa độ để chuột ở sát cạnh **không bao giờ bị rung/flicker**.
4. **Phản hồi hành động (Action Micro-feedback):**
   - **Trợ lý dịch (Áp dụng / Hoàn tác):** Khi bấm Áp dụng hoặc Hoàn tác 1 khối (`Wikilinks`, `Infobox`, `Templates`, `AutoRules`, `Interwiki`, `Prose`, `Global`), kích hoạt 1 xung sáng màu `success_soft` (Áp dụng) hoặc `warning_soft` (Hoàn tác) fade trong `360ms` ngay trên header khối tương ứng.
   - **Ghim Từ điển ưu tiên & Thêm Cờ tra cứu (Lookup Drawer):** Item vừa thêm mới xuất hiện với `Spring(BOUNCY)` (`scale: 0.92 → 1.0`, `offset_y: -6px → 0`, highlight viền accent mờ dần sau `500ms`).
   - **Badge Chuông thông báo:** Nảy đàn hồi (`scale: 1.0 → 1.28 → 1.0`) và lắc nhẹ biểu tượng chuông (`±12°` suy giảm tắt dần bằng `Svg::rotation`) mỗi khi nhận thông báo mới chưa đọc.

---

## 5. Bản đồ thay đổi theo từng file (Architecture Map)

| File | Loại thay đổi | Trách nhiệm chính |
|---|---|---|
| `Cargo.toml` | Sửa nhỏ | Thêm feature `Win32_UI_WindowsAndMessaging` vào `windows-sys` |
| `crates/ether-core/src/settings.rs` | Sửa | Thêm `MotionPreference` (`System`/`Full`/`Reduced`) vào `AppSettingsConfig` + hàm đọc `SPI_GETCLIENTAREAANIMATION` trên Windows |
| `data/strings.toml` | Sửa | Thêm 5 chuỗi nhãn & mô tả cho tùy chọn Hiệu ứng chuyển động trong Cài đặt |
| `crates/ether-app/src/anim.rs` | **Mới** | `Spring`, `SpringConfig` presets, `ModalAnim`, `PulseAnim`, `MotionState` tổng, hàm `tick(now, effective_reduced)` & `is_active(now)` |
| `crates/ether-app/src/motion_box.rs` | **Mới** | Custom widget `MotionBox` (GPU `with_transformation` translate + center scale, `with_layer` clip, `override_width`/`height`, inverse cursor hit-test) & `SlidingPill` helper |
| `crates/ether-app/src/theme.rs` | Sửa | Thêm `Palette::lerp(a, b, t)` và `Palette::with_alpha(alpha)` |
| `crates/ether-app/src/main.rs` | Sửa | Tích hợp `motion: MotionState`, thay `DownloadAnimTick`/`NotifAnimTick` bằng `Message::AnimFrame(Instant)` + `window::frames()`, nối Modal lifecycle, Theme morph, Panel Push + WebView2 guard, `Home ↔ Dịch` transition |
| `crates/ether-app/src/palette.rs` | Sửa | Bọc `MotionBox` cho Command Palette + thanh chọn dòng trượt `Spring(PILL)` |
| `crates/ether-app/src/views/settings.rs` | Sửa | Thêm dòng chọn `MotionPreference` trong tab Hệ thống + `SlidingPill` cho tabs + nhận `Palette` đã fade |
| `crates/ether-app/src/views/home.rs` | Sửa | Stagger thẻ game & hàng Lịch, hover nâng nội dung/scale poster, chuyển tháng Lịch trượt ngang, dùng `Spring` cho thanh tải dữ liệu |
| `crates/ether-app/src/views/chart.rs` | Sửa | Thêm `reveal_progress`, hiệu ứng vẽ đường path + nảy đỉnh dữ liệu + hover callout nội suy mượt |
| `crates/ether-app/src/views/translate.rs` | Sửa | Smooth Push Clip cho Sidebar & Find bar, hiệu ứng tab Editor nhanh, spinner đồng bộ cho Fetch EN / Check VI / Publish |
| `crates/ether-app/src/views/assistant.rs` | Sửa | `SlidingPill` cho 3 tab Trợ lý, Accordion xoay mũi tên + Smooth Push Clip, xung flash màu khi Áp dụng / Hoàn tác |
| `crates/ether-app/src/views/lookup.rs` | Sửa | `SlidingPill` cho 3 tab Tra cứu, nảy đàn hồi khi thêm Cờ tra cứu / ghim Từ điển mới |

---

## 6. Lộ trình triển khai 5 giai đoạn (Phased Roadmap)

| Giai đoạn | Phạm vi công việc | Kết quả kiểm chứng (Definition of Done) |
|---|---|---|
| **Phase 1: Core Engine & Reduced Motion** | Tạo `anim.rs`, `motion_box.rs`, thêm `Palette::lerp`/`with_alpha`, thêm `MotionPreference` + Windows API + UI Cài đặt. Di dời 2 hiệu ứng cũ (`dl_anim_t`, `notif_anim_t`) sang `window::frames()`. | 0% CPU lúc nghỉ (Task Manager), thanh tải & Thông báo chạy mượt ở 60/120/144Hz, đổi chế độ Giảm chuyển động trong Cài đặt có hiệu lực tức thì. |
| **Phase 2: Modals & Navigation** | Bọc toàn bộ 6 Modal vào `ModalAnim` + `MotionBox` (mở nảy, đóng nhanh `150ms`), trượt highlight Command Palette, `SlidingPill` cho 4 cụm tab, trượt nhẹ `Home ↔ Dịch`. | Đóng/mở liên tục (`Ctrl+K`, `Esc`, `Ctrl+,`) giữ mượt vận tốc; `has_overlay_open()` không để WebView2 lọt lên trên modal đang đóng. |
| **Phase 3: Translate Panels & WebView2 Guard** | Smooth Push Clip cho Sidebar (`Ctrl+B`), Lookup Drawer (`Ctrl+L`), Assistant (`Off/Split/Full` + 5 Accordion), Find Bar (`Ctrl+F`); tích hợp tạm ẩn/hoãn bounds WebView2 + bảo vệ reflow bài dài >25k ký tự. | Mở/đóng mọi panel mượt không bóp chữ, không nháy/rách khung WebView2, Editor bài dài vẫn giữ FPS cao. |
| **Phase 4: Data Viz & Loading States** | Animated path reveal + vertex pop + smooth callout cho `GrowthChart`; thống nhất Spinner (`Svg::rotation`) và Shimmer/Pulse cho toàn bộ trạng thái chờ tải mạng. | Đổi game ở Home vẽ lại đường biểu đồ mượt; spinner dừng hẳn (0% CPU) ngay khi tải xong hoặc lỗi. |
| **Phase 5: iOS Delight & Micro-interactions** | Đổi Dark ↔ Light bằng `Palette::lerp` + xoay icon Trăng/Mặt trời; Stagger Home & Lịch (Cold start vs Return); Hover thẻ game; Flash Áp dụng/Hoàn tác Trợ lý; Nảy Badge Chuông, Cờ tra cứu & Từ điển. | Cảm giác tổng thể đồng nhất kiểu macOS/iOS; toàn bộ kịch bản kiểm thử ở mục 7 đạt yêu cầu. |

---

## 7. Danh sách kiểm thử & nghiệm thu (Verification Checklist)

- [ ] **0% CPU lúc nghỉ:** Sau khi mở app và chờ `1 giây` không tương tác, `ether-app.exe` giữ `0.0%` CPU (xác nhận `window::frames()` đã tự hủy).
- [ ] **Gián đoạn giữa chừng (Interruption):** Bấm liên tiếp `Ctrl+B` / `Ctrl+L` / `Ctrl+K` / `Esc` / `Ctrl+Shift+T` (5–10 lần liên tiếp) — chuyển động quay đầu êm, không nhảy vị trí, không kẹt trạng thái đóng/mở.
- [ ] **An toàn WebView2 (`wry`):** Khi Live Preview đang ở chế độ Split hoặc Full, mở Settings / Command Palette / Sidebar / Lookup — không xuất hiện hiện tượng WebView2 đè lên modal hay giật khung hình.
- [ ] **Hiệu năng bài dài:** Mở bài Wikitext `> 30.000` ký tự, bật tắt Sidebar, Find Bar và chuyển tab — không tụt khung hình rõ rệt.
- [ ] **Ổn định Hover:** Rê chuột chậm vào đúng đường viền 1px mép trên/dưới của 3 thẻ Game — không xảy ra hiện tượng rung/nhấp nháy hover loop.
- [ ] **Chế độ Giảm chuyển động:**
  - Chọn `"Theo Windows"` và tắt *Settings → Accessibility → Visual effects → Animation effects* trên Windows → app tự chuyển sang chế độ giảm.
  - Chọn `"Giảm chuyển động"` → toàn bộ nảy/trượt/scale/stagger/xoay tắt sạch, vẫn còn fade dịu `~100ms` và hiển thị tiến độ tải rõ ràng.
- [ ] **Tương thích `app_settings.json` cũ:** File cấu hình cũ chưa có khóa `MotionPreference` tải lên bình thường, mặc định là `System`.
