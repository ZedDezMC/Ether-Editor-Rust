Ether Editor hỗ trợ kết nối AI theo chuẩn OpenAI để dịch nhanh bằng AI, dịch hàng loạt và giúp trau chuốt đoạn văn ngay trong trình soạn thảo.

> **Lưu ý quan trọng:** Thông tin và bản dịch do AI tạo ra **có thể không chính xác**. Luôn kiểm tra kỹ lại thuật ngữ, ngữ cảnh và cú pháp Wikitext trước khi xuất bản!

## 1. Cấu hình AI trong Cài đặt

1. Mở **Cài đặt** (`Ctrl+,`) → chuyển sang tab **AI**.
2. Chọn **Nhà cung cấp** (sẽ tự điền sẵn `Base URL` và `Model` gợi ý):
   - **Google Gemini** (`gemini-3.8-flash`) - dễ đăng ký, có gói miễn phí.
   - **OpenAI** (`gpt-6-luna`)
   - **DeepSeek** (`deepseek-flash`)
   - **OpenRouter** (`google/gemini-2.5-flash`)
   - **Ollama (Local)** (`qwen2.5:7b`) chạy offline trên máy, **không cần API key**.
   - **Tùy chỉnh** - dùng bất kỳ API nào hỗ trợ endpoint `/chat/completions`.
3. Nhập **API Key** (có thể để trống nếu dùng **Ollama Local**).
4. Bấm **Kiểm tra kết nối**. Khi hiện thông báo **Kết nối thành công**, bấm **Lưu thay đổi**.

### Tùy chọn nâng cao
- **Cho phép ghi đè trực tiếp vào editor:**
  - **Tắt (mặc định):** AI chỉ điền vào ô nháp trong Trợ lý hoặc mở popup xem trước để bạn kiểm tra và xác nhận thay thế.
  - **Bật:** Kết quả từ AI sẽ được thay thẳng vào trình soạn thảo.
- **Prompt tùy chỉnh:** Để trống để dùng prompt mặc định.

## 2. Cách lấy API Key

Chọn nhà cung cấp bạn muốn dùng và làm theo các bước ngắn gọn sau:

### Google Gemini (free, nên dùng)
1. Truy cập [Google AI Studio](https://aistudio.google.com/apikey) và đăng nhập bằng tài khoản Google.
2. Bấm **Create API key** → chọn project (hoặc để tạo project mới).
3. Sao chép key (bắt đầu bằng `AQ...`) và dán vào ô **API Key** trong **Cài đặt → AI**.

### OpenAI (trả phí)
1. Truy cập [OpenAI Platform API Keys](https://platform.openai.com/api-keys) và đăng nhập.
2. Vào **Billing** nạp credit (OpenAI API tính phí riêng, không đi kèm gói ChatGPT Plus).
3. Quay lại **API Keys** → bấm **Create new secret key** → đặt tên (ví dụ `EtherEditor`).
4. Sao chép key (bắt đầu bằng `sk-...`, chỉ hiện 1 lần) và dán vào **Cài đặt → AI**.

### DeepSeek (trả phí)
1. Truy cập [DeepSeek Platform](https://platform.deepseek.com/api_keys) và đăng nhập.
2. Nạp số dư ở mục **Top up**.
3. Bấm **Create new API key** → đặt tên → sao chép key (`sk-...`) và dán vào **Cài đặt → AI**.

### OpenRouter (dùng nhiều hãng AI qua 1 key duy nhất)
1. Truy cập [OpenRouter Keys](https://openrouter.ai/keys) và đăng nhập.
2. Bấm **Create Key** → đặt tên (có thể đặt giới hạn credit nếu muốn).
3. Sao chép key và dán vào **Cài đặt → AI**.

### Ollama (chạy trực tiếp trên máy)
1. Tải và cài [Ollama](https://ollama.com/download).
2. Mở terminal / PowerShell và tải 1 model tiếng Việt tốt, ví dụ:
   ```text
   ollama run qwen2.5:7b
   ```
3. Trong **Cài đặt → AI**, chọn **Ollama (Local)**, để trống ô **API Key**, rồi bấm **Kiểm tra kết nối**.

> **Bảo mật:** API Key là bảo mật, tuyệt đối không chia sẻ key hoặc chụp màn hình khi đang hiển thị key!

## 3. Cách sử dụng AI trong ứng dụng

### A. Dịch nhanh các mục "Cần nhập tay" trong Trợ lý
Hỗ trợ cả **6 khối**: `Wikilink`, `Infobox`, `Bản mẫu (Template)`, `Quy tắc tự động`, và `<ref>`.
- **Dịch hàng loạt theo khối:** Bấm **`Dịch AI`** ở trên cùng. App sẽ tự tìm **20 mục/lần** kèm hiển thị tiến độ **`Dịch X/Y...`**.
- **Dịch lẻ từng dòng:** Bấm icon ✨ nhỏ cạnh ô nhập của dòng đó.
- Các mục do AI điền sẽ gắn nhãn **`AI`** để dễ đối chiếu.

### B. Dịch Bulk Prose (bảng Tra cứu → Bulk Prompt)
- Bấm **`Dịch N đoạn bằng AI`** để dịch tự động toàn bộ đoạn văn.

### C. Dịch / Trau chuốt đoạn đang bôi đen
1. Bôi đen một đoạn văn bản trong trình soạn thảo.
2. Nhấn **chuột phải** → chọn **Dịch bằng AI** hoặc **Trau chuốt bằng AI**.
3. Xem kết quả trong popup, sau đó chọn **Chèn thay thế**, **Sao chép** hoặc **Đóng** (`Esc`).

## 4. Xử lý lỗi thường gặp
- **HTTP 401 / 403:** API Key sai, hết hạn hoặc chưa bật quyền gọi API. Kiểm tra lại key tại **Cài đặt → AI**.
- **HTTP 429:** Vượt giới hạn của nhà cung cấp. Đợi vài giây rồi thử lại hoặc quay lại thử dịch từng dòng.
- **Hết thời gian chờ / Không kết nối được:** Kiểm tra mạng, `Base URL` hoặc đảm bảo Ollama đang chạy trên `http://localhost:11434`.
