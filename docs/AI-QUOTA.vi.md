# Hạn mức AI trong PixelPerch 1.9.0

Chọn **AI → Hạn mức AI → Cả hai** để so sánh số còn lại của kỳ 5 giờ và kỳ 7 ngày. Ảnh trong hướng dẫn dùng dữ liệu minh họa.

![So sánh hai kỳ của năm dịch vụ](pictures/ai-quota-both.png)

[Tải PixelPerch AI mới nhất cho x64 hoặc ARM64](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest)

## Kết nối Web một lần

1. Mở **AI → Hạn mức AI → Web → thẻ dịch vụ**. Bấm **Kết nối và mở hướng dẫn** để đăng ký kết nối cho người dùng Windows hiện tại. PixelPerch mở trang hướng dẫn và thư mục tiện ích. Nếu đã đăng ký nhưng dịch vụ chưa bật, chọn **Mở hướng dẫn**.
2. Trong Chrome, Edge hoặc Brave, mở `chrome://extensions`, `edge://extensions` hoặc `brave://extensions`. Bật **Chế độ dành cho nhà phát triển**. Chọn **Tải tiện ích đã giải nén** (Load unpacked) rồi chọn thư mục `extensions\ai-quota` chứa `manifest.json` của bản đang chạy.
3. Trong tiện ích **PixelPerch · AI quota**, giữ đích **Web**, bấm **Bật cả 5** hoặc chỉ bật những dịch vụ bạn dùng. Cấp quyền cho các trang đã chọn. Đăng nhập trong cùng hồ sơ trình duyệt.
4. Mở Hạn mức AI. Cả Ứng dụng và Web đều được kiểm tra, mỗi nguồn có dữ liệu riêng. Nếu bạn vừa đăng nhập và trình duyệt trở về trang chính hoặc trang hạn mức được hỗ trợ, tiện ích có thể tự thử lại trong tab nền. Nếu vẫn thiếu số, trên thẻ Web đã kết nối, bấm **Đồng bộ trên trình duyệt** hoặc **Đồng bộ**. Một tab mới mở đúng hồ sơ đã kết nối. Nếu cần, đăng nhập rồi mở bảng hạn mức ngay trong tab đó. Giữ tab ở phía trước. Trong tối đa 90 giây, tiện ích chỉ thử đọc hạn mức của dịch vụ đã chọn trên tab này. Tiện ích không bấm nút, chuyển trang hay đóng tab giúp bạn.
5. Khi có số, bạn có thể đóng các tab AI và cửa sổ tiện ích. Giữ một cửa sổ trình duyệt thường của hồ sơ đó mở. Lần sau chỉ cần mở Hạn mức AI hoặc ghim một kỳ để tự cập nhật. Bấm **Làm mới** trong chi tiết để yêu cầu riêng dịch vụ đó.

Trong bản đã cài hoặc giải nén, bạn có thể mở lại [hướng dẫn kết nối ngoại tuyến](CONNECT-AI.html) từ `docs\CONNECT-AI.html`. Trang này có nút sao chép địa chỉ trình duyệt và đường dẫn tiện ích trên máy. Khi đọc trên GitHub, hãy dùng các bước ở trên vì GitHub hiển thị mã HTML.

![Kết nối trong PixelPerch](pictures/ai-sync-browser.png)

![Các công tắc trong tiện ích, minh họa sau khi kết nối](pictures/ai-extension.png)

Vào **Tùy chọn** để kiểm tra kết nối. **5/5** nghĩa là tiện ích đang chờ yêu cầu cho cả năm dịch vụ ở đích đó. **0/5** nghĩa là chưa có kênh đang hoạt động. Dịch vụ đã kết nối vẫn có thể cần đăng nhập hoặc thiếu số phần trăm. Nếu chỉ dùng Web, bạn có thể để **Hồ sơ app** ở 0/5.

![Ví dụ về kết nối với trình duyệt](pictures/ai-sync-connected.png)

**Nâng cấp tại chỗ.** Sau khi cập nhật PixelPerch, hãy nạp lại tiện ích ở trang quản lý tiện ích của từng hồ sơ. Kiểm tra phiên bản tiện ích **1.6.0** và các công tắc dịch vụ để dùng được nút đồng bộ trên trình duyệt.

**Nâng cấp từ tiện ích cũ.** Nếu đã đăng ký Web bằng script của 1.5.0, ngắt kết nối cũ bằng lệnh ở cuối trang trong thư mục bản cũ. Gỡ tiện ích cũ, rồi tải bản mới. Từ 1.3.0, tiện ích có ID cố định `gjenobddmemaobobkeahbnbcnkiobhgd`. Lần đầu kết nối từ giao diện không cần nhập ID hoặc chạy PowerShell. Khi thay thư mục bản ZIP, nếu thấy **Bản cũ đang kết nối**, bấm **Chuyển kết nối sang đây** trong bản mới. Thao tác này đổi cả ba đăng ký Chrome, Edge và Brave của người dùng Windows hiện tại khi cùng trỏ tới một bản ZIP được nhận diện. Các tệp cũ vẫn được giữ nguyên. Gỡ tiện ích cũ rồi nạp từ thư mục mới và cấp lại quyền cho dịch vụ cần dùng. Nếu không nhận diện được, hãy ngắt kết nối từ bản cũ trước.

## Chọn tài khoản cho Ứng dụng

Trên thẻ **Ứng dụng** đang có số từ máy, bấm **Đồng bộ** để đọc lại nguồn cục bộ. Nếu máy chưa có số nhưng Web có, bấm **Xem Web** để mở đúng dịch vụ. Nếu cả hai chưa có số, kết nối trình duyệt theo các bước trên. Khi bấm đồng bộ từ nguồn cục bộ đang thiếu số, PixelPerch chuyển sang Web để bạn thấy kết quả sau khi đăng nhập. Chỉ xác nhận **Dùng Web** nếu app và Web thật sự dùng cùng tài khoản, không gian làm việc và hạn mức. PixelPerch không tự gộp hai nguồn.

Để tự chọn nguồn, mở **Ứng dụng → thẻ dịch vụ → Tùy chọn**. Dùng hai mũi tên để xem từng lựa chọn và phần giải thích. Bấm **Chọn nguồn này** để lưu riêng cho dịch vụ đó.

![Chọn nguồn tự động cho từng thẻ ứng dụng](pictures/ai-sync-sources.png)

| Tình huống | Cách chọn |
|---|---|
| Bạn đã đăng nhập Codex, Claude Desktop, Claude Code hoặc Antigravity CLI trên PC | Giữ **Mặc định** để dùng nguồn cục bộ hỗ trợ bên dưới. |
| App và Web dùng cùng tài khoản, cùng không gian làm việc và cùng hạn mức | Kết nối Web ở trên rồi chọn **Dùng Web** trên từng thẻ cần dùng, nhất là Gemini Apps và Grok. Thẻ Ứng dụng có nhãn **Web**. |
| App dùng tài khoản khác Web | Tạo hồ sơ trình duyệt thứ hai, đăng nhập tài khoản của app rồi tải cùng tiện ích vào hồ sơ đó. Trước khi bật dịch vụ, chọn đích **Hồ sơ app** trong tiện ích. Chọn **Hồ sơ app** trong thẻ Ứng dụng tương ứng. Giữ hồ sơ này mở. Số sẽ có nhãn **Hồ sơ** và được lưu riêng. |
| Ứng dụng Windows có bảng hạn mức truy cập được | Chọn **Tự đọc app**. Khi thiếu số cục bộ còn hạn, PixelPerch tìm bảng hạn mức đang hiện bằng Windows UI Automation. Để bảng hạn mức hiển thị. Cửa sổ thu nhỏ, trang chat, trình duyệt và ứng dụng web cài dưới dạng PWA không phải nguồn cho chế độ này. |

**Dùng Web** và **Hồ sơ app** dùng hạn mức do dịch vụ hiển thị cho tài khoản đó trên Web. PixelPerch không đọc điện thoại hay tự lấy phiên đăng nhập từ ứng dụng khác. Nếu gói tách riêng hạn mức theo thiết bị, hai lựa chọn này có thể không phản ánh phần chỉ dùng trong app. Mỗi đích nhận đồng bộ từ một hồ sơ trình duyệt tại một thời điểm. Tắt mọi công tắc trong tiện ích trước khi đổi đích.

## Năm dịch vụ

| Dịch vụ | Nguồn cục bộ mặc định | Trang Web để đối chiếu |
|---|---|---|
| GPT · Codex | Công cụ Codex đã đăng nhập trên PC. | [ChatGPT → Settings → Usage](https://chatgpt.com/#settings/Usage) hoặc [Codex Usage](https://chatgpt.com/codex/cloud/settings/usage). [Một số gói dùng chung hạn mức](https://help.openai.com/en/articles/20001625-understanding-chatgpt-and-codex-shared-usage-limits). |
| Claude | Claude Code qua kết nối tùy chọn ở dưới hoặc bản ghi dùng gần nhất của Claude Desktop nếu chưa có tệp Claude Code. Bỏ qua lịch sử trộn nhiều tổ chức. | [Claude → Settings → Usage](https://claude.ai/settings/usage). Đọc phiên và tổng tuần cho tất cả mô hình. |
| Antigravity | Antigravity CLI từ 1.5.22 với `agy usage --json` và tài khoản hỗ trợ. | [Antigravity Web](https://antigravity.google.com/) → [Settings → Usage](https://antigravity.google/docs/settings/). Các nhóm Gemini và Claude/GPT ở đây thuộc Antigravity. |
| Gemini Apps | Chọn **Dùng Web**, **Hồ sơ app** hoặc **Tự đọc app** khi có bảng Windows phù hợp. | [Gemini → Hạn mức sử dụng](https://gemini.google.com/usage). Thẻ này độc lập với Antigravity. Chỉ đọc phần có nhãn kỳ rõ ràng. |
| Grok | Chọn một trong ba nguồn như Gemini Apps. | [Grok Dashboard → Usage](https://grok.com/dashboard/usage) hoặc [Settings → Usage](https://grok.com/?_s=usage). Chỉ đọc tổng [hạn mức tuần](https://docs.grok.com/build/agents-window/help/models-and-usage/usage-limits). Bỏ qua số dư tín dụng, gói tháng cũ và phần dùng của từng tính năng. |

## Xem, ghim và làm mới

![Vòng đo với thời gian đặt lại và cảnh báo khi còn ít](pictures/ai-quota.png)

- **Còn lại** là phần bạn vẫn dùng được. Đã dùng 72% nghĩa là còn 28%. Mức còn từ 20% trở xuống được tô đỏ. Mỗi kỳ có giới hạn riêng.
- **Cả hai** giữ đúng cột 5 giờ và 7 ngày. Dấu **—** là kỳ không có số hợp lệ. **0%** là hết thật. Đồng hồ bên cạnh mỗi phần trăm cho biết giờ đặt lại của riêng kỳ đó theo giờ Windows. Nếu khác ngày hôm nay, bảng ghi thêm ngày/tháng. Ví dụ **02/01 08:30** là 8 giờ 30 ngày 2 tháng 1.
- **5 giờ** hoặc **7 ngày** ưu tiên kỳ bạn chọn. Nếu chỉ có một kỳ, đọc nhãn ngay dưới vòng. Với nhiều nhóm cùng kỳ, bảng chọn nhóm còn ít nhất và ghi tên. Bấm thẻ để xem chi tiết từng nhóm, nút **1/2 ›** để sang trang tiếp, **← Tổng quan** để về danh sách và **Trợ lý** để mở trình khởi chạy cũ.
- **Cập nhật** trong chi tiết là lúc PixelPerch nhận số liệu, giúp bạn biết số còn mới không. Mỗi kỳ có giờ đặt lại và đếm ngược riêng nếu nguồn cung cấp. Khi thiếu mốc rõ ràng, đồng hồ hiện **—** dù vẫn có thể còn số phần trăm. Bản ghi hết hiệu lực khi tới giờ đặt lại hoặc quá 15 phút.
- Khi bật mở bằng chuột, rê ra để thu gọn rồi rê lại để tiếp tục đúng chỗ. **Ghim** đưa một kỳ lên thanh thu gọn trong phiên này. Bấm lại hình ghim hoặc chọn **Trợ lý → Đã ghim … ×** để bỏ. Đổi nguồn của thẻ Ứng dụng sẽ bỏ ghim cũ cho thẻ đó.

![Chi tiết và nút ghim](pictures/ai-quota-details.png)

Khi bảng mở, PixelPerch kiểm tra nguồn Ứng dụng mỗi 90 giây và tệp Web trên máy mỗi 30 giây. Khi thu gọn, chỉ nguồn ghim được kiểm tra, mỗi 3 phút với app hoặc 30 giây với tệp trình duyệt. Tiện ích dùng tối đa **một tab nền tạm mỗi hồ sơ tại một thời điểm** khi bạn bật dịch vụ, khi cần số mới hoặc khi bạn yêu cầu làm mới. Sau một lần đọc thành công, mỗi dịch vụ thường chờ 5 phút trước khi tự tải lại. Khi tới mốc đặt lại hoặc bấm làm mới, khoảng cách tối thiểu là 30 giây. Nếu bị chuyển đến đăng nhập, lịch tự thử lại là 15 phút. Nếu bạn quay về trang chính hoặc trang hạn mức được hỗ trợ, tiện ích có thể thử sớm hơn sau tối thiểu 30 giây. Bạn có thể chọn **Đồng bộ trên trình duyệt** để đăng nhập sớm hơn.

Nếu bạn chuyển sang tab tạm, ghim, chuyển cửa sổ hoặc nhóm tab đó thì tiện ích nhường lại cho bạn. Các lần tải có thể xuất hiện trong lịch sử và sử dụng mạng. Khi bảng đóng và không ghim, PixelPerch ngừng yêu cầu cập nhật định kỳ. Ngay cả khi bảng đã đóng, việc mở trang chính hoặc trang hạn mức của dịch vụ đã bật trong tab đang hiện có thể kích hoạt một lần thử lại khi số đã cũ hoặc bị thiếu. Tiện ích chỉ đối chiếu địa chỉ trong bộ nhớ để nhận diện dịch vụ rồi dùng tab nền riêng. Nó không lưu địa chỉ hoặc đọc nội dung tab vừa mở để phát hiện đăng nhập. Tác vụ đang chạy có thể hoàn tất. Tiện ích duy trì kênh chờ trên máy nếu vẫn bật dịch vụ.

## Đổi giao diện

Mở **Cài đặt → Giao diện**. Rê chuột trên từng mẫu để xem trước thanh thu gọn và bảng mở rộng. Nhấp vào mẫu để áp dụng. Có **110 chủ đề** tích hợp. Bộ lọc **Mới** gom 15 mẫu chuyển ba màu, gồm 8 sáng và 7 tối. Hãy thử **Cầu vồng**, **Sao băng** hoặc **Tia laser**. Dùng **Tất cả**, **Sáng** hoặc **Tối** để duyệt theo màu và mũi tên để chuyển trang. Bản cài mới chọn **Sương mai**. Các màu bạn đã tự đặt trong tệp cấu hình vẫn được ưu tiên.

Cuộn qua bộ chủ đề để chỉnh riêng **Hạn mức AI**. Chọn **Sáng**, **Tự động** theo chủ đề đang dùng hoặc **Tối**. Ngay bên dưới, **Kiểu hiển thị hạn mức** cho phép chọn mặc định **Vòng tròn**, **Thanh ngang** hoặc **5 giờ + 7 ngày**.

![Bảng thanh ngang với số liệu minh họa](pictures/ai-quota-bars.png)

![Chế độ Tự động với chủ đề Cực quang](pictures/ai-quota-night.png)

![Trang đầu bộ chủ đề](pictures/ai-themes.png)

![Một trang trong bộ lọc Mới](pictures/ai-themes-dark.png)

## Dùng bản cài đặt

Tải [PixelPerch AI](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest) và chọn **PixelPerch-Setup.exe** cho máy Intel hoặc AMD, hoặc **PixelPerch-Setup-arm64.exe** cho Windows ARM64. Tệp cài chưa ký Authenticode. Trình cập nhật kiểm tra chữ ký riêng của bản fork.

Trình cài đặt mặc định dùng thư mục `%LOCALAPPDATA%\Programs\PixelPerch AI`. Mở thư mục này khi cần kết nối Web hoặc Claude Code. Trình cài tạo lối tắt **PixelPerch AI** trong Start và bật kiểm tra cập nhật. Nếu đã có bản gốc, bản AI sẽ tắt tự khởi động trong lần cài đầu. Hai bản có thể lưu trên máy cùng lúc nhưng chỉ chạy một bản. Nếu bản gốc đã đăng ký nhận thông báo Windows, bản AI giữ nguyên đăng ký đó và có thể không nhận được thông báo.

## Mở bản chạy trực tiếp

1. Giải nén **toàn bộ ZIP vào thư mục mới** mà bạn có quyền ghi. Giữ nguyên thư mục bản cũ vì mỗi bản lưu cài đặt và dữ liệu riêng trong `data` cạnh `pixelperch.exe`.
2. Nếu PixelPerch đang chạy, nhấp phải biểu tượng cạnh đồng hồ Windows rồi chọn **Thoát**. Mở `pixelperch.exe` trong thư mục vừa giải nén.
3. Đưa chuột lên thanh nhỏ ở mép trên màn hình. Mở tab **AI**. Tab này mặc định hiện **Trợ lý**. Bấm **Hạn mức AI** ngay bên cạnh.

Bản ZIP dùng tiếng Việt, tắt kiểm tra cập nhật và tắt chạy cùng Windows. Nếu thiếu tab AI, nhấp phải biểu tượng PixelPerch rồi mở **Cài đặt → Tab** để bật lại. Chỉ nên cho một bản tự chạy khi đăng nhập. Kể từ 1.5.0, cả hai bản cài và ZIP của PixelPerch AI đều dùng nguồn cập nhật của fork.

## Kết nối Claude Code nếu cần

Để lấy phần trăm và giờ đặt lại từ Claude Code, mở PowerShell trong thư mục chứa `pixelperch.exe` rồi chạy lệnh sau.

```powershell
.\scripts\connect-claude.ps1 -Exe (Resolve-Path .\pixelperch.exe).Path
```

Nếu Claude Code chạy lệnh qua PowerShell vì máy không có Git Bash, thêm `-PowerShell` vào cuối lệnh. Mở lại Claude Code và dùng như bình thường. Dữ liệu bắt đầu xuất hiện sau phản hồi đầu tiên nếu gói của bạn cung cấp hạn mức.

Script giữ nguyên `statusLine` do bạn tự cấu hình. Trước khi sửa tệp `settings.json` có sẵn, script tạo bản sao `settings.json.pixelperch-*.bak` ngay cạnh tệp đó. Hãy giữ bản sao này riêng tư.

## Khi không thấy số

- **Chưa kết nối** trong tiện ích thường do chưa bấm **Kết nối và mở hướng dẫn** trong PixelPerch, đã chuyển thư mục hoặc một hồ sơ khác đang giữ cùng đích. Đảm bảo dùng đúng bản, chọn đúng hồ sơ rồi bấm **Cập nhật ngay** trong tiện ích.
- **Đăng nhập**, **Cài CLI**, **Mở hạn mức app** hoặc **Hết thời gian chờ** cho biết cần kiểm tra đúng tài khoản, công cụ, cửa sổ hay mạng. Nếu đang dùng Claude Code, số mới xuất hiện khi chính Claude Code cung cấp dữ liệu.
- **Chưa đọc được phần trăm** có thể do trang thay đổi, ngôn ngữ khác, gói không có phần trăm hoặc không có nhãn rõ ràng. Mở **Tùy chọn → Xem mức dùng** để đối chiếu. Hiện hỗ trợ nhãn tiếng Anh và tiếng Việt. Không ước lượng phần trăm từ số lượt, chi phí, độ dài thanh màu hay tin nhắn.
- Trên cả hai nguồn, chọn **Tùy chọn → Nhập số liệu → Dán** để xem trước và xác nhận trong một phút. Với Ứng dụng, bạn cũng có thể chọn **Đọc app**. Bản nhập app chỉ nằm trong bộ nhớ đến khi gỡ hoặc thoát. Chọn **Đã nhập → Gỡ** để quay lại nguồn tự động. Với Web, bạn có thể mở **Xem và gửi thủ công** trong tiện ích để kiểm tra từng số.

## Ngắt kết nối và xóa dữ liệu

Tắt công tắc dịch vụ hoặc chọn **Tắt tất cả** trong tiện ích của từng hồ sơ để gỡ quyền các trang đó. Trong PixelPerch, chọn **Web → thẻ dịch vụ → Tùy chọn → Ngắt trình duyệt** để gỡ kết nối của bản đang chạy. Gỡ tiện ích trong từng hồ sơ nếu không dùng nữa. Chọn lại nguồn **Mặc định** để ngừng tự đọc cửa sổ ứng dụng.

Với bản cũ từng kết nối Web bằng script, hoặc khi ngắt Claude Code, mở PowerShell trong thư mục tương ứng và chạy đúng dòng cần dùng.

```powershell
.\scripts\connect-quota.ps1 -Exe (Resolve-Path .\pixelperch.exe).Path -Disconnect
.\scripts\connect-claude.ps1 -Exe (Resolve-Path .\pixelperch.exe).Path -Disconnect
```

Ngắt kết nối giữ lại bản ghi gần nhất. Nếu muốn xóa, thoát PixelPerch rồi chỉ xóa các tệp `quota-*-web.json`, `quota-*-profile.json` hoặc `quota-claude-app.json` bên trong `data` của bản đó. Xóa tệp Claude Code cũng cho phép đọc lại Claude Desktop.

## Quyền riêng tư

Trang hướng dẫn chạy ngoại tuyến. Khi bạn bấm liên kết dịch vụ hoặc tiện ích tải trang, trình duyệt liên hệ trực tiếp với trang đó bằng phiên đăng nhập của hồ sơ. Công cụ Codex và Antigravity đã cài cũng có thể liên hệ với OpenAI và Google khi đọc hạn mức. Nếu vẫn bật dịch vụ, tiến trình kết nối trên máy có thể tiếp tục chờ tín hiệu từ PixelPerch. Việc nối lại kênh chờ không tải trang AI.

Tiện ích chỉ xin quyền cho các trang bạn bật. Kênh kết nối trên máy chỉ truyền yêu cầu đồng bộ, đích, số liệu hạn mức có cấu trúc hoặc mã trạng thái. PixelPerch không yêu cầu cookie, mật khẩu hay khóa API. Bản ghi trên máy không chứa địa chỉ trang, hội thoại hoặc tên tài khoản. Chức năng dán thủ công có thể đưa số liệu vào lịch sử hoặc đồng bộ bảng tạm của hệ điều hành. [Xem chi tiết](../PRIVACY.md).
