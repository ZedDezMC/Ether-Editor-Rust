Tổng hợp các câu hỏi thường gặp (Q&A) khi sử dụng Ether Editor và cách xử lý nhanh.

## Q: Khung Xem trước Fandom báo thiếu WebView2 Runtime thì làm sao?

**A:** Ether Editor dùng **Microsoft Edge WebView2 Runtime** để dựng khung xem trước HTML giống giao diện Fandom. Bạn có 3 cách xử lý:

- **Cài tự động trong app:** Mở **Cài đặt → Hướng dẫn thiết lập ban đầu → Mở lại thiết lập**, chuyển tới **Bước 2 (WebView2)** và bấm **Tải & Cài đặt WebView2**. Cài xong bấm **Kiểm tra lại**.
- **Cài thủ công:** Nếu máy chặn tải tự động, mở [trang chủ của Microsoft](https://developer.microsoft.com/en-us/microsoft-edge/webview2/#download-section) và chọn bản **Evergreen Bootstrapper** để tải và cài đặt.
- **Không cài:** Trong chế độ Xem trước, bấm **Mở bản xem trước trên trình duyệt** để xem bài trên trình duyệt.

## Q: Vì sao kiểm tra kết nối BotPassword báo sai tên tài khoản hoặc sai mật khẩu?

**A:** Thường do một trong các nguyên nhân sau:

- **Sai định dạng tên Bot:** Phải nhập đúng dạng `TênNgườiDùng@TênBot` (không có khoảng trắng thừa ở đầu hoặc cuối).
- **Dán nhầm mật khẩu:** Phải dùng **BotPassword** từ trang `Đặc biệt:BotPasswords`, không phải mật khẩu đăng nhập tài khoản Fandom.
- **Thiếu quyền:** Quay lại `Đặc biệt:BotPasswords` và đảm bảo Bot có quyền **Quyền cơ bản**, **Sửa đổi các trang đã tồn tại**, và **Tạo, sửa đổi và di chuyển trang**.
- **Phiên hết hạn:** Nếu báo *"Đăng nhập hết hiệu lực"*, bấm **Kiểm tra kết nối** lại trong Cài đặt rồi thử xuất bản lại.

## Q: Khi xuất bản bị báo xung đột chỉnh sửa thì làm gì?

**A:** Lỗi *"Vừa có người khác sửa bài này, hãy kiểm tra lại trước khi đăng"* xuất hiện khi bài trên Wiki vừa có người khác cập nhật sau lúc bạn bắt đầu biên tập.

1. Bấm **Mở trang Wiki** trong hộp thoại Xuất bản để xem lịch sử chỉnh sửa mới nhất.
2. Đối chiếu các thay đổi quan trọng để tránh ghi đè đóng góp của thành viên khác.
3. Cập nhật lại nội dung trong Ether Editor rồi mới bấm **Xác nhận xuất bản**.

## Q: Tải dữ liệu TextMap bị gián đoạn hoặc chưa thấy phiên bản game mới?

**A:** Dữ liệu TextMap mỗi game khá lớn (>100 MB):

- Nếu mạng chập chờn bị ngắt giữa chừng, bấm **Hủy tải** rồi bấm **Tải dữ liệu** lại ở Trang chủ.
- Để kiểm tra thủ công, mở `Ctrl+K` và chọn **Kiểm tra cập nhật TextMap**.

## Q: Không thể cập nhật được Ether Editor, phải làm sao?

**A:** Hãy đi đến [GitHub chính thức của dự án](https://github.com/ZedDezMC/Ether-Editor-Rust/releases), tải file cài của bản mới nhất và cài thủ công