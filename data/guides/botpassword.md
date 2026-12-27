BotPassword là một loại mật khẩu của MediaWiki, cho phép Ether Editor đăng nhập và xuất bản bài viết thay mặt tài khoản của bạn mà không cần dùng mật khẩu tài khoản chính.

> Chỉ cần tạo **1 lần** trên bất kỳ Wiki nào, sau đó có thể sử dụng liên thông.

## Bước 1: Mở trang Đặc biệt:BotPasswords trên Fandom

Đăng nhập tài khoản Fandom của bạn, sau đó mở một trong các đường dẫn sau:

- [Genshin Impact Wiki](https://genshin-impact.fandom.com/vi/wiki/Đặc_biệt:BotPasswords)
- [Honkai: Star Rail Wiki](https://honkai-star-rail.fandom.com/vi/wiki/Đặc_biệt:BotPasswords)
- [Zenless Zone Zero Wiki VI](https://zenless-zone-zero.fandom.com/vi/wiki/Đặc_biệt:BotPasswords)

## Bước 2: Đặt tên cho Bot

1. Ở mục **Tạo mật khẩu bot mới** hãy nhập tên bot, ví dụ: `EtherBot`.
2. Bấm **Tạo** để chuyển sang màn hình chọn quyền.

## Bước 3: Chọn các quyền cần thiết

Tích chọn tối thiểu các quyền sau để Ether Editor kiểm tra và xuất bản trang:

- **Quyền cơ bản**
- **Sửa đổi các trang đã tồn tại** để cập nhật bài đã tồn tại
- **Tạo, sửa đổi và di chuyển trang** để đăng bài viết mới

Các mục còn lại (như giới hạn IP) có thể để trống. Sau đó bấm **Tạo**.

## Bước 4: Sao chép thông tin và nhập vào Ether Editor

Fandom sẽ hiển thị **Tên tài khoản Bot** và **Mật khẩu Bot** (chỉ hiện đầy đủ một lần ngay lúc tạo):

```text
Mật khẩu mới để đăng nhập vào Meow@EtherBot là (gì gì đó). Xin hãy ghi lại mật khẩu này để sử dụng về sau.
```
Vậy:
Tên tài khoản Bot sẽ là:  Meow@EtherBot
Mật khẩu Bot sẽ là:       (gì gì đó)
(Chuỗi (gì gì đó) là một chuỗi ngẫu nhiên)


1. Trong Ether Editor, mở **Cài đặt** (`Ctrl+,`) → tab **Fandom (BotPassword)** (hoặc nhập trực tiếp ở Bước 4 của màn hình Thiết lập ban đầu).
2. Dán đúng dạng `TenNguoiDung@TenBot` vào ô **Tài khoản Bot** và dán mật khẩu vào ô **Mật khẩu Bot**.
3. Bấm **Kiểm tra kết nối**. Hiện thông báo **Kết nối thành công**, bấm **Lưu thay đổi** hoặc **Hoàn tất**.

## Lưu ý

- Mật khẩu Bot được Ether Editor mã hóa trước khi lưu
- Nếu quên mật khẩu Bot hoặc nghi ngờ lộ thông tin, quay lại trang `Đặc biệt:BotPasswords` để **Đặt lại mật khẩu** hoặc **Xóa** tên bot cũ.
