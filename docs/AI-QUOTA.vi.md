# Hạn mức AI trong PixelPerch 1.12.3

Chọn **AI → Hạn mức AI → Cả hai** để so sánh số còn lại của kỳ 5 giờ và kỳ 7 ngày. Ảnh trong hướng dẫn dùng dữ liệu minh họa.

![So sánh hai kỳ của bốn dịch vụ](pictures/ai-quota-both.png)

[Tải PixelPerch AI mới nhất cho x64 hoặc ARM64](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest)

## Kết nối Web một lần

1. Mở **AI → Hạn mức AI → Web → thẻ dịch vụ**. Bấm **Kết nối và mở hướng dẫn** để đăng ký kết nối cho người dùng Windows hiện tại. PixelPerch mở trang hướng dẫn và thư mục tiện ích. Nếu đã đăng ký nhưng dịch vụ chưa bật, chọn **Mở hướng dẫn**.
2. Trong Chrome, Edge hoặc Brave, mở `chrome://extensions`, `edge://extensions` hoặc `brave://extensions`. Bật **Chế độ dành cho nhà phát triển**. Chọn **Tải tiện ích đã giải nén** (Load unpacked) rồi chọn thư mục `extensions\ai-quota` chứa `manifest.json` của bản đang chạy.
3. Trong tiện ích **PixelPerch · AI quota**, giữ đích **Web**, bấm **Bật cả 4** hoặc chỉ bật những dịch vụ bạn dùng. Cấp quyền cho các trang đã chọn. Đăng nhập trong cùng hồ sơ trình duyệt.
4. Mở Hạn mức AI. Cả app và Web đều được kiểm tra, mỗi nguồn có dữ liệu riêng. Nếu bạn vừa đăng nhập và trình duyệt trở về trang chính hoặc trang hạn mức được hỗ trợ, tiện ích có thể tự thử lại trong tab nền. Nếu vẫn thiếu số, trên thẻ Web đã kết nối, bấm **Đồng bộ trên trình duyệt** hoặc **Đồng bộ**. Một tab mới mở đúng hồ sơ đã kết nối. Nếu cần, đăng nhập rồi mở bảng hạn mức ngay trong tab đó. Giữ tab ở phía trước. Trong tối đa 90 giây, tiện ích chỉ thử đọc hạn mức của dịch vụ đã chọn trên tab này. Tiện ích không bấm nút, chuyển trang hay đóng tab giúp bạn.
5. Khi có số, bạn có thể đóng các tab AI và cửa sổ tiện ích. Giữ một cửa sổ trình duyệt thường của hồ sơ đó mở. Tiện ích vẫn tự kiểm tra khoảng **10 phút một lần** và khi tới mốc đặt lại đã biết, kể cả khi đóng bảng và không ghim. Bấm **Làm mới** trong chi tiết nếu muốn kiểm tra riêng một dịch vụ.

### Có cần mở lại PixelPerch không?

Không cần khởi động lại PixelPerch. Khi kết nối thành công hoặc mở lại cửa sổ trình duyệt thường, tiện ích tự kiểm tra các dịch vụ đến hạn. Mỗi dịch vụ cần bật công tắc và có quyền truy cập trang tương ứng. Quyền đã cấp trước đây không tự bật lại công tắc đã tắt. Khi dùng Claude Code đã cấu hình, kết quả mới của `statusLine` cũng đánh thức bảng hoặc ô ghim tương ứng.

| Thông báo | Cách xử lý |
|---|---|
| Kiểm tra trình duyệt | Đã đăng ký kết nối nhưng chưa thấy tiện ích hoạt động. Mở đúng hồ sơ Chrome, Edge hoặc Brave. Nếu trình duyệt đã mở, kiểm tra tiện ích đang bật và có quyền với dịch vụ. |
| Bật trong tiện ích | Tiện ích đang kết nối nhưng dịch vụ này chưa hoạt động ở đích đã chọn. Mở tiện ích và bật dịch vụ cho Web hoặc Hồ sơ app. |
| Đang kiểm tra… | Có thể tiếp tục dùng ứng dụng. Các trang Web được kiểm tra lần lượt để tiết kiệm RAM. |
| Chưa đọc được phần trăm | Chọn thẻ rồi bấm **Đồng bộ trên trình duyệt**. Đăng nhập nếu cần, mở bảng hạn mức và giữ tab đó ở phía trước. Dịch vụ không công bố số liệu thì PixelPerch không thể suy ra phần trăm. |

**Những trường hợp có thể thiếu giờ reset**

- Codex đôi khi chỉ hiển thị số ngày và giờ đã làm tròn. Nếu không thể xác định chính xác hơn, bảng để trống giờ reset của kỳ đó.
- Claude có thể chuyển tới trang nâng cấp khi gói đang dùng không có mục Usage. Bật quyền tiện ích không thay đổi quyền của gói.
- Antigravity Web hỗ trợ bảng Settings → Usage ở trang Remote. Một số tài khoản chỉ có hạn mức tuần và không ghi thời điểm đặt lại.
- Trên trang Hạn mức sử dụng của Gemini, nhãn ngày và giờ tiếng Việt không ghi múi giờ được đọc theo giờ địa phương của trình duyệt, với độ chính xác đến phút. Kiểm tra múi giờ Windows nếu thấy lệch.

**Đọc lúc** là giờ lấy mẫu trước đây. Biểu tượng đồng hồ bên dưới tỷ lệ còn lại chỉ mốc reset do nguồn cung cấp. Khi thiếu mốc đó, ứng dụng hiển thị dấu gạch ngang. Việc có thể đọc nguồn mới ngay lúc reset phụ thuộc vào dịch vụ và kết nối.

Trong bản đã cài hoặc giải nén, bạn có thể mở lại [hướng dẫn kết nối ngoại tuyến](CONNECT-AI.html) từ `docs\CONNECT-AI.html`. Trang này có nút sao chép địa chỉ trình duyệt và đường dẫn tiện ích trên máy. Khi đọc trên GitHub, hãy dùng các bước ở trên vì GitHub hiển thị mã HTML.

![Kết nối trong PixelPerch](pictures/ai-sync-browser.png)

![Các công tắc trong tiện ích, minh họa sau khi kết nối](pictures/ai-extension.png)

Vào **Kết nối** để kiểm tra. **4/4** nghĩa là cả bốn dịch vụ đã kết nối ở đích đó. **0/4** nghĩa là chưa có kênh đang hoạt động. Dịch vụ đã kết nối vẫn có thể cần đăng nhập hoặc thiếu số phần trăm. Nếu chỉ dùng Web, bạn có thể để **Hồ sơ app** ở 0/4.

![Ví dụ về kết nối với trình duyệt](pictures/ai-sync-connected.png)

**Nâng cấp tại chỗ.** Sau khi cập nhật PixelPerch, vào trang quản lý tiện ích của từng hồ sơ, bấm **Nạp lại** một lần rồi kiểm tra phiên bản **1.8.3** và các công tắc dịch vụ. Trình duyệt có thể vẫn chạy mã cũ cho tới khi bạn nạp lại tiện ích.

**Nâng cấp từ tiện ích cũ.** Nếu đã đăng ký Web bằng script của 1.5.0, ngắt kết nối cũ bằng lệnh ở cuối trang trong thư mục bản cũ. Gỡ tiện ích cũ, rồi tải bản mới. Từ 1.3.0, tiện ích có ID cố định `gjenobddmemaobobkeahbnbcnkiobhgd`. Lần đầu kết nối từ giao diện không cần nhập ID hoặc chạy PowerShell. Khi thay thư mục bản ZIP, nếu thấy **Bản cũ đang kết nối**, bấm **Chuyển kết nối sang đây** trong bản mới. Thao tác này đổi cả ba đăng ký Chrome, Edge và Brave của người dùng Windows hiện tại khi cùng trỏ tới một bản ZIP được nhận diện. Các tệp cũ vẫn được giữ nguyên. Gỡ tiện ích cũ rồi nạp từ thư mục mới và cấp lại quyền cho dịch vụ cần dùng. Nếu không nhận diện được, hãy ngắt kết nối từ bản cũ trước.

## Tự đồng bộ sau khi đăng nhập

**App** và **Web** là hai chế độ xem. Cả hai tự cập nhật sau khi kết nối. Chọn **App** để ưu tiên dữ liệu cục bộ còn hạn. Nếu chưa có và Web có số hợp lệ, thẻ tự hiển thị kết quả với nhãn **Web**. Bấm **Đồng bộ** để thử lại. Không cần chọn nguồn hay dán số mỗi lần. Thẻ **Web** cho phép xem riêng tài khoản trình duyệt.

![Gemini tự hiện kết quả có nhãn Web](pictures/ai-sync-sources.png)

Số có nhãn **Web** thuộc tài khoản trình duyệt. PixelPerch không xác minh hai tài khoản có giống nhau, không trộn các kỳ giữa hai nguồn và không tự đổi nguồn của kỳ đã ghim. Hạn mức riêng trên thiết bị khác có thể khác số trên Web.

- Để đọc thêm bảng hạn mức đang hiện trong ứng dụng Windows khi thiếu dữ liệu cục bộ, vào **App → thẻ dịch vụ → Kết nối → Cho phép đọc app**. Đây là quyền bổ sung. Cửa sổ thu nhỏ, trang chat và trình duyệt không dùng cho cách đọc này.
- Để dùng tài khoản khác, cài tiện ích ở hồ sơ trình duyệt thứ hai, đăng nhập tài khoản đó và chọn **Hồ sơ app** trước khi bật dịch vụ. Giữ hồ sơ mở và chọn **Hồ sơ app** trong phần **Kết nối** của thẻ tương ứng. Mỗi đích nhận số từ một hồ sơ tại một thời điểm.
- Bản nâng cấp giữ lựa chọn riêng trước đây. Nếu đã đặt nguồn riêng, vào **Kết nối → Về tự động** để dùng cách mặc định.

## Bốn dịch vụ

| Dịch vụ | Nguồn cục bộ mặc định | Trang Web để đối chiếu |
|---|---|---|
| GPT · Codex | Công cụ Codex đã đăng nhập trên PC. | [ChatGPT → Settings → Usage](https://chatgpt.com/#settings/Usage) hoặc [Codex Usage](https://chatgpt.com/codex/cloud/settings/usage). [Một số gói dùng chung hạn mức](https://help.openai.com/en/articles/20001625-understanding-chatgpt-and-codex-shared-usage-limits). |
| Claude | Claude Code qua kết nối tùy chọn ở dưới hoặc bản ghi dùng gần nhất của Claude Desktop nếu chưa có tệp Claude Code. Bỏ qua lịch sử trộn nhiều tổ chức. | [Claude → Settings → Usage](https://claude.ai/settings/usage). Đọc phiên và tổng tuần cho tất cả mô hình. |
| Antigravity | Antigravity CLI từ 1.5.22 với `agy usage --json` và tài khoản hỗ trợ. | [Antigravity Web](https://antigravity.google.com/) → [Settings → Usage](https://antigravity.google/docs/settings/). Các nhóm Gemini và Claude/GPT ở đây thuộc Antigravity. |
| Gemini Apps | Mặc định dùng Web đã kết nối. Có thể cho phép đọc bảng hạn mức đang hiện trong app Windows tương thích. | [Gemini → Hạn mức sử dụng](https://gemini.google.com/usage). Thẻ này độc lập với Antigravity. Chỉ đọc phần có nhãn kỳ rõ ràng. |

## Xem, ghim và làm mới

![Vòng đo với thời gian đặt lại và cảnh báo khi còn ít](pictures/ai-quota.png)

- **Còn lại** là phần bạn vẫn dùng được. Đã dùng 72% nghĩa là còn 28%. Mức còn từ 20% trở xuống được tô đỏ. Mỗi kỳ có giới hạn riêng.
- **Cả hai** giữ đúng cột 5 giờ và 7 ngày. Dấu **—** là kỳ không có số hợp lệ. **0%** là hết thật. Đồng hồ bên cạnh mỗi phần trăm cho biết giờ đặt lại của riêng kỳ đó theo giờ Windows. Nếu khác ngày hôm nay, bảng ghi thêm ngày/tháng. Ví dụ **02/01 08:30** là 8 giờ 30 ngày 2 tháng 1.
- **5 giờ** hoặc **7 ngày** ưu tiên kỳ bạn chọn. Nếu chỉ có một kỳ, đọc nhãn ngay dưới vòng. Với nhiều nhóm cùng kỳ, bảng chọn nhóm còn ít nhất và ghi tên. Bấm thẻ để xem chi tiết từng nhóm, nút **1/2 ›** để sang trang tiếp, **← Tổng quan** để về danh sách và **Trợ lý** để mở trình khởi chạy cũ.
- **Cập nhật** trong chi tiết là lúc PixelPerch nhận số liệu, giúp bạn biết số còn mới không. Mỗi kỳ có giờ đặt lại và đếm ngược riêng nếu nguồn cung cấp. Khi thiếu mốc rõ ràng, đồng hồ hiện **—** dù vẫn có thể còn số phần trăm. Bản ghi hết hiệu lực khi tới giờ đặt lại hoặc quá 15 phút.
- Khi bật mở bằng chuột, rê ra để thu gọn rồi rê lại để tiếp tục đúng chỗ. **Ghim** giữ một kỳ cho mỗi dịch vụ trên thanh thu gọn, tối đa bốn dịch vụ. Các kỳ được khôi phục khi mở lại, trừ số liệu nhập tay. Khi có nhạc, đếm ngược hoặc thông báo, Island có thể ưu tiên các nội dung đó. Bấm lại hình ghim hoặc chọn **Trợ lý → Đã ghim … ×** để bỏ. Đổi nguồn của thẻ App sẽ bỏ ghim cũ cho thẻ đó.

- Mở **Lịch sử** trong chi tiết để xem 7 hoặc 30 ngày. Mỗi ngày ghi mức **đã dùng cao nhất quan sát được** của từng kỳ. Đây không phải tổng token tiêu thụ. Ngày chưa quan sát sẽ để trống. Hãy kiểm tra nguồn trước khi xác nhận xóa. Các tài khoản khác nhau dùng chung một nguồn trên cùng máy có thể có dữ liệu chung.
- Cảnh báo áp dụng cho kỳ đã ghim khi còn 20%, 10% hoặc 5%. Khi lần đọc đầu đã xuống dưới nhiều mốc, chỉ mốc thấp nhất được báo. Thông báo reset cần một kỳ mới được xác nhận.
- Ở chế độ tiết kiệm, chu kỳ kiểm tra nguồn App và tệp Web lần lượt là 180 và 60 giây khi bảng mở. Khi thu gọn, App đã ghim được kiểm tra mỗi 5 phút.

![Chi tiết và nút ghim](pictures/ai-quota-details.png)

Ở chế độ thường, khi bảng mở, PixelPerch kiểm tra nguồn App mỗi 90 giây và tệp Web trên máy mỗi 30 giây. Khi thu gọn, ứng dụng chỉ kiểm tra nguồn ghim, mỗi 3 phút với App hoặc 30 giây với tệp trình duyệt. Đọc tệp trên máy không cần tải lại trang Web.

Tiện ích có lịch riêng cho từng dịch vụ. Sau một lần đọc thành công, tiện ích hẹn kiểm tra sau khoảng 10 phút. Khi xem bảng, theo dõi mục ghim hoặc mở cửa sổ tiện ích, dịch vụ có thể được kiểm tra sớm hơn, sau 5 phút. Hai lần bấm **Làm mới** cách nhau ít nhất 30 giây.

Nếu biết giờ đặt lại, tiện ích có thể bỏ qua khoảng chờ một lần để lấy số mới. Nếu lần đọc kéo dài qua mốc đó và trả số cũ, tiện ích thử lại một lần. Số cũ hết hiệu lực. Bảng chờ dịch vụ xác nhận số mới và không tự điền 100%. Máy ngủ, trình duyệt trì hoãn, mất mạng hoặc dịch vụ cập nhật chậm đều có thể làm trễ kết quả.

Thông thường, mỗi lượt dùng chung **một tab nền tạm** trong hồ sơ. Tiện ích lần lượt đọc các dịch vụ đến hạn rồi đóng tab đó. Nếu bạn chọn, ghim, di chuyển hoặc nhóm tab tạm, tiện ích dừng lượt đọc và nhường tab cho bạn. Các lần tải dùng mạng và có thể xuất hiện trong lịch sử. Khi bạn quay lại trang chính hoặc trang hạn mức được hỗ trợ, tiện ích có thể thử lại trong tab nền riêng hoặc cửa sổ tạm của Antigravity. Tiện ích chỉ đối chiếu địa chỉ trong bộ nhớ, không lưu địa chỉ hoặc đọc nội dung tab bạn đang dùng để phát hiện đăng nhập.

### Vì sao có cửa sổ Antigravity ở góc màn hình?

Ở một số máy, Antigravity chỉ hiện **Settings → Usage** khi tab đang được chọn. Nếu tab nền không đọc được, tiện ích có thể tự mở một cửa sổ nhỏ và ghi nhớ cách này sau khi đọc thành công. Bạn không cần bấm **Làm mới**. Cửa sổ có thể hiện trong vài giây. Trình duyệt được yêu cầu giữ nguyên tiêu điểm ở cửa sổ bạn đang dùng.

PixelPerch kiểm tra trạng thái toàn màn hình, trò chơi và trình chiếu trước khi cho phép mở cửa sổ. Hãy để cửa sổ tự đóng sau khi kiểm tra. Nếu bạn chọn cửa sổ hoặc di chuyển tab, tiện ích nhường quyền điều khiển cho bạn. Muốn ngừng các lượt này, tắt riêng **Antigravity** trong tiện ích. Khi trang không công bố giờ đặt lại, ứng dụng để trống mốc này.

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

- **Chưa kết nối** trong tiện ích thường do chưa bấm **Kết nối và mở hướng dẫn** trong PixelPerch, đã chuyển thư mục hoặc một hồ sơ khác đang giữ cùng đích. Đảm bảo dùng đúng bản, chọn đúng hồ sơ rồi bấm **Làm mới** trong tiện ích.
- **Thử lại** kèm giờ là lịch thử tiếp theo. Rê chuột lên giờ để xem nguyên nhân. Với lỗi tạm thời, tiện ích tự thử lại sau 1 phút, rồi sau 5 phút và 15 phút nếu vẫn lỗi. Sau đó tiện ích tạm dừng dịch vụ này. Kiểm tra trang hạn mức rồi bấm **Làm mới**.
- **Cần đăng nhập** hoặc **Kiểm tra gói** sẽ tạm dừng lịch đọc dịch vụ đó. Đăng nhập hoặc kiểm tra gói trên đúng hồ sơ, rồi trở lại trang hạn mức. Nếu thấy **Cấp quyền**, tắt rồi bật lại dịch vụ đó để cấp lại quyền.
- **Đăng nhập**, **Cài CLI**, **Mở hạn mức app** hoặc **Hết thời gian chờ** cho biết cần kiểm tra đúng tài khoản, công cụ, cửa sổ hay mạng. Nếu đang dùng Claude Code, số mới xuất hiện khi chính Claude Code cung cấp dữ liệu.
- **Chưa đọc được phần trăm** có thể do trang thay đổi, ngôn ngữ khác, gói không có phần trăm hoặc không có nhãn rõ ràng. Mở **Kết nối → Xem mức dùng** để đối chiếu. Hiện hỗ trợ nhãn tiếng Anh và tiếng Việt. Không ước lượng phần trăm từ số lượt, chi phí, độ dài thanh màu hay tin nhắn.
- Trên cả hai nguồn, chọn **Kết nối → Nhập số liệu → Dán** để xem trước và xác nhận trong một phút. Với App, bạn cũng có thể chọn **Đọc app**. Bản nhập app chỉ nằm trong bộ nhớ đến khi gỡ hoặc thoát. Chọn **Đã nhập → Gỡ** để quay lại nguồn tự động. Với Web, bạn có thể mở **Xem và gửi thủ công** trong tiện ích để kiểm tra từng số.

## Ngắt kết nối và xóa dữ liệu

Tắt công tắc dịch vụ hoặc chọn **Tắt tất cả** trong tiện ích của từng hồ sơ để gỡ quyền các trang đó. Trong PixelPerch, chọn **Web → thẻ dịch vụ → Kết nối → Ngắt trình duyệt** để gỡ kết nối của bản đang chạy. Gỡ tiện ích trong từng hồ sơ nếu không dùng nữa. Chọn **Về tự động** để ngừng tự đọc cửa sổ ứng dụng.

Với bản cũ từng kết nối Web bằng script, hoặc khi ngắt Claude Code, mở PowerShell trong thư mục tương ứng và chạy đúng dòng cần dùng.

```powershell
.\scripts\connect-quota.ps1 -Exe (Resolve-Path .\pixelperch.exe).Path -Disconnect
.\scripts\connect-claude.ps1 -Exe (Resolve-Path .\pixelperch.exe).Path -Disconnect
```

Ngắt kết nối giữ lại bản ghi gần nhất. Nếu muốn xóa, thoát PixelPerch rồi chỉ xóa các tệp `quota-*-web.json`, `quota-*-profile.json` hoặc `quota-claude-app.json` bên trong `data` của bản đó. Xóa tệp Claude Code cũng cho phép đọc lại Claude Desktop.

## Sao lưu và khôi phục

Từ 1.12.1, tệp sao lưu chứa cả lựa chọn ghim và mức sử dụng cao nhất của từng ngày trong tối đa 30 ngày. Khôi phục tệp mới sẽ thay thế các ghim và lịch sử hiện có, kể cả khi danh sách được sao lưu trống. Tệp cũ không có mục này sẽ giữ nguyên ghim và lịch sử trên máy đích. Hãy giữ tệp riêng tư vì dữ liệu không mã hóa. Bạn cần kết nối lại nguồn trên máy mới để lấy hạn mức hiện tại và giờ reset.

## Quyền riêng tư

Trang hướng dẫn chạy ngoại tuyến. Khi bạn bấm liên kết dịch vụ hoặc tiện ích tải trang, trình duyệt liên hệ trực tiếp với trang đó bằng phiên đăng nhập của hồ sơ. Công cụ Codex và Antigravity đã cài cũng có thể liên hệ với OpenAI và Google khi đọc hạn mức. Nếu vẫn bật dịch vụ và mở cửa sổ trình duyệt thường, tiến trình kết nối trên máy và lịch đọc Web có thể tiếp tục hoạt động cả sau khi thoát Island. Khi mất kết nối, tiện ích thử nối lại trên máy sau 30 giây và tăng dần khoảng chờ đến 15 phút. Việc này không tải trang AI. Sau khi kết nối thành công, tiện ích kiểm tra các dịch vụ đến hạn.

Tiện ích chỉ xin quyền cho các trang bạn bật. Kênh kết nối trên máy truyền yêu cầu đồng bộ, đích, số liệu hạn mức có cấu trúc và mã trạng thái. Với Antigravity, tiện ích còn hỏi PixelPerch xem đã phù hợp để mở cửa sổ chưa và yêu cầu đặt cửa sổ đang tải vào góc màn hình. PixelPerch kiểm tra tiêu đề và mã cửa sổ cục bộ rồi bỏ đi. Không cần cấp thêm quyền. PixelPerch không yêu cầu cookie, mật khẩu hay khóa API. Bản ghi trên máy không chứa địa chỉ trang, hội thoại hoặc tên tài khoản. Chức năng dán thủ công có thể đưa số liệu vào lịch sử hoặc đồng bộ bảng tạm của hệ điều hành. [Xem chi tiết](../PRIVACY.md).
