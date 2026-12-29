# Xem hạn mức AI trong PixelPerch

## Dùng bản cài đặt

Tải [PixelPerch AI](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest) và chọn **PixelPerch-Setup.exe** cho máy Intel hoặc AMD, hoặc **PixelPerch-Setup-arm64.exe** cho Windows ARM64. Tệp cài chưa ký Authenticode. Trình cập nhật kiểm tra chữ ký riêng của bản fork.

Trình cài đặt mặc định dùng thư mục `%LOCALAPPDATA%\Programs\PixelPerch AI`. Mở thư mục này khi cần kết nối Web hoặc Claude Code. Trình cài tạo lối tắt **PixelPerch AI** trong Start và bật kiểm tra cập nhật. Nếu đã có bản gốc, bản AI sẽ tắt tự khởi động trong lần cài đầu. Hai bản có thể lưu trên máy cùng lúc nhưng chỉ chạy một bản. Nếu bản gốc đã đăng ký nhận thông báo Windows, bản AI giữ nguyên đăng ký đó và có thể không nhận được thông báo.

## Mở bản chạy trực tiếp

1. Giải nén **toàn bộ ZIP vào thư mục mới** mà bạn có quyền ghi. Giữ nguyên thư mục bản cũ vì mỗi bản lưu cài đặt và dữ liệu riêng trong `data` cạnh `pixelperch.exe`.
2. Nếu PixelPerch đang chạy, nhấp phải biểu tượng cạnh đồng hồ Windows rồi chọn **Thoát**. Mở `pixelperch.exe` trong thư mục vừa giải nén.
3. Đưa chuột lên thanh nhỏ ở mép trên màn hình. Mở tab **AI**. Tab này mặc định hiện **Trợ lý**. Bấm **Hạn mức AI** ngay bên cạnh.

Bản ZIP dùng tiếng Việt, tắt kiểm tra cập nhật và tắt chạy cùng Windows. Nếu thiếu tab AI, nhấp phải biểu tượng PixelPerch rồi mở **Cài đặt → Tab** để bật lại. Chỉ nên cho một bản tự chạy khi đăng nhập. Kể từ 1.5.0, cả hai bản cài và ZIP của PixelPerch AI đều dùng nguồn cập nhật của fork.

## Đọc bảng hạn mức

![Tổng quan bằng số liệu minh họa](pictures/ai-quota.png)

Các ảnh trong hướng dẫn dùng số liệu minh họa. Ứng dụng chỉ hiện phần trăm khi nhận được dữ liệu hợp lệ từ nguồn đã chọn.

**Còn lại** là phần trăm bạn vẫn có thể dùng. Ví dụ, nếu trang gốc ghi đã dùng 72%, PixelPerch hiện **28% còn lại**. Mỗi kỳ có giới hạn riêng. Hết hạn mức tuần vẫn có thể khiến bạn phải chờ dù kỳ 5 giờ còn nhiều.

- Chọn **Ứng dụng** hoặc **Web** ở bên phải để đổi nguồn. Hai nguồn có thể đăng nhập khác tài khoản. PixelPerch luôn hiển thị riêng từng nguồn.
- Chọn **5 giờ** hoặc **7 ngày** để ưu tiên kỳ muốn xem. Nếu dịch vụ chỉ báo một kỳ, hãy đọc nhãn ngay dưới vòng tròn. Khi có nhiều nhóm cùng kỳ, bảng chọn nhóm còn ít nhất.
- Bấm vào thẻ dịch vụ để xem từng kỳ, giờ đặt lại theo đồng hồ máy và nút **Xem mức dùng**. Bấm **1/2 ›** để xem tiếp nếu có nhiều kỳ. Bấm **← Tổng quan** để quay lại danh sách.
- Khi chế độ mở bằng chuột đang bật, di chuột ra cho thanh thu gọn rồi rê lại để tiếp tục ở đúng màn hình vừa xem. Thao tác này không cần ghim. Nếu chủ động chọn tab khác, PixelPerch sẽ nhớ lựa chọn mới.
- Bấm hình ghim để hiện nhanh một hạn mức khi thanh thu gọn. Bấm lại hoặc chọn **Trợ lý → Đã ghim … ×** để bỏ ghim. Ghim có hiệu lực trong phiên này. Khi đóng bảng, PixelPerch chỉ kiểm tra nguồn đã ghim, 3 phút một lần với ứng dụng hoặc 30 giây một lần với dữ liệu Web trên máy.

![Chi tiết hai kỳ và vị trí ghim, dùng số liệu minh họa](pictures/ai-quota-details.png)

## Đổi giao diện

Mở **Cài đặt → Giao diện**. Rê chuột trên từng mẫu để xem trước thanh thu gọn và bảng mở rộng. Nhấp vào mẫu để áp dụng. Bộ lọc **Tất cả / Sáng / Tối** giúp tìm nhanh một trong 35 chủ đề. Bản cài mới chọn **Sương mai**. Các màu bạn đã tự đặt trong tệp cấu hình vẫn được ưu tiên.

Cuộn qua bộ chủ đề để chỉnh riêng **Hạn mức AI**. Chọn **Sáng**, **Tự động** theo chủ đề đang dùng hoặc **Tối**. Ngay bên dưới, **Kiểu hiển thị hạn mức** cho phép chuyển giữa **Vòng tròn** và **Thanh ngang**.

![Bảng thanh ngang với số liệu minh họa](pictures/ai-quota-bars.png)

![Chế độ Tự động với chủ đề Cực quang](pictures/ai-quota-night.png)

[Xem cả 35 chủ đề](pictures/ai-themes.png)

## Nguồn Ứng dụng

| Dịch vụ | Cách lấy số liệu |
|---|---|
| **GPT · Codex** | Đăng nhập Codex trên máy. PixelPerch hỏi công cụ Codex về tài khoản đang sử dụng. Một số gói [dùng chung hạn mức ChatGPT và Codex](https://help.openai.com/en/articles/20001625-understanding-chatgpt-and-codex-shared-usage-limits). Hãy đối chiếu trong Settings → Usage của đúng tài khoản. |
| **Claude** | Nếu chưa có dữ liệu Claude Code, PixelPerch thử đọc lần ghi hạn mức gần nhất của Claude Desktop. Một số phiên bản thiếu lịch sử hoặc giờ đặt lại. Nếu lịch sử trộn nhiều tổ chức, PixelPerch bỏ qua. |
| **Antigravity** | Cần Antigravity CLI từ 1.5.22 và tài khoản hỗ trợ `agy usage --json`. Các nhóm Gemini và Claude/GPT trong thẻ này thuộc Antigravity. |
| **Gemini Apps** | Mở Cài đặt → Hạn mức sử dụng trong Gemini. Chọn **Đọc app** hoặc **Dán**. Hạn mức này tách riêng với Antigravity. |
| **Grok** | Mở Settings → Usage. Dán phần tổng hạn mức tuần, gồm tiêu đề và phần trăm. Với ứng dụng điện thoại, cần chuyển phần văn bản đó sang máy Windows. PixelPerch bỏ qua số liệu riêng của Chat, Voice, API và số dư tín dụng. |

Khi bảng mở, PixelPerch kiểm tra các nguồn tự động sau mỗi 90 giây. **Làm mới** cho phép kiểm tra sớm hơn. Claude chỉ có số mới khi Claude Desktop hoặc Claude Code cập nhật dữ liệu.

### Đọc từ cửa sổ hoặc dán hạn mức

1. Mở bảng hạn mức ở ứng dụng bạn đang dùng. Để cửa sổ hiển thị trên màn hình. Trong **AI → Hạn mức AI → Ứng dụng**, chọn dịch vụ. Nếu đã có số, bấm **Nhập số liệu** hoặc **Đã nhập**.
2. Chọn **Đọc app**. PixelPerch chỉ thử đọc các nhãn tĩnh trong bảng hạn mức có tên rõ ràng mà ứng dụng cung cấp cho Windows. Bảng bị ẩn, ứng dụng chạy trong trình duyệt hoặc nhiều bảng cùng tên có thể khiến thao tác này không thành công.
3. Hoặc sao chép nguyên phần hạn mức bằng tiếng Việt hoặc tiếng Anh, gồm tên kỳ và phần trăm có nhãn đã dùng hay còn lại. Bấm **Dán**. Tránh sao chép cả trang chứa thông tin cá nhân. Chẳng hạn, “Weekly limit” và “35% used” cho kết quả còn 65%. Với Grok cần tiêu đề riêng như “Weekly SuperGrok Limit”.
4. Kiểm tra các con số. Chỉ bấm **Dùng số này** nếu đúng dịch vụ và tài khoản. Xác nhận trong một phút. Nút **Hủy** giữ số cũ.

Dữ liệu nhập thủ công ở nguồn **Ứng dụng** chỉ nằm trong bộ nhớ và được ưu tiên đến khi bạn bấm **Đã nhập → Gỡ** hoặc thoát ứng dụng. Số nhập thủ công không tự cập nhật. Hãy đọc hoặc dán lại sau khi sử dụng thêm. Đổi nguồn thủ công sẽ gỡ ghim cũ của dịch vụ đó để tránh ghim nhầm tài khoản.

## Nguồn Web

![Nguồn Web với số liệu minh họa](pictures/ai-quota-web.png)

**Cách nhanh** là sao chép riêng phần hạn mức từ trang đang mở, chọn **Web → dịch vụ → Dán** rồi kiểm tra và xác nhận. Bạn có thể dùng cách này mà không cần cài tiện ích.

| Dịch vụ | Trang cần mở |
|---|---|
| ChatGPT / Codex | [ChatGPT](https://chatgpt.com/) → Settings → Usage hoặc [Codex Usage](https://chatgpt.com/codex/settings/usage) |
| Claude | [Settings → Usage](https://claude.ai/settings/usage) |
| Antigravity | [Antigravity](https://antigravity.google.com/) → Settings → Usage theo [hướng dẫn của Google](https://antigravity.google/docs/plans/) |
| Gemini | [Gemini](https://gemini.google.com/app) → Cài đặt → Hạn mức sử dụng theo [hướng dẫn của Google](https://support.google.com/gemini/answer/16275805?hl=vi) |
| Grok | [Grok](https://grok.com/) → Settings → Usage theo [hướng dẫn của Grok](https://grok.com/help/usage-and-limits/how-do-i-check-my-usage) |

### Dùng tiện ích Chrome, Edge hoặc Brave

1. Ở thẻ Web chưa có số, bấm **Tiện ích** để mở thư mục `extensions\ai-quota` bên cạnh chương trình. Mở `chrome://extensions`, `edge://extensions` hoặc `brave://extensions`. Bật **Chế độ dành cho nhà phát triển**.
2. Chọn **Tải tiện ích đã giải nén** (*Load unpacked*) rồi chọn thư mục trên. Sau khi nâng cấp bản cũ, hãy tải lại tiện ích ở trang quản lý.
3. Mở trang hạn mức của đúng tài khoản bằng tiếng Việt hoặc tiếng Anh. Bấm biểu tượng tiện ích rồi đối chiếu số liệu. Chọn **Sao chép**, sau đó trong một phút, chọn **Web → dịch vụ → Dán** và **Dùng số này**. Bản sao của tiện ích chỉ được nhận ở đúng dịch vụ trong Web.

### Tùy chọn gửi trực tiếp đến máy

Nếu muốn dùng nút **Gửi đến PixelPerch**, sao chép **ID** gồm 32 chữ cái của tiện ích trong trang quản lý. Mở PowerShell ở thư mục chứa `pixelperch.exe`, chạy lệnh sau và dán ID khi được hỏi. Bạn chỉ cần kết nối một lần cho mỗi bản cài. Mỗi bản nhận một ID.

```powershell
.\scripts\connect-quota.ps1 -Exe (Resolve-Path .\pixelperch.exe).Path -ExtensionId (Read-Host 'ID')
```

Sau khi đối chiếu, bấm **Gửi đến PixelPerch**. Trong **Hạn mức AI → Web**, bấm **Làm mới** hoặc đợi khoảng 10 giây.

**Mỗi lần gửi hoặc dán chỉ cập nhật một dịch vụ.** Để lấy số mới, hãy tải lại trang hạn mức rồi gửi hoặc dán lại. Nút **Làm mới** ở chế độ Web chỉ đọc lại dữ liệu đã lưu trên máy.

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

Tiện ích chỉ đọc bảng hạn mức khi bạn bấm vào tiện ích. **Sao chép** đưa các trường hạn mức và thời gian đọc vào bảng tạm Windows. Nếu bạn bật lịch sử hoặc đồng bộ bảng tạm, bản sao có thể được lưu ở đó. Chức năng hạn mức chỉ đọc bảng tạm khi bạn bấm **Dán**. PixelPerch lưu trên máy các thông số hạn mức và thời gian nhận từ Web hoặc Claude Code. Ứng dụng không lưu nội dung hội thoại, cookie hay khóa API trong các tệp này. Khi tra cứu qua Codex và Antigravity, chính công cụ của từng hãng liên hệ với dịch vụ bằng phiên đăng nhập sẵn có.
