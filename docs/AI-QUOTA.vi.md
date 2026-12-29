# Xem hạn mức AI trong PixelPerch

## Mở bản chạy trực tiếp

1. Giải nén **toàn bộ ZIP vào thư mục mới** mà bạn có quyền ghi. Giữ nguyên thư mục bản cũ vì mỗi bản lưu cài đặt và dữ liệu riêng trong `data` cạnh `pixelperch.exe`.
2. Nếu PixelPerch đang chạy, nhấp phải biểu tượng cạnh đồng hồ Windows rồi chọn **Thoát**. Mở `pixelperch.exe` trong thư mục vừa giải nén.
3. Đưa chuột lên thanh nhỏ ở mép trên màn hình. Mở tab **AI**. Tab này mặc định hiện **Trợ lý**. Bấm **Hạn mức AI** ngay bên cạnh.

Bản ZIP dùng tiếng Việt, tắt kiểm tra cập nhật và tắt chạy cùng Windows. Nếu thiếu tab AI, nhấp phải biểu tượng PixelPerch rồi mở **Cài đặt → Tab** để bật lại. Chỉ nên cho một bản tự chạy khi đăng nhập. Trình cập nhật có sẵn trỏ tới bản gốc và có thể thay thế bản có hạn mức AI nếu bạn bật lại.

## Đọc bảng hạn mức

![Tổng quan bằng số liệu minh họa](pictures/ai-quota.png)

Hai ảnh trong hướng dẫn dùng số liệu minh họa. Ứng dụng chỉ hiện phần trăm khi nhận được dữ liệu hợp lệ từ nguồn đã chọn.

**Còn lại** là phần trăm bạn vẫn có thể dùng. Ví dụ, nếu trang gốc ghi đã dùng 72%, PixelPerch hiện **28% còn lại**. Mỗi kỳ có giới hạn riêng. Hết hạn mức tuần vẫn có thể khiến bạn phải chờ dù kỳ 5 giờ còn nhiều.

- Chọn **Ứng dụng** hoặc **Web** ở bên phải để đổi nguồn. Hai nguồn có thể đăng nhập khác tài khoản. PixelPerch luôn hiển thị riêng từng nguồn.
- Chọn **5 giờ** hoặc **7 ngày** để ưu tiên kỳ muốn xem. Nếu dịch vụ chỉ báo một kỳ, hãy đọc nhãn ngay dưới thanh. Khi có nhiều nhóm cùng kỳ, bảng chọn nhóm còn ít nhất.
- Bấm vào một dịch vụ để xem từng kỳ, giờ đặt lại theo đồng hồ máy và nút **Xem mức dùng**. Nếu có nhiều dòng, bấm **1/2 ›** để xem tiếp.
- Bấm hình ghim để hiện nhanh một hạn mức khi thanh thu gọn. Bấm lại hoặc chọn **Trợ lý → Đã ghim … ×** để bỏ ghim. Ghim có hiệu lực trong phiên này. Khi đóng bảng, PixelPerch chỉ kiểm tra nguồn đã ghim, 3 phút một lần với ứng dụng hoặc 30 giây một lần với dữ liệu Web trên máy.

![Chi tiết hai kỳ và vị trí ghim, dùng số liệu minh họa](pictures/ai-quota-details.png)

## Nguồn Ứng dụng

| Dịch vụ | Cách lấy số liệu |
|---|---|
| **Codex** | Đăng nhập ứng dụng Codex hoặc Codex CLI trên máy. Số liệu áp dụng cho gói Codex, tách riêng với giới hạn trò chuyện ChatGPT. |
| **Claude** | Nếu chưa có dữ liệu Claude Code, PixelPerch thử đọc lần ghi gần nhất của Claude Desktop. Một số phiên bản không có tệp này hoặc thiếu giờ đặt lại. Nếu lịch sử trộn nhiều tổ chức, PixelPerch bỏ qua để tránh hiển thị nhầm. |
| **Antigravity** | Cần Antigravity CLI từ phiên bản 1.5.22 và tài khoản hỗ trợ `agy usage --json`. Hạn mức Gemini và Claude/GPT ở đây thuộc Antigravity. Gemini Apps và các gói Claude hay ChatGPT riêng có hạn mức khác. |

Khi bảng mở, PixelPerch kiểm tra lại nguồn ứng dụng sau mỗi 90 giây. Bấm **Làm mới** nếu muốn kiểm tra sớm hơn. Claude chỉ có số mới khi Claude Desktop hoặc Claude Code cập nhật dữ liệu.

## Kết nối Web

1. Mở `chrome://extensions`, `edge://extensions` hoặc `brave://extensions`. Bật **Chế độ dành cho nhà phát triển**.
2. Chọn **Tải tiện ích đã giải nén** (*Load unpacked*) rồi chọn thư mục `extensions\ai-quota` trong bản ZIP đã giải nén. Sao chép **ID** gồm 32 chữ cái của **PixelPerch · AI quota**.
3. Mở PowerShell trong thư mục chứa `pixelperch.exe`. Chạy lệnh dưới đây rồi dán ID khi được hỏi. Bạn chỉ cần kết nối một lần cho mỗi bản cài. Mỗi bản nhận một ID.

   ```powershell
   .\scripts\connect-quota.ps1 -Exe (Resolve-Path .\pixelperch.exe).Path -ExtensionId (Read-Host 'ID')
   ```

4. Mở [hạn mức Codex](https://chatgpt.com/codex/settings/usage), [hạn mức Claude](https://claude.ai/settings/usage) hoặc [Antigravity](https://antigravity.google.com/) → **Settings → Usage** theo [hướng dẫn của Google](https://antigravity.google/docs/plans/). Đợi bảng hạn mức hiện rõ bằng tiếng Việt hoặc tiếng Anh.
5. Bấm biểu tượng tiện ích và đối chiếu số liệu. Nếu đúng, bấm **Gửi đến PixelPerch**. Trong **Hạn mức AI → Web**, bấm **Làm mới** hoặc đợi khoảng 10 giây.

**Mỗi lần gửi chỉ cập nhật một dịch vụ.** Để lấy số mới, hãy tải lại trang hạn mức rồi gửi lại. Nút **Làm mới** ở chế độ Web chỉ đọc lại dữ liệu đã gửi trên máy.

## Kết nối Claude Code nếu cần

Để lấy phần trăm và giờ đặt lại từ Claude Code, mở PowerShell trong thư mục chứa `pixelperch.exe` rồi chạy lệnh sau.

```powershell
.\scripts\connect-claude.ps1 -Exe (Resolve-Path .\pixelperch.exe).Path
```

Nếu Claude Code chạy lệnh qua PowerShell vì máy không có Git Bash, thêm `-PowerShell` vào cuối lệnh. Mở lại Claude Code và dùng như bình thường. Dữ liệu bắt đầu xuất hiện sau phản hồi đầu tiên nếu gói của bạn cung cấp hạn mức.

Script giữ nguyên `statusLine` do bạn tự cấu hình. Trước khi sửa tệp `settings.json` có sẵn, script tạo bản sao `settings.json.pixelperch-*.bak` ngay cạnh tệp đó. Hãy giữ bản sao này riêng tư.

## Khi không thấy số

- **Dữ liệu cũ** hiện sau 15 phút hoặc khi đã qua giờ đặt lại. Dấu **—** nghĩa là chưa có số liệu mới đáng tin cậy. Hãy cập nhật từ đúng nguồn.
- **Cài CLI**, **Đăng nhập** hoặc **Hết thời gian chờ** cho biết bạn cần kiểm tra ứng dụng tương ứng, tài khoản hoặc kết nối mạng. Với gói chỉ báo số lượt, PixelPerch không tự đổi sang phần trăm.
- Nếu tiện ích không đọc được số, kiểm tra đúng trang, ngôn ngữ và nhãn phần trăm đã dùng hoặc còn lại. Bố cục trang có thể thay đổi. Dùng **Xem mức dùng** để kiểm tra trực tiếp.
- Nếu tiện ích không gửi được, kiểm tra lại ID và đường dẫn tới bản đang chạy. Ngắt kết nối trước khi đổi ID hoặc chuyển thư mục.

## Ngắt kết nối và xóa dữ liệu hạn mức

Mở PowerShell tại thư mục chứa `pixelperch.exe`. Chỉ chạy dòng tương ứng với kết nối muốn gỡ. Bạn có thể thêm `-WhatIf` vào cuối bất kỳ lệnh kết nối hoặc ngắt kết nối nào để xem trước.

```powershell
.\scripts\connect-quota.ps1 -Exe (Resolve-Path .\pixelperch.exe).Path -Disconnect
.\scripts\connect-claude.ps1 -Exe (Resolve-Path .\pixelperch.exe).Path -Disconnect
```

Sau đó gỡ tiện ích trong trình duyệt hoặc mở lại Claude Code. Việc ngắt kết nối giữ lại số liệu lần cuối. Để xóa chúng, thoát PixelPerch và chỉ xóa các tệp `quota-*-web.json` hoặc `quota-claude-app.json` trong `data`. Xóa tệp Claude Code cũng cho phép PixelPerch dùng lại dữ liệu Claude Desktop.

## Quyền riêng tư

Tiện ích chỉ đọc bảng hạn mức khi bạn bấm vào tiện ích. PixelPerch lưu trên máy các thông số hạn mức và thời gian nhận từ Web hoặc Claude Code. Ứng dụng không lưu nội dung hội thoại, cookie hay khóa API trong các tệp này. Khi tra cứu qua Codex và Antigravity, chính công cụ của từng hãng liên hệ với dịch vụ bằng phiên đăng nhập sẵn có.
