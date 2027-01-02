# Changelog

What changed in each version of PixelPerch, newest first: the notes of each release on GitHub. The app shows them in Settings, Data & about, What's new.

The setup and portable links in every entry download the [latest PixelPerch AI release](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest). Notes through 1.4.2 describe the [original PixelPerch project](https://github.com/Rover1218/PixelPerch).

# 1.12.3 (2027-01-02)

**PixelPerch AI 1.12.3** bổ sung cách tự đồng bộ Antigravity Web khi tab nền không hiện hạn mức và giảm bộ nhớ dùng khi Island nghỉ trong phiên dài.

## Which file do I need?

| Máy Windows | Bản cài đặt | Bản chạy trực tiếp |
|---|---|---|
| Intel hoặc AMD x64 | [PixelPerch-Setup.exe](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest/download/PixelPerch-Setup.exe) | [PixelPerch-portable-x64.zip](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest/download/PixelPerch-portable-x64.zip) |
| ARM64, gồm Snapdragon | [PixelPerch-Setup-arm64.exe](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest/download/PixelPerch-Setup-arm64.exe) | [PixelPerch-portable-arm64.zip](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest/download/PixelPerch-portable-arm64.zip) |

- Windows 10 phiên bản 2004 trở lên hoặc Windows 11. Nếu dùng bản ZIP, giải nén toàn bộ vào thư mục mới rồi chạy `pixelperch.exe`.
- Thoát bản gốc trước khi mở PixelPerch AI. Trình cài tạo thư mục và lối tắt riêng. Hai bản dùng chung cơ chế nhận thông báo của Windows. Nếu bản gốc đang giữ quyền này, bản AI sẽ giữ nguyên đăng ký của bản gốc.
- Các tệp `update.json` và `update-arm64.json` dành cho trình cập nhật. Bản fork dùng khóa ký cập nhật riêng. Các tệp EXE chưa được ký Authenticode.

## Antigravity Web

- Sau khi cập nhật, vào trang quản lý tiện ích của Chrome, Edge hoặc Brave và **Nạp lại** PixelPerch một lần trong mỗi hồ sơ. Kiểm tra phiên bản **1.8.3**. Đăng nhập, bật Antigravity, cấp quyền trang và giữ một cửa sổ trình duyệt thông thường của hồ sơ đó mở.
- Nếu tab nền không hiện **Settings → Usage**, tiện ích có thể tự thử lại trong một cửa sổ nhỏ ở góc màn hình. Tiện ích ghi nhớ cách này sau khi đọc thành công. Không cần bấm làm mới mỗi lần. Trang có thể hiện trong vài giây và không cần thêm quyền.
- PixelPerch kiểm tra trạng thái toàn màn hình, chơi game và trình chiếu trước khi cho phép mở cửa sổ. Tiện ích yêu cầu trình duyệt giữ nguyên tiêu điểm và tự đóng tab tạm khi xong. Nếu bạn tiếp quản, tiện ích để lại cửa sổ cho bạn. Tắt riêng Antigravity để ngừng kiểm tra dịch vụ này.
- Số liệu và giờ đặt lại phụ thuộc vào thông tin dịch vụ hiển thị. Nếu thiếu mốc đặt lại, ứng dụng để trống.

## Bộ nhớ khi chạy lâu

Khi Island nghỉ, PixelPerch kiểm tra RAM vật lý riêng của tiến trình chính và giải phóng bộ đệm không còn dùng. Nếu mức sử dụng vẫn cao ở lần đo tiếp theo, ứng dụng có thể yêu cầu Windows thu hồi các trang nhớ. Cơ chế này giữ nguyên độ phân giải biểu tượng. Mức 23 MiB là mục tiêu, RAM thực tế còn phụ thuộc vào máy và các tính năng đang dùng.

## Đọc nhiệt độ trên máy khác

Bật **Cài đặt → Chung → Cảnh báo nhiệt độ**. Không bắt buộc cài HWiNFO. PixelPerch có thể đọc nhiệt độ CPU, GPU và pin trên máy có phần cứng và trình điều khiển tương thích. Với pin, ứng dụng hỏi trình điều khiển Windows và lớp WMI `BatteryTemperature`. Máy có thể báo phần trăm pin nhưng không cung cấp nhiệt độ. Công cụ tùy chọn chỉ giúp khi công cụ đó thực sự đọc và chia sẻ được nhiệt độ pin. Khi thiếu số đo, PixelPerch bỏ qua cảnh báo cho cảm biến đó.

# 1.12.2 (2027-01-02)

**PixelPerch AI 1.12.2** mở rộng hỗ trợ cảm biến trên Windows, tự kiểm tra hạn mức Web khi đóng bảng và giảm bộ nhớ đệm của Start.

## Which file do I need?

| Máy Windows | Bản cài đặt | Bản chạy trực tiếp |
|---|---|---|
| Intel hoặc AMD x64 | [PixelPerch-Setup.exe](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest/download/PixelPerch-Setup.exe) | [PixelPerch-portable-x64.zip](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest/download/PixelPerch-portable-x64.zip) |
| ARM64, gồm Snapdragon | [PixelPerch-Setup-arm64.exe](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest/download/PixelPerch-Setup-arm64.exe) | [PixelPerch-portable-arm64.zip](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest/download/PixelPerch-portable-arm64.zip) |

- Windows 10 phiên bản 2004 trở lên hoặc Windows 11. Nếu dùng bản ZIP, giải nén toàn bộ vào thư mục mới rồi chạy `pixelperch.exe`.
- Thoát bản gốc trước khi mở PixelPerch AI. Trình cài tạo thư mục và lối tắt riêng. Hai bản dùng chung cơ chế nhận thông báo của Windows. Nếu bản gốc đang giữ quyền này, bản AI sẽ giữ nguyên đăng ký của bản gốc.
- Các tệp `update.json` và `update-arm64.json` dành cho trình cập nhật. Bản fork dùng khóa ký cập nhật riêng. Các tệp EXE chưa được ký Authenticode.

## Nhiệt độ

- Vào **Cài đặt → Chung** và bật cảnh báo nhiệt độ. Trên ASUS UX3405MA với firmware phù hợp, CPU (EC) là nhiệt do bộ điều khiển nhúng báo. Giá trị có thể khác nhiệt độ CPU Package.
- GPU (PMT) hiển thị nhiệt độ cao nhất của nhân đồ họa tích hợp Intel Meteor Lake khi trình điều khiển cung cấp đúng dữ liệu. Hai nguồn này hoạt động khi đóng HWiNFO. PixelPerch không cài trình điều khiển.
- Pin cần cảm biến có thể đọc được. Khi thiếu dữ liệu, ứng dụng bỏ qua cảnh báo của cảm biến đó.

## Hạn mức Web

- Sau khi cập nhật, tải lại tiện ích PixelPerch trong trang quản lý tiện ích một lần và kiểm tra phiên bản **1.8.2**. Giữ một cửa sổ trình duyệt thông thường mở và đăng nhập dịch vụ muốn theo dõi.
- Tiện ích kiểm tra các dịch vụ đã bật khi kết nối, khoảng 10 phút một lần và khi đến giờ reset đã biết. Có thể đóng bảng hạn mức. Mỗi đợt dùng chung một tab nền tạm. Không thêm quyền mới.
- Antigravity Web đi thẳng tới Settings → Usage. Nếu trang chỉ hiển thị số phần trăm theo tuần, ứng dụng để trống giờ reset.
- Trình duyệt có thể trì hoãn lịch khi ngủ. Kết quả phụ thuộc vào tài khoản và nội dung dịch vụ hiển thị. Nếu trang yêu cầu đăng nhập hoặc mở bảng sử dụng, chọn đồng bộ trong trình duyệt cho riêng dịch vụ đó.

## Bộ nhớ

- Start ưu tiên biểu tượng trong và gần vùng đang xem, thu gọn bộ nhớ đệm lớn sau khi đóng. Giữ nguyên độ phân giải biểu tượng.
- Giải phóng ảnh bìa cũ và tài nguyên sau truy vấn. Tiếp tục dọn bộ nhớ khi ứng dụng rảnh nếu lần trước bị gián đoạn. Mức RAM thực tế phụ thuộc vào cấu hình và các tính năng đang dùng.

# 1.12.1 (2027-01-02)

**PixelPerch AI 1.12.1** bổ sung trạng thái cảm biến, tùy chỉnh cảnh báo và giảm công việc nền khi mở Thời gian sử dụng.

## Which file do I need?

| Máy Windows | Bản cài đặt | Bản chạy trực tiếp |
|---|---|---|
| Intel hoặc AMD x64 | [PixelPerch-Setup.exe](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest/download/PixelPerch-Setup.exe) | [PixelPerch-portable-x64.zip](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest/download/PixelPerch-portable-x64.zip) |
| ARM64, gồm Snapdragon | [PixelPerch-Setup-arm64.exe](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest/download/PixelPerch-Setup-arm64.exe) | [PixelPerch-portable-arm64.zip](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest/download/PixelPerch-portable-arm64.zip) |

- Windows 10 phiên bản 2004 trở lên hoặc Windows 11. Nếu dùng bản ZIP, giải nén toàn bộ vào thư mục mới rồi chạy `pixelperch.exe`.
- Thoát bản gốc trước khi mở PixelPerch AI. Trình cài tạo thư mục và lối tắt riêng. Hai bản dùng chung cơ chế nhận thông báo của Windows. Nếu bản gốc đang giữ quyền này, bản AI sẽ giữ nguyên đăng ký của bản gốc.
- Các tệp `update.json` và `update-arm64.json` dành cho trình cập nhật. Bản fork dùng khóa ký cập nhật riêng. Các tệp EXE chưa được ký Authenticode.

## Nhiệt độ và cảnh báo

- Trong **Cài đặt → Chung**, bật cảnh báo để xem riêng CPU, GPU và pin. Mặc định là 90°C, 85°C và 45°C. Có thể chỉnh ngưỡng từng thiết bị và chu kỳ đo từ 10 đến 120 giây. Các giá trị mặc định là tùy chọn cảnh báo của ứng dụng.
- Khi chơi toàn màn hình, ứng dụng giữ chu kỳ đã chọn và có thể báo qua khay hệ thống nếu Island bị ẩn. Windows có thể ẩn thông báo khi bật Không làm phiền. PixelPerch không điều khiển quạt, xung nhịp hay nguồn sạc.
- Hỗ trợ đọc thêm từ thiết bị pin Windows, một số máy ASUS và bộ nhớ chia sẻ của HWiNFO. Muốn dùng nguồn HWiNFO, hãy tự mở công cụ và bật **Shared Memory Support** trong cài đặt chung. PixelPerch không cài kèm công cụ hay trình điều khiển. Máy thiếu cảm biến tương thích sẽ báo thiếu dữ liệu. Nhiệt độ vùng ACPI chung không được gán cho CPU.

## Giao diện, bộ nhớ và dữ liệu

- Mở rộng hiệu ứng nổi và viền sáng cho các thẻ trong Điều khiển, Tiện ích, Công cụ, Kệ, Bảng nhớ tạm và Hình nền. Tôn trọng lựa chọn Tĩnh và chế độ tiết kiệm.
- Thời gian sử dụng chỉ yêu cầu biểu tượng cho những hàng đang hiện, dùng chung bộ nhớ đệm với các tab khác. Luồng tải biểu tượng tự nghỉ sau 5 giây rảnh.
- Sao lưu thêm ghim và lịch sử hạn mức AI tối đa 30 ngày. Khôi phục tệp mới thay thế lịch sử và ghim trên máy đích. Tệp cũ giữ nguyên dữ liệu AI đang có. Giữ tệp sao lưu riêng tư vì nội dung không mã hóa.
- Tiện ích hạn mức giữ phiên bản **1.8.0**. Các dịch vụ Web vẫn cần tài khoản có trang hạn mức, quyền đã cấp và trình duyệt mở. Dữ liệu App và Web được tách riêng.

# 1.12.0 (2027-01-01)

**PixelPerch AI 1.12.0** mang đến Theme Studio, lịch sử hạn mức và thanh ghim nhiều dịch vụ.

## Which file do I need?

| Máy Windows | Bản cài đặt | Bản chạy trực tiếp |
|---|---|---|
| Intel hoặc AMD x64 | [PixelPerch-Setup.exe](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest/download/PixelPerch-Setup.exe) | [PixelPerch-portable-x64.zip](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest/download/PixelPerch-portable-x64.zip) |
| ARM64, gồm Snapdragon | [PixelPerch-Setup-arm64.exe](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest/download/PixelPerch-Setup-arm64.exe) | [PixelPerch-portable-arm64.zip](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest/download/PixelPerch-portable-arm64.zip) |

- Windows 10 phiên bản 2004 trở lên hoặc Windows 11. Nếu dùng bản ZIP, giải nén toàn bộ vào thư mục mới rồi chạy `pixelperch.exe`.
- Thoát bản gốc trước khi mở PixelPerch AI. Trình cài tạo thư mục và lối tắt riêng. Hai bản dùng chung cơ chế nhận thông báo của Windows. Nếu bản gốc đang giữ quyền này, bản AI sẽ giữ nguyên đăng ký của bản gốc.
- Các tệp `update.json` và `update-arm64.json` dành cho trình cập nhật. Bản fork dùng khóa ký cập nhật riêng. Các tệp EXE chưa được ký Authenticode.

## Sau khi cập nhật

Trong trình duyệt, mở trang quản lý tiện ích và bấm **Nạp lại** một lần cho **PixelPerch · AI quota**. Kiểm tra phiên bản **1.8.0**. Tiện ích không yêu cầu thêm quyền. Giữ cửa sổ thường của hồ sơ đã đăng nhập mở.

## Hạn mức AI

- Bảng và tiện ích tự yêu cầu dữ liệu đến hạn. Một lượt đọc dùng chung một tab nền tạm, lần lượt kiểm tra từng dịch vụ đã bật và đóng tab khi xong. Tab bạn mở để đăng nhập hoặc chủ động tiếp quản vẫn được giữ.
- **Ghim** một kỳ cho mỗi dịch vụ để xem cùng lúc trên Island. Di chuột vào để xem chi tiết. Các thông báo và hoạt động khác vẫn có thể được ưu tiên hiển thị.
- Cảnh báo cho kỳ đã ghim khi còn 20%, 10%, 5% và khi có số mới xác nhận reset. Biểu đồ 7 hoặc 30 ngày ghi mức dùng cao nhất đã quan sát mỗi ngày trên máy. Thiếu dữ liệu sẽ để trống.
- Dữ liệu và độ chính xác của giờ reset phụ thuộc từng tài khoản và trang dịch vụ. [Hướng dẫn kết nối](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/blob/main/docs/AI-QUOTA.vi.md).

## Giao diện và hệ thống

- Ba mức chuyển động **Tĩnh**, **Mượt** và **Nâng cao**. Ẩn thanh cuộn mặc định trên Island, vẫn cuộn được bằng chuột hoặc cảm ứng. Có thể bật lại trong Cài đặt.
- Theme Studio, chủ đề yêu thích, lịch ngày và đêm, chia sẻ tệp .pptheme. Thử Liquid Glass, Aurora, OLED Black hoặc màu theo hình nền.
- Giảm hiệu ứng và giãn thời gian làm mới khi dùng pin hoặc khi ứng dụng toàn màn hình. Có thể bật cảnh báo nhiệt độ nếu máy cung cấp cảm biến phù hợp.
- Thêm tỷ lệ thời gian sử dụng ứng dụng theo kỳ. Sao lưu cấu hình giữ cả các tùy chọn mới. Việc nhập PDF bằng Word vẫn có thể gặp trục trặc trên một số máy.

## English

Reload the bundled quota extension once after updating to 1.8.0. Automatic readings share a temporary background tab per batch. Pin multiple limits, review local 7/30-day peaks and get alerts on confirmed resets. Theme Studio adds editable colours, favourites, import/export and day/night schedules. Motion and power controls are in Settings. Sensor availability varies by device.

# 1.11.4 (2027-01-01)

**PixelPerch AI 1.11.4** giúp bảng Hạn mức AI cập nhật ngay khi trình duyệt kết nối lại. Bạn có thể mở PixelPerch trước, sau đó mở hồ sơ trình duyệt đã bật tiện ích.

## Which file do I need?

| Máy Windows | Bản cài đặt | Bản chạy trực tiếp |
|---|---|---|
| Intel hoặc AMD x64 | [PixelPerch-Setup.exe](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest/download/PixelPerch-Setup.exe) | [PixelPerch-portable-x64.zip](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest/download/PixelPerch-portable-x64.zip) |
| ARM64, gồm Snapdragon | [PixelPerch-Setup-arm64.exe](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest/download/PixelPerch-Setup-arm64.exe) | [PixelPerch-portable-arm64.zip](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest/download/PixelPerch-portable-arm64.zip) |

- Windows 10 phiên bản 2004 trở lên hoặc Windows 11. Nếu dùng bản ZIP, giải nén toàn bộ vào thư mục mới rồi chạy `pixelperch.exe`.
- Thoát bản gốc trước khi mở PixelPerch AI. Trình cài tạo thư mục và lối tắt riêng. Hai bản dùng chung cơ chế nhận thông báo của Windows. Nếu bản gốc đang giữ quyền này, bản AI sẽ giữ nguyên đăng ký của bản gốc.
- Các tệp `update.json` và `update-arm64.json` dành cho trình cập nhật. Bản fork dùng khóa ký cập nhật riêng. Các tệp EXE chưa được ký Authenticode.

## Hạn mức AI

**Sau khi cập nhật**, mở trang quản lý tiện ích của trình duyệt, bấm **Nạp lại** một lần cho **PixelPerch · AI quota** và kiểm tra phiên bản **1.7.2**. Giữ nguyên các quyền đã chọn.

- Gemini Web nhận diện bảng Hạn mức sử dụng tiếng Việt ngay cả khi trang có thanh điều hướng. Nhãn giờ không có múi giờ dùng giờ địa phương của trình duyệt, chính xác đến phút.
- Antigravity Web hỗ trợ Settings → Usage trên trang Remote và kỳ tuần của nhóm Gemini Models. Chỉ mở bảng cài đặt trong tab nền riêng do tiện ích tạo. Nếu Claude chuyển đến trang nâng cấp, gói hiện tại có thể chưa hỗ trợ Usage.

- Khi đang xem bảng hoặc ghim một hạn mức Web, PixelPerch nhận tín hiệu khi tiện ích kết nối lại. Bảng yêu cầu số liệu đến hạn ngay khi kết nối. Không cần đóng rồi mở lại ứng dụng. Thời gian chờ kết quả còn tùy vào trang dịch vụ.
- Nút **Làm mới** tiếp tục kiểm tra các thẻ còn lại khi một dịch vụ đang bận. Khi App thiếu số liệu, nút này cũng thử nguồn Web đã cho phép. Số từ trình duyệt vẫn có nhãn Web.
- Với Claude Code đã cấu hình, khi có báo cáo hạn mức mới, bảng hoặc ô ghim Claude trên máy nhận tín hiệu ngay.
- Thẻ cho biết khi nào cần mở trình duyệt, bật dịch vụ trong tiện ích hoặc đăng nhập. Giờ đọc gần nhất có nhãn riêng. Khi dữ liệu đã quá 15 phút hoặc kỳ đã reset, ứng dụng ẩn phần trăm cũ cho tới khi nhận số mới.
- Giữ cửa sổ Chrome, Edge hoặc Brave với tiện ích 1.7.2 đã bật và cấp quyền cho các dịch vụ bạn dùng. Nếu trang không cung cấp số liệu, chọn thẻ dịch vụ rồi mở trang hạn mức để kiểm tra. [Hướng dẫn kết nối](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/blob/main/docs/AI-QUOTA.vi.md).
- Vẫn giữ 110 chủ đề, cơ chế tiết kiệm RAM và bảo vệ thanh tác vụ. Hạn chế từ bản trước vẫn còn khi nhập PDF bằng Word trên một số máy.

## English

The quota panel reacts when the browser extension reconnects. A busy service no longer blocks other cards on refresh. Keep the enabled browser profile open. Availability and reset times depend on the data each service exposes. Reload the unpacked extension once to use 1.7.2 with Antigravity Remote and Gemini Usage. No new permissions are required.

# 1.11.3 (2027-01-01)

**PixelPerch AI 1.11.3** giảm bộ nhớ khi Island thu gọn, dọn dữ liệu sau khi đóng cửa sổ và sửa cách nhận diện thanh tác vụ Windows.

## Which file do I need?

| Máy Windows | Bản cài đặt | Bản chạy trực tiếp |
|---|---|---|
| Intel hoặc AMD x64 | [PixelPerch-Setup.exe](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest/download/PixelPerch-Setup.exe) | [PixelPerch-portable-x64.zip](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest/download/PixelPerch-portable-x64.zip) |
| ARM64, gồm Snapdragon | [PixelPerch-Setup-arm64.exe](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest/download/PixelPerch-Setup-arm64.exe) | [PixelPerch-portable-arm64.zip](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest/download/PixelPerch-portable-arm64.zip) |

- Windows 10 phiên bản 2004 trở lên hoặc Windows 11. Nếu dùng bản ZIP, giải nén toàn bộ vào thư mục mới rồi chạy `pixelperch.exe`.
- Thoát bản gốc trước khi mở PixelPerch AI. Trình cài tạo thư mục và lối tắt riêng. Hai bản dùng chung cơ chế nhận thông báo của Windows. Nếu bản gốc đang giữ quyền này, bản AI sẽ giữ nguyên đăng ký của bản gốc.
- Các tệp `update.json` và `update-arm64.json` dành cho trình cập nhật. Bản fork dùng khóa ký cập nhật riêng. Các tệp EXE chưa được ký Authenticode.

## Bộ nhớ và giao diện

- Island dùng vùng vẽ nhỏ hơn khi thu gọn. Khi mở, ứng dụng cấp lại vùng vẽ đầy đủ theo tỉ lệ của màn hình. Giữ nguyên độ phân giải, hiệu ứng, 110 chủ đề và nhịp lấy mẫu của Quản lý tác vụ.
- Cài đặt dùng vùng vẽ riêng. Màu của hình nền được đọc khi vào bộ chủ đề hoặc khi dùng chủ đề Hình nền. Chuyển tab nhanh có thể dùng lại ảnh xem trước hợp lệ.
- Sau khi đóng Tìm kiếm hoặc Start, ứng dụng trả lại kết nối với chỉ mục Windows và dừng các luồng tìm kiếm khi chúng làm xong. Ảnh bìa trùng được dùng lại. Kệ tệp, biểu tượng trên thanh tác vụ và Thời gian sử dụng giữ ít ảnh cũ hơn.
- Ứng dụng dùng Segment Heap của Windows. Sau một khoảng nghỉ, PixelPerch có thể yêu cầu Windows thu hồi các trang nhớ của tiến trình chính, tối đa một lần mỗi phút. Bộ nhớ có thể tăng trở lại khi dùng. Lần mở đầu tiên sau khi nghỉ có thể cần nạp lại một số trang. Không đặt trần RAM cố định.

## Thanh tác vụ và nâng cấp

- Nhận diện cửa sổ thuộc Explorer khi có thêm thanh thay thế. Cập nhật biểu tượng Thùng rác sau khi di chuyển tệp thành công. Vẫn giữ tiến trình bảo vệ để khôi phục thanh tác vụ Windows khi cần.
- Giữ nguyên App và Web cho GPT · Codex, Claude, Antigravity và Gemini Apps với tiện ích 1.7.1. Chọn **Cài đặt → Dữ liệu và thông tin ứng dụng → Kiểm tra cập nhật** để nâng cấp tại chỗ và giữ lại cấu hình.
- Hạn chế đã biết từ phiên bản trước. Chuyển PDF sang DOCX bằng Microsoft Word có thể bị kẹt trên một số máy. Hãy giữ bản gốc của tài liệu.

## English

The collapsed island uses a smaller drawing surface and expands at native resolution. PixelPerch releases unused search connections, old images and idle memory after the interface closes. Windows can bring pages back on demand. The first interaction after a long pause may take extra time. This update also improves Explorer taskbar detection and Recycle Bin refresh. The previous issue with PDF import through Microsoft Word remains under investigation.

# 1.11.2 (2027-01-01)

**PixelPerch AI 1.11.2** sửa lỗi biểu đồ hiệu năng bị đứng khi bạn tìm ứng dụng hoặc đổi cách sắp xếp. Dữ liệu được lấy mỗi giây trong lúc mở bảng.

## Which file do I need?

| Máy Windows | Bản cài đặt | Bản chạy trực tiếp |
|---|---|---|
| Intel hoặc AMD x64 | [PixelPerch-Setup.exe](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest/download/PixelPerch-Setup.exe) | [PixelPerch-portable-x64.zip](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest/download/PixelPerch-portable-x64.zip) |
| ARM64, gồm Snapdragon | [PixelPerch-Setup-arm64.exe](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest/download/PixelPerch-Setup-arm64.exe) | [PixelPerch-portable-arm64.zip](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest/download/PixelPerch-portable-arm64.zip) |

- Windows 10 phiên bản 2004 trở lên hoặc Windows 11. Nếu dùng bản ZIP, giải nén toàn bộ vào thư mục mới rồi chạy `pixelperch.exe`.
- Thoát bản gốc trước khi mở PixelPerch AI. Trình cài tạo thư mục và lối tắt riêng. Hai bản dùng chung cơ chế nhận thông báo của Windows. Nếu bản gốc đang giữ quyền này, bản AI sẽ giữ nguyên đăng ký của bản gốc.
- Các tệp `update.json` và `update-arm64.json` dành cho trình cập nhật. Bản fork dùng khóa ký cập nhật riêng. Các tệp EXE chưa được ký Authenticode.

## Quản lý tác vụ

- Trước khi gửi yêu cầu đóng, PixelPerch kiểm tra lại cửa sổ và thời điểm khởi chạy tiến trình. Nếu Windows đã cấp lại mã tiến trình cho ứng dụng khác, ứng dụng mới không nhận yêu cầu đóng.
- Biểu đồ bắt đầu từ lần đo đầu tiên khi mở bảng. Đóng rồi mở lại sẽ bắt đầu lượt đo mới. Khi Windows chưa cung cấp dữ liệu, ô chỉ số hiện dấu gạch ngang và biểu đồ để trống đoạn đó.
- Khi tìm kiếm, các kết quả khớp ngang nhau được xếp theo CPU hoặc bộ nhớ tùy lựa chọn của bạn. Các tiến trình có bộ nhớ riêng dưới 1 MB hiện theo KB hoặc byte.
- Các ô hẹp tách nhãn và giá trị thành hai dòng. Bộ đo tách GPU và NPU theo đúng thiết bị, kiểm tra trạng thái bộ đếm và chỉ hiển thị nhiệt độ của GPU đang được đo.
- PixelPerch theo dõi lưu lượng riêng từng card mạng để hạn chế tốc độ tăng vọt khi kết nối lại. Thanh tác vụ cũng dùng cách tính này.
- Gói tải gọn hơn nhờ bỏ một ảnh chỉ dùng trên GitHub. Giữ nguyên 110 chủ đề, các thẻ App và Web cho GPT · Codex, Claude, Antigravity và Gemini Apps cùng tiện ích trình duyệt 1.7.1.

## Nâng cấp từ 1.11.0

Mở **Cài đặt → Dữ liệu và thông tin ứng dụng → Kiểm tra cập nhật**. Khi tải xong, chọn **Cài đặt và khởi động lại**. Nếu đã bật **Tìm bản cập nhật**, ứng dụng tự kiểm tra và tải bộ cài khi có bản mới. Nâng cấp tại chỗ giữ lại cấu hình hiện có.

## English

Before asking a window to close, PixelPerch now verifies its owner and process creation time to avoid targeting a reused process ID. Task Manager keeps sampling while you search or sort. Graphs start with real readings and leave gaps when counters are unavailable. This patch also fixes network spikes after reconnecting, separates GPU and NPU readings by adapter, improves narrow layouts and shows small working sets in KB or bytes. Use **Settings → Data & about → Check for updates** to upgrade in place.

# 1.11.1 (2027-01-01)

This tag was kept for source history. Its fixes are included in 1.11.2, the first public release after 1.11.0.

# 1.11.0 (2026-12-31)

**PixelPerch AI 1.11.0** giữ hai thẻ **App** và **Web** cho GPT · Codex, Claude, Antigravity và Gemini Apps. Cả hai thẻ tự cập nhật. Chọn thẻ để xem nguồn bạn quan tâm.

## Which file do I need?

| Máy Windows | Bản cài đặt | Bản chạy trực tiếp |
|---|---|---|
| Intel hoặc AMD x64 | [PixelPerch-Setup.exe](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest/download/PixelPerch-Setup.exe) | [PixelPerch-portable-x64.zip](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest/download/PixelPerch-portable-x64.zip) |
| ARM64, gồm Snapdragon | [PixelPerch-Setup-arm64.exe](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest/download/PixelPerch-Setup-arm64.exe) | [PixelPerch-portable-arm64.zip](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest/download/PixelPerch-portable-arm64.zip) |

- Windows 10 phiên bản 2004 trở lên hoặc Windows 11. Nếu dùng bản ZIP, giải nén toàn bộ vào thư mục mới rồi chạy `pixelperch.exe`.
- Thoát bản gốc trước khi mở PixelPerch AI. Trình cài tạo thư mục và lối tắt riêng. Hai bản dùng chung cơ chế nhận thông báo của Windows. Nếu bản gốc đang giữ quyền này, bản AI sẽ giữ nguyên đăng ký của bản gốc.
- Các tệp `update.json` và `update-arm64.json` dành cho trình cập nhật. Bản fork dùng khóa ký cập nhật riêng. Các tệp EXE chưa được ký Authenticode.

## Hạn mức và giờ đặt lại

- **App** ưu tiên số còn hạn từ máy. Nếu nguồn cục bộ chưa có số hợp lệ, thẻ có thể hiện kết quả trình duyệt với nhãn **Web**. Hai tài khoản có thể khác nhau. Kỳ đã ghim giữ nguyên nguồn.
- Khi đang xem hoặc ghim, ứng dụng yêu cầu cập nhật ở mốc đặt lại mà dịch vụ cung cấp. Nếu lượt đọc trước kéo dài qua mốc đó và trả số cũ, ứng dụng thử lại một lần. Thời gian phản hồi phụ thuộc dịch vụ và kết nối. Ứng dụng không tự điền 100% khi chưa có kết quả.
- Khi dán ảnh lớn từ bảng tạm, PixelPerch giải mã trực tiếp vào vùng nhớ đích, giữ kích thước và dữ liệu điểm ảnh. Các ảnh PNG đã có sẵn được dùng lại. Giữ nguyên 110 chủ đề và ba kiểu hiển thị hạn mức.
- Cài đặt gọn hơn. Ứng dụng bỏ lời nhắc sau bảy ngày và ngừng đếm số ngày mở thanh.

![Hai thẻ App và Web, dữ liệu minh họa](https://raw.githubusercontent.com/NguyenHuuQuyet-PTIT/PixelPerch/v1.11.0/docs/pictures/ai-quota-both.png)

## Kết nối trình duyệt

1. Chọn **AI → Hạn mức AI → Web → thẻ dịch vụ**. Nếu đổi thư mục chạy, chọn **Chuyển kết nối sang đây** khi được hỏi.
2. Nạp lại tiện ích **1.7.1** trong Chrome, Edge hoặc Brave. Nếu đổi thư mục, gỡ tiện ích cũ rồi tải thư mục `extensions\ai-quota` mới.
3. Chọn **Web → Bật cả 4** hoặc chỉ bật dịch vụ cần dùng. Cấp quyền trang, đăng nhập và giữ trình duyệt mở. Khi thiếu số, bấm **Đồng bộ** rồi mở bảng hạn mức trong tab được đưa tới. Trang cần hiển thị kỳ và phần trăm rõ ràng.

![Tiện ích với dữ liệu minh họa](https://raw.githubusercontent.com/NguyenHuuQuyet-PTIT/PixelPerch/v1.11.0/docs/pictures/ai-extension.png)

[Hướng dẫn tiếng Việt](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/blob/v1.11.0/docs/AI-QUOTA.vi.md) · [Quyền riêng tư](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/blob/v1.11.0/PRIVACY.md)

# 1.10.0 (2026-12-31)

**PixelPerch AI 1.10.0** tự theo dõi GPT · Codex, Claude, Antigravity và Gemini Apps. Đã bỏ theo dõi hạn mức Grok. Lối tắt mở trợ lý vẫn có trong trình khởi chạy. Giữ 110 chủ đề và ba kiểu hiển thị hạn mức.

## Which file do I need?

| Máy Windows | Bản cài đặt | Bản chạy trực tiếp |
|---|---|---|
| Intel hoặc AMD x64 | [PixelPerch-Setup.exe](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest/download/PixelPerch-Setup.exe) | [PixelPerch-portable-x64.zip](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest/download/PixelPerch-portable-x64.zip) |
| ARM64, gồm Snapdragon | [PixelPerch-Setup-arm64.exe](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest/download/PixelPerch-Setup-arm64.exe) | [PixelPerch-portable-arm64.zip](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest/download/PixelPerch-portable-arm64.zip) |

- Windows 10 phiên bản 2004 trở lên hoặc Windows 11. Nếu dùng bản ZIP, giải nén toàn bộ vào thư mục mới rồi chạy `pixelperch.exe`.
- Thoát bản gốc trước khi mở PixelPerch AI. Trình cài tạo thư mục và lối tắt riêng. Hai bản dùng chung cơ chế nhận thông báo của Windows. Nếu bản gốc đang giữ quyền này, bản AI sẽ giữ nguyên đăng ký của bản gốc.
- Các tệp `update.json` và `update-arm64.json` dành cho trình cập nhật. Bản fork dùng khóa ký cập nhật riêng. Các tệp EXE chưa được ký Authenticode.

## Xem hạn mức

- **Tự động** ưu tiên số cục bộ còn hạn. Khi thiếu số, thẻ có thể hiển thị kết quả của tài khoản trình duyệt với nhãn **Web**. Hai nguồn được lưu riêng. Mục **Kết nối** dành cho thiết lập và quyền bổ sung.
- Khi bảng mở hoặc kỳ được ghim tới giờ đặt lại, PixelPerch yêu cầu số mới ngay theo mốc nguồn báo. Nếu chưa có kết quả mới, phần trăm hết hạn được ẩn. Giờ hiển thị theo giờ máy. Dấu gạch nghĩa là thiếu dữ liệu.
- Giới hạn bộ nhớ đệm chữ và biểu tượng, giảm sao chép ảnh trong bảng nhớ tạm và giải phóng tài nguyên vẽ khi nghỉ.

![Hai kỳ với dữ liệu minh họa](https://raw.githubusercontent.com/NguyenHuuQuyet-PTIT/PixelPerch/v1.10.0/docs/pictures/ai-quota-both.png)

## Nâng cấp tiện ích lên 1.7.0

1. Vào **AI → Hạn mức AI → Web → thẻ dịch vụ**. Nếu bản ZIP cũ đang kết nối, chọn **Chuyển kết nối sang đây**. Lần đầu dùng, chọn **Kết nối và mở hướng dẫn**.
2. Nếu đổi thư mục, gỡ tiện ích cũ rồi nạp thư mục `extensions\ai-quota` mới trong Chrome, Edge hoặc Brave. Khi cập nhật tại chỗ, nạp lại tiện ích.
3. Chọn **Web → Bật cả 4** hoặc bật từng dịch vụ. Cấp quyền trang, đăng nhập và giữ trình duyệt mở. Nếu vẫn thiếu số, bấm **Đồng bộ** để kiểm tra trang hạn mức. Trang cần hiện rõ phần trăm và kỳ tương ứng.

![Tiện ích với dữ liệu minh họa](https://raw.githubusercontent.com/NguyenHuuQuyet-PTIT/PixelPerch/v1.10.0/docs/pictures/ai-extension.png)

[Hướng dẫn tiếng Việt](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/blob/v1.10.0/docs/AI-QUOTA.vi.md) · [Quyền riêng tư](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/blob/v1.10.0/PRIVACY.md)

# 1.9.0 (2026-12-31)

**PixelPerch AI 1.9.0** kiểm tra Ứng dụng và Web cùng lúc, tự thử lại khi bạn quay về sau đăng nhập và tăng bộ sưu tập lên **110 chủ đề**. Hỗ trợ GPT · Codex, Claude, Antigravity, Gemini Apps và Grok.

## Which file do I need?

| Máy Windows | Bản cài đặt | Bản chạy trực tiếp |
|---|---|---|
| Intel hoặc AMD x64 | [PixelPerch-Setup.exe](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest/download/PixelPerch-Setup.exe) | [PixelPerch-portable-x64.zip](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest/download/PixelPerch-portable-x64.zip) |
| ARM64, gồm Snapdragon | [PixelPerch-Setup-arm64.exe](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest/download/PixelPerch-Setup-arm64.exe) | [PixelPerch-portable-arm64.zip](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest/download/PixelPerch-portable-arm64.zip) |

- Windows 10 phiên bản 2004 trở lên hoặc Windows 11. Nếu dùng bản ZIP, giải nén toàn bộ vào thư mục mới rồi chạy `pixelperch.exe`.
- Thoát bản gốc trước khi mở PixelPerch AI. Trình cài tạo thư mục và lối tắt riêng. Hai bản dùng chung cơ chế nhận thông báo của Windows. Nếu bản gốc đang giữ quyền này, bản AI sẽ giữ nguyên đăng ký của bản gốc.
- Các tệp `update.json` và `update-arm64.json` dành cho trình cập nhật. Bản fork dùng khóa ký cập nhật riêng. Các tệp EXE chưa được ký Authenticode.

## Đăng nhập và theo dõi

1. Mở **AI → Hạn mức AI → Web → thẻ dịch vụ**. Chọn **Kết nối và mở hướng dẫn**. Nếu ba trình duyệt đang trỏ tới cùng một bản ZIP cũ được nhận diện, bạn có thể chọn **Chuyển kết nối sang đây**.
2. Nạp tiện ích **1.6.0** trong Chrome, Edge hoặc Brave. Nếu đổi thư mục, gỡ tiện ích cũ rồi chọn thư mục mới. Nếu nâng cấp tại chỗ, nạp lại tiện ích. Đăng nhập và bật những dịch vụ bạn cần.
3. Mở Hạn mức AI để nhận số liệu. Nếu còn thiếu, bấm **Đồng bộ trên trình duyệt** và mở bảng hạn mức trong tab vừa hiện. Tiện ích thử đọc trong tối đa 90 giây. Tài khoản cần có phần trăm và kỳ dùng được hỗ trợ.
4. Với Ứng dụng, Codex và Antigravity có thể dùng công cụ trên máy. Claude dùng bản ghi Desktop phù hợp hoặc kết nối Claude Code. **Xem Web** đưa bạn đến dữ liệu Web riêng nếu máy chưa có số. Với Gemini và Grok, có thể chọn **Dùng Web** khi cùng tài khoản và hạn mức, hoặc dùng hồ sơ riêng. PixelPerch không tự xác nhận hai tài khoản giống nhau.

![Kết nối trình duyệt](https://raw.githubusercontent.com/NguyenHuuQuyet-PTIT/PixelPerch/v1.9.0/docs/pictures/ai-sync-browser.png)

## Giờ đặt lại và hoạt động nền

- Kỳ đã đặt lại bị ẩn riêng, các kỳ còn hạn vẫn hiển thị. Hỗ trợ thêm mốc mili giây và nhãn thời gian có múi giờ. Dấu **—** nghĩa là nguồn thiếu dữ liệu rõ ràng.
- Tiện ích có thể thử lại khi bạn về trang chính hoặc trang hạn mức của dịch vụ đã bật, kể cả khi đóng bảng. Mỗi hồ sơ dùng tối đa một tab nền tạm cùng lúc và có thể giữ một tiến trình chờ. Lượt truy cập có thể xuất hiện trong lịch sử trình duyệt. Tắt các dịch vụ trong tiện ích để ngừng theo dõi.
- Chỉ số liệu và trạng thái cần thiết được chuyển tới PixelPerch trên máy. Tệp hạn mức cũ có thể còn sau khi ngắt kết nối.

[Hướng dẫn tiếng Việt](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/blob/main/docs/AI-QUOTA.vi.md) · [Quyền riêng tư](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/blob/main/PRIVACY.md)

## Thêm 15 chủ đề ba màu

Mở **Cài đặt → Giao diện → Mới** để chọn 8 chủ đề sáng và 7 chủ đề tối. Có thể chọn màu và bố cục bảng hạn mức riêng.

![Các chủ đề mới](https://raw.githubusercontent.com/NguyenHuuQuyet-PTIT/PixelPerch/v1.9.0/docs/pictures/ai-themes-dark.png)

# 1.8.0 (2026-12-30)

**PixelPerch AI 1.8.0** đơn giản hóa đồng bộ, giảm số tab nền và tăng bộ sưu tập lên **95 chủ đề**. Bản này hỗ trợ GPT · Codex, Claude, Antigravity, Gemini Apps và Grok.

## Which file do I need?

| Máy Windows | Bản cài đặt | Bản chạy trực tiếp |
|---|---|---|
| Intel hoặc AMD x64 | [PixelPerch-Setup.exe](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest/download/PixelPerch-Setup.exe) | [PixelPerch-portable-x64.zip](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest/download/PixelPerch-portable-x64.zip) |
| ARM64, gồm Snapdragon | [PixelPerch-Setup-arm64.exe](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest/download/PixelPerch-Setup-arm64.exe) | [PixelPerch-portable-arm64.zip](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest/download/PixelPerch-portable-arm64.zip) |

- Windows 10 phiên bản 2004 trở lên hoặc Windows 11. Nếu dùng bản ZIP, giải nén toàn bộ vào thư mục mới rồi chạy `pixelperch.exe`.
- Thoát bản gốc trước khi mở PixelPerch AI. Trình cài tạo thư mục và lối tắt riêng. Hai bản dùng chung cơ chế nhận thông báo của Windows. Nếu bản gốc đang giữ quyền này, bản AI sẽ giữ nguyên đăng ký của bản gốc.
- Các tệp `update.json` và `update-arm64.json` dành cho trình cập nhật. Bản fork dùng khóa ký cập nhật riêng. Các tệp EXE chưa được ký Authenticode.

## Kết nối và xem hạn mức

1. Mở **AI → Hạn mức AI → Web** và chọn dịch vụ. Lần đầu, bấm **Kết nối và mở hướng dẫn**. PixelPerch mở hướng dẫn ngoại tuyến và thư mục tiện ích. Nạp thư mục đó vào Chrome, Edge hoặc Brave, đăng nhập và cho phép các dịch vụ bạn dùng. Nếu nâng cấp tại chỗ, nạp lại tiện ích để dùng phiên bản **1.5.0**.
2. Sau khi kết nối, bấm **Đồng bộ trên trình duyệt** để mở trang hạn mức của dịch vụ trong hồ sơ đã chọn. Khi bạn đăng nhập và mở bảng mức dùng, tiện ích sẽ thử đọc tối đa 90 giây trong tab mới đang hiện. Bạn tự đóng tab này. Lần sau chỉ cần mở bảng hoặc ghim hạn mức để nhận số liệu mới.
3. Với **Ứng dụng**, PixelPerch ưu tiên nguồn đã cấu hình. Codex và Antigravity dùng công cụ trên máy. Claude cần bản ghi phù hợp hoặc kết nối Claude Code. Nếu phải dùng số liệu Web, chỉ chọn **Dùng Web** khi cùng tài khoản và hạn mức. Bấm **Tùy chọn** nếu cần đổi nguồn, dùng tài khoản riêng hoặc nhập tay.

![Kết nối khi chưa có số liệu](https://raw.githubusercontent.com/NguyenHuuQuyet-PTIT/PixelPerch/v1.8.0/docs/pictures/ai-sync-browser.png)

## Chạy nền và quyền riêng tư

- Chỉ một tab nền tạm mỗi lần trong từng hồ sơ trình duyệt. Khi không mở bảng và không ghim, PixelPerch ngừng yêu cầu mới. Tác vụ đang đọc có thể hoàn tất. Các hồ sơ đã bật vẫn giữ một tiến trình chờ yêu cầu trên máy.
- Lượt truy cập đi tới trang dịch vụ và có thể lưu trong lịch sử trình duyệt. Phần mở rộng chỉ gửi số liệu và trạng thái cần thiết về PixelPerch trên máy. Các bản ghi có thể còn trong thư mục dữ liệu sau khi ngắt kết nối.
- Để dừng đồng bộ, tắt tất cả dịch vụ trong từng tiện ích rồi chọn **Web → dịch vụ → Tùy chọn → Ngắt trình duyệt**.

[Hướng dẫn tiếng Việt](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/blob/main/docs/AI-QUOTA.vi.md) · [Quyền riêng tư](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/blob/main/PRIVACY.md)

## Thêm 20 chủ đề

Vào **Cài đặt → Giao diện → Mới** để thử 10 chủ đề sáng và 10 chủ đề tối. Đã phối lại 55 chủ đề cũ bằng nền chuyển màu. Giữ nguyên mã các chủ đề cũ và tôn trọng màu tự đặt.

![Các chủ đề chuyển màu mới](https://raw.githubusercontent.com/NguyenHuuQuyet-PTIT/PixelPerch/v1.8.0/docs/pictures/ai-themes-dark.png)

# 1.7.0 (2026-12-30)

**PixelPerch AI 1.7.0** đưa giờ đặt lại ngay cạnh phần trăm còn lại của từng kỳ. Bộ sưu tập trong **Cài đặt → Giao diện** có 75 chủ đề, gồm 40 mẫu mới chia đều cho nền sáng và nền tối.

## Which file do I need?

| Máy Windows | Bản cài đặt | Bản chạy trực tiếp |
|---|---|---|
| Intel hoặc AMD x64 | [PixelPerch-Setup.exe](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest/download/PixelPerch-Setup.exe) | [PixelPerch-portable-x64.zip](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest/download/PixelPerch-portable-x64.zip) |
| ARM64, gồm Snapdragon | [PixelPerch-Setup-arm64.exe](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest/download/PixelPerch-Setup-arm64.exe) | [PixelPerch-portable-arm64.zip](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest/download/PixelPerch-portable-arm64.zip) |

- Windows 10 phiên bản 2004 trở lên hoặc Windows 11. Nếu dùng bản ZIP, giải nén toàn bộ vào thư mục mới rồi chạy `pixelperch.exe`.
- Thoát bản gốc trước khi mở PixelPerch AI. Trình cài tạo thư mục và lối tắt riêng. Hai bản dùng chung cơ chế nhận thông báo của Windows. Nếu bản gốc đang giữ quyền này, bản AI sẽ giữ nguyên đăng ký của bản gốc.
- Các tệp `update.json` và `update-arm64.json` dành cho trình cập nhật. Bản fork dùng khóa ký cập nhật riêng. Các tệp EXE chưa được ký Authenticode.

![Bảng hạn mức với giờ đặt lại của từng kỳ, số liệu minh họa](https://raw.githubusercontent.com/NguyenHuuQuyet-PTIT/PixelPerch/v1.7.0/docs/pictures/ai-quota-both.png)

## Xem giờ đặt lại

- Vào **AI → Hạn mức AI → Cả hai**. Mỗi dịch vụ có thể có hai mốc riêng cho 5 giờ và 7 ngày. Bảng hiển thị giờ địa phương, thêm ngày/tháng nếu khác hôm nay. Bấm vào dịch vụ để xem đếm ngược, giờ nhận số liệu và ghim kỳ bạn cần.
- Dấu **—** nghĩa là nguồn chưa cung cấp số liệu hoặc thời điểm đủ rõ. **0%** nghĩa là đã hết. Bộ đọc nhận thêm các nhãn đếm ngược tiếng Việt và tiếng Anh, mốc có múi giờ và nhãn tách dòng.

## Kết nối tự động

1. Tại **Web**, chọn một dịch vụ rồi chọn **Đồng bộ → Kết nối → Thư mục tiện ích**. Tải tiện ích đã giải nén trong Chrome, Edge hoặc Brave. Nếu nâng từ 1.6.0 trong cùng thư mục, nạp lại tiện ích để dùng phiên bản 1.4.0.
2. Đăng nhập, chọn **Bật cả 5** hoặc từng dịch vụ rồi cấp quyền. Giữ trình duyệt mở. **Đồng bộ** hiển thị số dịch vụ đang kết nối cho Web và Hồ sơ app. Bạn vẫn cần trang có số liệu hợp lệ. Tiện ích mở tab nền tạm khi cần cập nhật.
3. Bên **Ứng dụng**, Codex và Antigravity có thể đọc từ công cụ đã đăng nhập. Claude cần bản ghi phù hợp hoặc kết nối Claude Code. Với Gemini Apps và Grok, có thể bật **Tự đọc app** khi bảng hạn mức Windows hiện rõ, chọn **Dùng Web** nếu dùng chung tài khoản và hạn mức, hoặc kết nối **Hồ sơ app** riêng. Grok chỉ đọc tổng hạn mức tuần.

[Xem hướng dẫn có ảnh và cách ngắt kết nối](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/blob/main/docs/AI-QUOTA.vi.md)

## Chọn giao diện

Chọn **Mới** rồi dùng mũi tên để duyệt từng trang, rê chuột để xem trước. Bạn có thể đặt màu riêng cho bảng hạn mức, chọn dạng vòng tròn, thanh ngang hoặc bảng hai kỳ.

![Bộ lọc giao diện mới](https://raw.githubusercontent.com/NguyenHuuQuyet-PTIT/PixelPerch/v1.7.0/docs/pictures/ai-themes-dark.png)

# 1.6.0 (2026-12-30)

**PixelPerch AI 1.6.0** thêm đồng bộ tự động cho GPT · Codex, Claude, Antigravity, Gemini Apps và Grok. Chọn **Cả hai** để xem hạn mức còn lại trong 5 giờ và 7 ngày trên cùng một bảng. Bản này giữ 35 chủ đề và trình khởi chạy AI của bản trước.

## Which file do I need?

| Máy Windows | Bản cài đặt | Bản chạy trực tiếp |
|---|---|---|
| Intel hoặc AMD x64 | [PixelPerch-Setup.exe](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest/download/PixelPerch-Setup.exe) | [PixelPerch-portable-x64.zip](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest/download/PixelPerch-portable-x64.zip) |
| ARM64, gồm Snapdragon | [PixelPerch-Setup-arm64.exe](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest/download/PixelPerch-Setup-arm64.exe) | [PixelPerch-portable-arm64.zip](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest/download/PixelPerch-portable-arm64.zip) |

- Windows 10 phiên bản 2004 trở lên hoặc Windows 11. Nếu dùng bản ZIP, giải nén toàn bộ vào thư mục mới rồi chạy `pixelperch.exe`.
- Thoát bản gốc trước khi mở PixelPerch AI. Trình cài tạo thư mục và lối tắt riêng. Hai bản dùng chung cơ chế nhận thông báo của Windows. Nếu bản gốc đang giữ quyền này, bản AI sẽ giữ nguyên đăng ký của bản gốc.
- Các tệp `update.json` và `update-arm64.json` dành cho trình cập nhật. Bản fork dùng khóa ký cập nhật riêng. Các tệp EXE chưa được ký Authenticode.

![Hai kỳ hạn mức, số liệu minh họa](https://raw.githubusercontent.com/NguyenHuuQuyet-PTIT/PixelPerch/v1.6.0/docs/pictures/ai-quota-both.png)

## Kết nối một lần

1. Mở **AI → Hạn mức AI → Web**, chọn một dịch vụ rồi bấm **Đồng bộ → Kết nối → Thư mục tiện ích**.
2. Bật chế độ nhà phát triển trong trang tiện ích Chrome, Edge hoặc Brave. Chọn **Tải tiện ích đã giải nén** và mở thư mục `extensions\ai-quota`. Nếu đã dùng script Web của 1.5.0, ngắt kết nối cũ trước theo [hướng dẫn có ảnh](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/blob/v1.6.0/docs/AI-QUOTA.vi.md).
3. Đăng nhập dịch vụ trong hồ sơ trình duyệt đó. Trong tiện ích chọn **Bật cả 5** hoặc bật từng dịch vụ rồi cấp quyền. Giữ trình duyệt mở. Khi trang có phần trăm phù hợp, bạn không cần sao chép và dán mỗi lần xem.
4. Trong **Ứng dụng → dịch vụ → Đồng bộ**, chọn **Dùng Web** nếu dùng chung tài khoản và hạn mức. Nếu tài khoản khác, dùng **Hồ sơ app** với một hồ sơ trình duyệt riêng. Tùy chọn **Tự đọc app** có thể đọc bảng hạn mức Windows đang hiện. Các nguồn tài khoản Web không đọc trực tiếp điện thoại.

## Bảng theo dõi

- **Cả hai** cho phép ghim từng kỳ và xem giờ cập nhật của mỗi dịch vụ. Dấu gạch biểu thị kỳ thiếu số. Thanh đo và vòng cung chuyển sang đỏ khi còn từ 20% trở xuống.
- Chọn mặc định trong **Cài đặt → Giao diện → Kiểu hiển thị hạn mức**. Rê chuột ra để thu gọn rồi rê lại để tiếp tục ở đúng thẻ đang xem.
- Tiện ích mở tối đa hai tab nền tạm cùng lúc. Các lượt tải có thể xuất hiện trong lịch sử. Khi không xem và không ghim, PixelPerch ngừng yêu cầu tải mới. Nút **Làm mới** trong màn chi tiết chỉ hỏi dịch vụ đó.
- Tiện ích hỗ trợ nhãn tiếng Việt hoặc tiếng Anh có phần trăm rõ ràng. Nếu trang đổi giao diện, tài khoản chưa đăng nhập hoặc gói chỉ có số lượt thì có thể thiếu dữ liệu. Grok chỉ hiện tổng hạn mức tuần. Gemini Apps và nhóm Gemini trong Antigravity luôn tách riêng.

Đã kiểm tra trực tiếp Codex và Antigravity trên Windows x64. Đã thử luồng trình duyệt cho năm dịch vụ bằng trang mẫu và trình kết nối Windows. Chưa xác nhận tất cả tài khoản thật hoặc chạy trên thiết bị ARM64.

# 1.5.0 (2026-12-29)

**PixelPerch AI 1.5.0** có 35 chủ đề, hai kiểu xem hạn mức và khả năng mở lại đúng chỗ vừa xem khi rê chuột về Dynamic Island. Bản fork dựa trên PixelPerch 1.4.2 của [Rover1218](https://github.com/Rover1218/PixelPerch).

## Which file do I need?

| Máy Windows | Bản cài đặt | Bản chạy trực tiếp |
|---|---|---|
| Intel hoặc AMD x64 | [PixelPerch-Setup.exe](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest/download/PixelPerch-Setup.exe) | [PixelPerch-portable-x64.zip](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest/download/PixelPerch-portable-x64.zip) |
| ARM64, gồm Snapdragon | [PixelPerch-Setup-arm64.exe](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest/download/PixelPerch-Setup-arm64.exe) | [PixelPerch-portable-arm64.zip](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest/download/PixelPerch-portable-arm64.zip) |

- Windows 10 phiên bản 2004 trở lên hoặc Windows 11. Nếu dùng bản ZIP, giải nén toàn bộ vào thư mục mới rồi chạy `pixelperch.exe`.
- Thoát bản gốc trước khi mở PixelPerch AI. Trình cài tạo thư mục và lối tắt riêng. Hai bản dùng chung cơ chế nhận thông báo của Windows. Nếu bản gốc đang giữ quyền này, bản AI sẽ giữ nguyên đăng ký của bản gốc.
- Các tệp `update.json` và `update-arm64.json` dành cho trình cập nhật. Bản fork dùng khóa ký cập nhật riêng. Các tệp EXE chưa được ký Authenticode.

![Bảng hạn mức với dữ liệu minh họa](https://raw.githubusercontent.com/NguyenHuuQuyet-PTIT/PixelPerch/v1.5.0/docs/pictures/ai-quota.png)

## Hạn mức AI

- Mở **AI → Hạn mức AI** để xem phần trăm còn lại, kỳ 5 giờ hoặc 7 ngày và thời gian đặt lại khi có dữ liệu. Ghim một kỳ trực tiếp trên thẻ hoặc trong màn chi tiết.
- Rê chuột ra để thu gọn. Rê lại để tiếp tục ở đúng dịch vụ, nguồn và kỳ đang xem. Nút **← Tổng quan** đưa bạn về danh sách. Mục **Trợ lý** vẫn mở và sắp xếp các AI như trước.
- Năm thẻ gồm GPT · Codex, Claude, Antigravity, Gemini Apps và Grok. Mỗi thẻ giữ riêng hai nguồn Ứng dụng và Web. Hạn mức Gemini Apps được tách riêng với nhóm Gemini trong Antigravity. Grok hiện tổng hạn mức tuần.
- Codex và Antigravity dùng công cụ đã đăng nhập. Claude đọc số liệu cục bộ nếu có. Với Gemini, Grok hoặc khi thiếu kết nối, mở bảng hạn mức rồi chọn **Đọc app** nếu Windows nhận diện được bảng, hoặc **Dán** nội dung đã sao chép. Kiểm tra số trước khi xác nhận.
- Ở Web, bạn có thể dán trực tiếp hoặc dùng tiện ích Chrome, Edge và Brave. Bấm gửi khi cần số mới. **Làm mới** trong Web chỉ đọc lại dữ liệu đã gửi trên máy.

## Giao diện

- Vào **Cài đặt → Giao diện** để xem trước 24 chủ đề mới và 11 chủ đề cũ, lọc màu sáng hoặc tối. Bản cài mới bắt đầu với Sương mai.
- Chọn màu riêng cho hạn mức hoặc để **Tự động** theo chủ đề. Chọn **Vòng tròn** hay **Thanh ngang** ngay bên dưới.

![Kiểu thanh ngang với dữ liệu minh họa](https://raw.githubusercontent.com/NguyenHuuQuyet-PTIT/PixelPerch/v1.5.0/docs/pictures/ai-quota-bars.png)

[Xem bộ chủ đề](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/blob/v1.5.0/docs/pictures/ai-themes.png) · [Hướng dẫn kết nối](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/blob/v1.5.0/docs/AI-QUOTA.vi.md)

Đã thử trực tiếp Codex và Antigravity trên Windows x64. Claude, Gemini, Grok và các trang Web được kiểm thử bằng dữ liệu mẫu. Nếu ứng dụng không cung cấp phần trăm có nhãn rõ hoặc thay đổi bố cục, PixelPerch có thể chưa đọc được số. ARM64 đã được kiểm tra tệp build, chưa chạy trên thiết bị thật.

# 1.4.2 (2026-12-28)

**PixelPerch now has its own Start, Search and Alt+Tab.** All three are off at first: switch on what you like, and Windows' own come back with the same switch.

## Which file do I need?
| Your PC | Setup (recommended) | Portable, without installing |
|---|---|---|
| **Windows 11 or 10**, Intel or AMD (most PCs) | [PixelPerch-Setup.exe](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest/download/PixelPerch-Setup.exe) | [PixelPerch-portable-x64.zip](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest/download/PixelPerch-portable-x64.zip) |
| **Windows on ARM** (Snapdragon) | [PixelPerch-Setup-arm64.exe](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest/download/PixelPerch-Setup-arm64.exe) | [PixelPerch-portable-arm64.zip](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest/download/PixelPerch-portable-arm64.zip) |

- **Not sure?** Take `PixelPerch-Setup.exe`. Your processor is named in Windows Settings, System, About.
- **Already have PixelPerch?** You don't need to download anything: click **Update** when it shows in the island.
- **Windows 10** needs version 2004 or later.
- **Portable:** unzip it anywhere and open `pixelperch.exe`.
- `update.json` and `update-arm64.json` are for PixelPerch's own updates, and "Source code" is for developers. You don't need them.

## New
- **The dock's own Start**, for those who want one: your desktop's picture with the time, the song that plays, pinned apps on tiles in their own colours, what you installed lately, all apps by letter, your account, and Lock, Sleep, Hibernate, Shut down and Restart. It is off at first: **Settings, Taskbar, Start opens** (#336)
- **The dock's own Search**: a bar in the middle of the screen that grows with what it finds, and keeps its own history. Also off at first: **Settings, Taskbar, Search opens** (#375)
- **Its own Alt+Tab**: live windows glide past, the chosen one large in the middle. **Settings, General, Alt+Tab shows**
- **The lyrics come first** on the closed island: the line being sung is the large one, the song's title is small below it. They can also stay over maximised windows: **Settings, Music, Pin lyrics over maximised windows**. Thanks @Omer-Gever (#427, #432, #433)
- **A hidden dock can stay out while an app has a notification**: **Settings, Taskbar, Stay visible on notifications**. Thanks @Omer-Gever (#424, #434)
- **A switch for the battery** on the dock. Thanks @TheKyuke (#392, #435)
- **PixelPerch is on Discord**: a button in Settings, Data & about
- **Reminders and tasks in Chinese, Japanese and Korean**: write the time in your own words, such as `明天下午3点开会`, `明日15時に会議` or `내일 오후 3시 회의`. Thanks @iajiao (#417)
- **Reminders and tasks in Turkish**, when PixelPerch is in Turkish: `yarın saat 3'te toplantı`, `cuma kirayı öde`, `yarım saat sonra ara`. Thanks to Ebrar Bigeç, who asked for it with a [video about PixelPerch in Turkish](https://www.youtube.com/watch?v=YzYTLvBZ9Z8)
- **Compact status icons**: turn it on in Settings, Taskbar, and the icons beside the clock stand closer together, at the same size. Thanks @lijoantony7 (#412, #421)

## Fixes
- **Settings and screen time survive a locked file**: when a virus scanner or a sync program held one for a moment, the settings could fall back to their defaults, and days of screen time could go. Thanks @Omer-Gever (#418)
- **Typing Chinese, Japanese and Korean in the island**: the list of words opens beside the text, not at the bottom of the screen. Thanks @iajiao (#417)
- **A wider or taller closed island** is that size with only the clock in it too. Thanks @shehab1545 (#436)
- **An app opened from its tray icon over a fullscreen app** comes to the front, and **Close window** isn't offered for an app run as administrator, which wouldn't listen. Thanks @Siha0569 (#304, #281)
- **The volume slider of players that play through a helper program**, such as Spotifast, works again. Thanks @Lock8d (#236)
- **The dock keeps its height** while its icons grow under the pointer. Thanks @MiniFullC (#428)
- **Win+1 to Win+9** work while you type in the island. Thanks @TuranAktass (#429)
- **Start, Search and Quick Settings open over a windowed game** that keeps the keyboard. Thanks @Omer-Gever (#423, #431)
- **Small and light with all of it on.** The app is 3.0 MB, a little less than 1.4.1. With the island, the dock, Start, Search and Alt+Tab all on, Task Manager shows about 50 to 70 MB of memory.
- **Text in the island and in Search stays sharp while it scrolls.**

# 1.4.1 (2026-12-27)

**PixelPerch 1.4.1 fixes two security problems that were reported privately, so everyone should update.** It also fixes more than 30 bugs, and brings the Recycle Bin on the dock, your choice of which icons by the clock stay there, and cut, copy and paste in every box.

## Which file do I need?
| Your PC | Setup (recommended) | Portable, without installing |
|---|---|---|
| **Windows 11 or 10**, Intel or AMD (most PCs) | [PixelPerch-Setup.exe](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest/download/PixelPerch-Setup.exe) | [PixelPerch-portable-x64.zip](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest/download/PixelPerch-portable-x64.zip) |
| **Windows on ARM** (Snapdragon) | [PixelPerch-Setup-arm64.exe](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest/download/PixelPerch-Setup-arm64.exe) | [PixelPerch-portable-arm64.zip](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest/download/PixelPerch-portable-arm64.zip) |

- **Not sure?** Take `PixelPerch-Setup.exe`. Your processor is named in Windows Settings, System, About.
- **Already have PixelPerch?** You don't need to download anything: click **Update** when it shows in the island.
- **Windows 10** needs version 2004 or later.
- **Portable:** unzip it anywhere and open `pixelperch.exe`.
- `update.json` and `update-arm64.json` are for PixelPerch's own updates, and "Source code" is for developers. You don't need them.

## New
- **What's new** in Settings, Data & about: every version's notes, as on this page, right in the app. Pick a version to read what it brought.
- **Traditional Chinese** (繁體中文), picked by itself on Windows set to Taiwan, Hong Kong or Macau Chinese. Thanks @s1ttidoe477 (#320)
- **Hebrew reads right to left everywhere**: the island, its popups, the dock's menus, Settings and the setup are mirrored. And **Settings follows a light theme** with a light window. Thanks @Y-PLONI (#318)
- **Go to the player from the Music tab**: click its name (Spotify, Brave...) under the song, and its window comes to the front. Thanks @bruuhim (#343)
- **Light under the pointer** in Settings, Taskbar: turn it off to hide the light square behind the dock icon you point at. Thanks @KerimSaman (#322)
- **The Recycle Bin on the dock**, if you want it: turn it on in Settings, Taskbar. Click it to open the bin, drop files on it to delete them, and right-click it to empty it; Windows asks first, as always. Thanks @Oztugr (#364)
- **Do Not Disturb**: while it is on in Windows, new notifications no longer pop up on the island; they wait in the Notifications tab. A button in that tab turns it on and off. Thanks @Omer-Gever (#352)
- **Cut, copy and paste** in Todo, reminders and the search boxes (Ctrl+X, C and V), and with a right-click there and in Notes. Thanks @Tamilvendhan23 (#393)
- **Choose which icons by the clock stay on the dock**: Settings, Taskbar, "Icons by the clock". Ticked ones stay, the others go under `^`. It works on Windows 10 too, which has no such setting of its own for the dock. Thanks @aktastarik (#399)
- **An app's right-click menu on the dock shows everything you pinned**, up to 20 folders or files, not only five. Thanks @sgkpnr1126 (#411)
- **Middle-click closes an app**, if you want it: turn it on in Settings, Taskbar. With several windows open it closes the one in front. Thanks @DarkCent (#403)
- **Screen time by month and year**: a month is a calendar, a year has a bar for each month, and you see how much more or less it was than the one before. It is kept for 2 weeks as until now, or longer if you choose so in Settings, Tabs, "Keep screen time". Thanks @Omer-Gever (#407)
- **The clock beside the song**: with the title or lyrics on the closed island, turn on "Clock while music plays" in Settings, Music, and the time stays at the end. Thanks @JAnoxill (#409)
- **Sums with a decimal comma** in Search: `1,5*2` gives 3. Thanks @MSelcukAkbas (#381)

## Security
- **The dock ignores fake "a window is minimising" messages.** Another program on your PC could send one to make the dock crash or change its memory. Thanks @SWAN-HTET-NAING for reporting it privately ([GHSA-grp4-h77j-fgxm](https://github.com/Rover1218/PixelPerch/security/advisories/GHSA-grp4-h77j-fgxm))
- **Hardening and privacy** ([GHSA-rfh6-5x47-2vq6](https://github.com/Rover1218/PixelPerch/security/advisories/GHSA-rfh6-5x47-2vq6)). Thanks @Omer-Gever for reporting these privately:
  - A private clipboard item (a password, say) that you copy again from the history stays out of Windows' clipboard history and other clipboard apps.
  - Private items' file names are kept encrypted in the history, like their text, and search doesn't find them.
  - The Settings window is safer while it is closed or moved to another screen.
  - Updates and the uninstaller are kept unchanged in a folder of their own until they start.

## Fixes
- **The dock's status icons follow the icon size**: the tray icons, network, volume, battery and clock grow with the app icons instead of staying small. Thanks @Chenxi174 (#315, #316)
- **App icons on the dock without a coloured square** behind them, for apps such as Notepad, Microsoft To Do and Claude. Thanks @TheKyuke (#345, #356)
- **The dock over a fullscreen game**: its menus and the hidden icons open in front of Start, and the dock stays until you're done with it. Thanks @rambarr01 (#357, #359)
- **Windows 10: a window opened again from the dock** should no longer stay invisible until you use Alt+Tab. Thanks @Thatsomebullshit (#363)
- **Windows 10: tray icons show on the dock** instead of all being hidden under `^`, and you choose which ones in Settings. Thanks @aktastarik (#398)
- **Maximised windows stop above the dock** as soon as you switch Auto-hide off or change the dock's size. Before, the dock covered their bottom edge until PixelPerch started again. Thanks @AbdullahShehzad22 (#410)
- **Fullscreen games come back from the dock the way they do with Alt+Tab.** This should keep the mouse on the game's screen when you have two. Thanks @m4son (#405)
- **With more than one screen**, a window minimises to its button on the dock of its own screen, not always on the first one. Thanks @aktastarik (#400)
- **Switching tabs in the island is smoother**: only the dot under the icons moves, instead of the whole tab being drawn again. Thanks @casual1st (#394)
- **The closed island comes back at once**: the clock and the music bars no longer wait a moment after it closes. Thanks @TheKyuke (#358)
- **Dismissed notifications stay away** instead of coming back for a moment. Thanks @Omer-Gever (#351)
- **Clear all** in Notifications always takes its click, also with the list scrolled. Thanks @casual1st (#361, #362)
- **Night Light** in Quick Controls works when Windows turns it on and off on a schedule. Thanks @Omer-Gever (#350)
- **The dock's Wi-Fi icon shows the right number of bars**; it showed one too few. Thanks @casual1st (#334, #335)
- **The dock's Start button opens other Start menus again**, such as StartOne, as it did before 1.4.0. Thanks @psgonzalogr (#330)
- **Spotifast's volume**: the slider in the Music tab moves the sound you hear. Thanks @Lock8d (#236)
- **A click on a notification** goes to an app that is only by the clock, such as QQ, instead of starting it again. Thanks @Siha0569 (#284)
- **Close window and End task** aren't offered for programs run as administrator: Windows doesn't let PixelPerch close those. Thanks @Siha0569 (#281)
- **Right-click on tray icons**: more apps that were open before the dock show their own menu. Thanks @yqiuwen (#332)
- **Duplicate tray icons** on the dock, left behind when an app such as FortiClient starts its icon again, go away by themselves. Thanks @casual1st (#365, #366)
- **Tray icons that were missing from the dock**, such as Windows Security and WhatsApp from the Microsoft Store, now show. Thanks @casual1st and @nguyendangphiks95-web (#353, #367, #368)
- **Black tray icons on a dark dock**, such as OpenLogi's, turn white so you can see them, and white ones turn dark on a light dock. Thanks @Rivendeller (#389)
- **Bluetooth popups** only come for devices paired with your PC, not for others nearby. Thanks @Rivendeller (#390)
- **The next song starts at 0:00** in the Music tab, also with players such as Spotifast that still send the last song's time. Thanks @efebedelcigil (#373)
- **Brightness of more monitors**: one that answers late, or only to the simpler way of asking, now gets its slider in Quick Controls. Thanks @emirhankaymakc1 (#413)
- **The island comes back on top** when it lost its place over other windows. Thanks @whuBobCat (#416)
- **Typing in Notes** no longer waits for the disk each time the note is saved. Thanks @Nvertd (#395)
- **Signing in on energy saver** waits until the screen has settled, after a laptop with two graphics chips froze. Thanks @Omer-Gever (#319)
- **The Widgets tab's drives** no longer write over each other in Portuguese and other languages with long words. Thanks @thiagodnog (#344)
- **Quick Controls** fits its cards when the island's open height is set low. Thanks @ggbong1300-lgtm
- **The Wi-Fi page says when location is off**, instead of "No networks found", with a button that opens Windows' location settings. Thanks @Tamilvendhan23 and @MSelcukAkbas (#371, #383, #384)
- **The battery of a Bluetooth device** stays visible in Quick Controls when its name is long. Thanks @hieuphampm (#387, #388)
- **Search finds names with the Turkish İ and ı** typed in either case, also in the clipboard and the Task Manager. Thanks @MSelcukAkbas (#377, #379)
- **Settings, AI** says that the AI apps on your PC are all added, instead of that there are none. Thanks @MSelcukAkbas (#376, #380)
- **Wallpapers** can be set on PCs where Windows' usual way fails. Thanks @Convoluted-Dense (#374)
- Two Turkish settings call the dock by its name. Thanks @MSelcukAkbas (#382)
- **Chrome web apps pinned to the dock** no longer show a blank page after a cleaner deletes their icons. Thanks @victorjiax (#313)
- **Screenshots are kept** even when Windows won't let PixelPerch into your Screenshots folder (Controlled folder access, or a OneDrive folder that isn't there). They go to PixelPerch's own folder and still show in the Tools tab. Thanks @Krish5706 (#312)
- More tests for Windows 10. Thanks @zombiek731 (#309, #310, #311)

# 1.4.0 (2026-12-22)

**PixelPerch 1.4.0 is the most stable version so far.** It has more than 40 fixes, big and small, and is more lightweight: it gives memory back soon after the island closes, and does less work in the background.

## Which file do I need?
| Your PC | Setup (recommended) | Portable, without installing |
|---|---|---|
| **Windows 11 or 10**, Intel or AMD (most PCs) | [PixelPerch-Setup.exe](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest/download/PixelPerch-Setup.exe) | [PixelPerch-portable-x64.zip](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest/download/PixelPerch-portable-x64.zip) |
| **Windows on ARM** (Snapdragon) | [PixelPerch-Setup-arm64.exe](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest/download/PixelPerch-Setup-arm64.exe) | [PixelPerch-portable-arm64.zip](https://github.com/NguyenHuuQuyet-PTIT/PixelPerch/releases/latest/download/PixelPerch-portable-arm64.zip) |

- **Not sure?** Take `PixelPerch-Setup.exe`. Your processor is named in Windows Settings, System, About.
- **Already have PixelPerch?** You don't need to download anything: click **Update** when it shows in the island.
- **Windows 10** needs version 2004 or later.
- **Portable:** unzip it anywhere and open `pixelperch.exe`.
- `update.json` and `update-arm64.json` are for PixelPerch's own updates, and "Source code" is for developers. You don't need them.

## New
**Windows 10 and ARM64**
- **Windows 10**, version 2004 or later, with the same setup file, and in the Microsoft Store. Windows 10 has no blur, so the glass is a see-through tint. This is the first version for it and it needs your help: [tell us what doesn't work](https://github.com/Rover1218/PixelPerch/issues). Thanks @rajaabdurrafay for trying it on a real Windows 10 PC, and @zombiek731 for a version of it (#295)
- **ARM64** (Snapdragon laptops) with a setup of its own: `PixelPerch-Setup-arm64.exe`. A first version too. Thanks for the idea and the groundwork in #289

**Island**
- **Choose what stands beside the time** on the closed island: the weekday, the date, Windows' short date, or only the time (#163)
- **Clock size**: make the closed clock up to 150% bigger, in Settings, Appearance. Thanks @Omer-Gever (#239, #62)
- **Keep the island on your other screen**, not only on the main one (#184)
- **Scrolling glides** in every list. Thanks @tanishrajh (#157)
- **Space on a folder** shows what is in it, and a click goes in. Thanks @toanvc0910 (#178)
- **Click to open** the island instead of pointing at it, and a key that opens it from any app. Thanks @Omer-Gever (#257)
- **Lyrics on the closed island**, line by line. Thanks @Omer-Gever (#256)
- **Switch between players**: when two or more have music or a video, dots in the Music tab show the next one (#261)
- **The clock can stay in fullscreen.** Thanks @MiniFullC (#246)
- **Drag the AI tab's tiles** into your own order. Thanks @MiniFullC (#266)
- **Search brings an open app forward** instead of starting it again. Thanks @MiniFullC (#250). Editors, browsers, File Explorer and Terminal open a new window; open windows are listed below the app, and **+** opens one more

**Search**
- **Paste a path** and Enter opens that file or folder. Thanks @Lawhoer (#283)
- **Windows' own tools**: Device Manager, Disk Management, Environment variables and more, also by names like regedit and services.msc (#288)
- **Ctrl+Backspace** deletes the last word, here and in every other one-line field. Thanks @marc6310 for the idea (#306)

**Dock**
- **A hidden dock slides out** for a few seconds when an app flashes for attention (#293)
- **A button for each browser profile**, even when only the browser is pinned. Thanks @toanvc0910 (#179)
- **Only open apps**: each screen's dock can show just the apps open there (#185)
- **The icons under "^" show their names** when you point at them (#177)
- **A side dock's icons can start at the top.** Thanks @ifroute (#233)
- **Docks without the tray** keep just the clock beside their apps. Thanks @JaxhLee (#213)
- **IME mode**: 中 or 英 on the dock for Chinese keyboards, and the same for Japanese and Korean (#274)
- **Back to the dock** from the tray icon's menu, after switching to Windows' taskbar. Thanks @JaxhLee (#214)
- **Your own order** for the items beside the clock, with `status_order` in the config file. Thanks @Omer-Gever (#254)

**Task Manager**
- **A tile for the NPU** on PCs that have one. Thanks @cehojac (#296)

**Quick Controls**
- **Mute one app** with the button beside its volume. Thanks @Omer-Gever (#241)

**Backup**
- **Export and Restore** in Settings, Data & about: your settings, notes, tasks and reminders in one file, for a new PC or a fresh Windows. Thanks @joseorteha for the idea (#154)

**Languages**
- **Hebrew**, written right to left. Thanks @yosef-chai (#188, #192)

## Fixed
**Dock**
- An app clicked while Start is open over a fullscreen game stays in front of it (#304)
- PixelPerch's own Settings window always has its icon (#261)
- The Show desktop line stands in the middle of its light, and turning it on turns Show desktop on
- No window stays on top of everything after Show desktop or Win+D (#194, #197)
- Windows of programs run as administrator get their button, and open again after being minimised. Thanks @casual1st (#160, #234)
- UAC prompts and other windows that only flash get their button (#205)
- Pinning an app or dragging a pin no longer makes the dock stall (#183)
- A window left off-screen comes back with one click. Thanks @June0821 (#210)
- The close button on window previews works every time. Thanks @JaxhLee (#215)
- A floating dock stays out while the pointer crosses the gap to it. Thanks @JaxhLee (#211)
- Tray icons added while Windows was starting keep up with their apps (#162, #170)
- The tray buttons' backgrounds line up. Thanks @JaxhLee (#217)
- Changing the dock's size, shape or side no longer shows Windows' taskbar for a moment. Thanks @ifroute (#232)
- A click anywhere on the dock closes an open menu (#187)
- Each keyboard language shows once. Thanks @Omer-Gever (#240, #237)
- File Explorer's and Zalo's windows join their pins. Thanks @toanvc0910 for Zalo (#171, #176)
- Start opens over fullscreen apps and windows run as administrator. Thanks @casual1st (#235, #209)
- A click on PixelPerch's own dock icon opens Settings. Thanks @Fearfull12 (#231, #223)
- Windows' Search is no longer cut off beside a dock on the side (#277)

**Island**
- **The portable copy can show notifications**: "Set up" in the Notifications tab did nothing there (#253). Update, then click it once more
- Spotify from its website, and other players that are only in the Start menu, get their button in the empty Music tab (#261)
- PixelPerch starts again by itself when the graphics driver restarts (#189)
- Muting the microphone also mutes the one used for calls. Thanks @pasqualezicchillodev (#202)
- The volume slider works with players whose sound comes from a helper program, such as Spotifast (#236)
- The time bar can be dragged only when the player allows it (#244), and players that don't report a song's length say so. Thanks @MiniFullC (#247)
- No volume popup while a voice-typing tool lowers the sound by itself. Thanks @MiniFullC (#248)
- The sound output and app volume lists scroll. Thanks @aloneangel45 (#181)
- The brightness percentage shows with several screens too (#191)
- Brightness of a second monitor no longer says "Not adjustable" (#273)
- Marking an area for a screenshot is smooth on large screens (#263)
- Long event titles are no longer cut. Thanks @joseorteha (#158)
- The mouse wheel works over the Music tab's volume. Thanks @Omer-Gever (#255)
- Clicks beside a popup reach the window behind it (#275)
- The lights on the music and shelf buttons have the right shape. Thanks @Lawhoer (#268, #270, #272)
- Notification popups show the message too, and a click goes to the app's open window (#284)
- The island's date is in the right order in Chinese, Japanese and Korean
- Settings says so when a change can't be saved (#279)
- A minimised window comes back when you click its preview. Thanks @Kozkan03 (#285)
- Calendars that couldn't be read are tried again after a minute, not half an hour (#294)
- The weather asks which place you mean when several have the same name (#294)
- The island opens again after a fullscreen app, and when the pointer comes straight back. Thanks @aloneangel45 (#182)

## Also
- A YouTube button in Settings, Data & about

## Smaller and lighter
The app is now about 2.7 MB, gives memory back soon after the island closes, and checks the tray icons with much less work.

# 1.3.0 (2026-12-16)

## New
- **Opacity slider** for the island and the dock, in Settings, Appearance (#150)
- **Windows accent colour** as an option for the island. Thanks @tanishrajh (#147, #139)
- **The closed island can hide completely** until you point at it, good for OLED screens (#136)
- **Smooth scrolling and a thin scrollbar** in the island's lists. Thanks @tanishrajh (#145)
- **The open island lights up** what the pointer is over. Thanks @tanishrajh (#135)
- **Drives are cards you can click** to open them in File Explorer (#148)
- **Jump lists in the dock's right-click menu**: recent files and an app's own tasks. Thanks @casual1st (#121)
- **Space previews more files**: any type Windows has a preview for. Thanks @toanvc0910 (#120)
- **Tray icons on every screen**, as an option. Thanks @Fearfull12 (#140)
- **Pinned browser profiles** keep their own windows on the dock (#128)

## Fixed
**Dock**
- A crash when the dock goes from edge to edge (#108)
- The hidden icons stay open while you use an icon's menu (#142)
- Steam's window joins its pin (#143)
- Window previews open all at once, and their highlight keeps up (#127)
- A maximised window left off-screen comes back (#131)
- The Search button closes Search again (#132)
- The Show desktop strip is wider and reaches the dock's end (#108)

**Island**
- With two screens, the island follows the pointer to the other one while a fullscreen app hides it. Thanks @Yetkin07 (#149)
- Screens that can't do brightness control no longer go black at every start. Thanks @Yetkin07 (#144)
- Long event titles in the calendar show in full, up to about four lines (#146)
- Files found in Search open on Windows in any language. Thanks @zoxx19 (#122)
- A preview that gets stuck no longer stays on screen (#117)

**Settings**
- Long words on switches are no longer cut. Thanks @joseorteha (#151)

## Smaller
The app is now about 2.9 MB, down from 5.2 MB in 1.2.10.

# 1.2.10 (2026-12-15)

## New
- **Notification count on the island**: click it to open your notifications, swipe one away to dismiss it (#73)
- **Wi-Fi and Bluetooth popups** when a connection comes or goes. Off at first; turn them on in Settings, Popups (#74)
- **The time beside the music** on the closed island, as an option (#57)
- **Task Manager** in the dock's right-click menu (#60)
- **The selected tab's marker slides** between the island's tabs. Thanks @LegendKaymak (#61)
- **Windows settings found by everyday words** in your own language from Search. Thanks @LegendKaymak (#100)

## Fixed
**Dock**
- The keyboard language shows at once after Win+Space, and languages with the same name can be told apart (#60)
- The sound button's tip shows the new volume straight away (#60)
- A minimised game comes back when you click it (#60)
- Apps that set their own icon show it on the dock (#63)
- Icons keep the same picture when they grow under the pointer. Thanks @toanvc0910 (#115)
- A menu's row lights up under the pointer at once. Thanks @toanvc0910 (#114)
- Opening one app no longer clears another app's unread badge. Thanks @LegendKaymak (#103)
- The Wi-Fi button no longer flickers with the network speed on. Thanks @bekirakcagoz (#68)
- A window snapped to half the screen counts as maximised (#56)
- Windows' own microphone icon leaves the dock when the dock's is switched off (#60)

**Island**
- Vietnamese, Chinese and Japanese keyboards type straight into Search and the other fields. Thanks @toanvc0910 (#113)
- Opening Quick Controls no longer makes some external monitors go black. Thanks @Fearfull12 (#107)
- The volume slider at 0% is really silent (#83)
- The Music tab's volume changes the player, not the whole system. Thanks @kanalia7355 (#72)
- Steadier song position and choice of player, and lyrics that keep time. Thanks @LegendKaymak (#82, #97, #104)
- Apple Music's artist and album are shown apart
- Better layout for Widgets and Quick Controls on every island height (#55, #57)
- The island opens in front of a taskbar at the top of the screen
- Popups show in the right place when the island shrinks. Thanks @bekirakcagoz (#69)

**The rest**
- Sums in Search: exact big numbers, no wrong answers from dividing by zero, and sums like 100/10/2 aren't taken for dates. Thanks @LegendKaymak (#59, #81, #98)
- Task Manager's GPU figure is worked out like Windows' own. Thanks @LegendKaymak (#102)
- Safer saving of settings, and Undo in notes keeps your text. Thanks @LegendKaymak (#95, #96)
- Clearer wording in many languages. Thanks @LegendKaymak (#78, #79, #80, #91, #92, #93, #94)

# 1.2.9 (2026-12-13)

## New
- **A new Settings window in the Windows 11 style** (#48): Windows' own Mica background, a plain sidebar, a card for each setting, and switches with On/Off beside them.
- **Todo tab**: write "Pay rent friday" and the task gets that day; overdue tasks turn red, done ones fold away. Thanks @zoxx19 (#51)
- **Sums in Search**: type `12*7+3` and the answer shows first; Enter copies it. Thanks @zoxx19 (#50)
- **Sound button on the dock** next to Wi-Fi: shows the level, a click opens the volume, the wheel turns it (#37)
- **Network speed on the dock**: an option to always show it, with or without the network icon (#37)
- **Flat full-width dock** with square corners, like Windows' taskbar (#37)
- **Option to hide the Start button** on the dock (#40)
- **Song title and artist on the closed island**, as an option (#47)
- **Brightness per screen**, with a chip to switch screens (#36)
- **Bluetooth**: the tile names the connected device, and the list shows its battery when Windows knows it (#36)
- Launch the followed player from the Music tab (#44), and your own assistants get a colour of their own (#45). Thanks @SonAndE14

## Fixed
- Open apps keep their place on the dock instead of changing order by themselves
- Chrome and Edge web apps get their own dock button and icon, and open as themselves (#54)
- With auto-hide on, the dock stays up while a tray icon's menu is open (#53)
- Unpinning an app from the dock or from Windows' taskbar now updates both (#38)
- Picking a keyboard language from the dock's menu switches it, and the dock follows Win+Space straight away (#37)
- The dock stays out of the way of a fullscreen game (#37)
- Apps whose program has no icon show their window's icon (#49)
- Tray icons that Explorer removes (such as Bluetooth's) leave the dock too
- The closed island's clock is never cut off in long languages (#47)
- Ctrl+A selects what is typed, and typing a search no longer speeds up the Task Manager graphs (#39)
- Control Centre's brightness card has room for its slider (#36)
- The dock shrinks back however the pointer leaves, and its highlight stays on the right icon (#37)

# 1.2.8 (2026-12-12)

New:

- **Full-width dock**: always, or only while a window is maximised (Settings, Taskbar).
- **Network and quick settings buttons on the dock**, and a **keyboard language** button that lists your languages to pick from (#21, #33).
- **Search on the dock** opens Windows' search straight away, lifted so it doesn't cover the dock.
- **Drag tray icons** on the dock, and in the ^ flyout, into the order you like (#34).
- **Start and Search bring the dock out**, even over a game (#35).
- **Volume per app** in the island's controls tab.
- **Keep room at the top for the island**, so windows don't go under it (#28).
- **Notifications show the app's own icon**, and a new option, **Pop up when Windows' banners are off**, shows them only on the island (#24).
- **The AI tab is yours to set up**: hide the assistants you don't use, add AI apps found on your PC, or paste any site or program (Settings, AI) (#27).
- **Pick the music player to follow** when several are playing (Settings, Music) (#27).
- **Find any running app** in the Task Manager panel by typing, and scroll the list with the wheel (#22).
- **The clipboard can skip an app's copies** (the ⊘ on a card), and no longer keeps the same picture twice (#22).
- **Right-click the island** for PixelPerch's menu, and the tray icon can be hidden (#20, #22; thanks, InduwaraSMPN).
- **Vietnamese** (thanks, nguyendangphiks95-web) and **Turkish** (#22, #32).
- **A portable zip** with each release, for running without installing (#31).
- **A "Mono" grey theme** and a Windows-blue Start option.

Fixes:

- **The island hides for full-screen video** every time (#17; thanks, abrihamdemisse).
- **Clicks on the dock's apps work while Start or Search is open**, and the app comes to the front (#26).
- **Apps pinned from Start or Windows' taskbar** show up on the dock (#30).
- **Discord and other self-updating apps** stay as one button, and their pin keeps working.
- **No taskbar blink** at Windows startup with the dock on.
- **The island sits below a bar along the top of the screen**, and follows the dock when it moves to or from the top (#18).
- **The thin line keeps its own colour** unless the island takes the music's colour (#7).
- **The tray icon's menu follows PixelPerch's dark or light theme**, and tabs have the same margin below as at the sides (#22).

**New here?** Download `PixelPerch-Setup.exe` below and open it. If Windows says "Windows protected your PC", click **More info**, then **Run anyway**. Prefer no install? Get `PixelPerch-portable-x64.zip`. **Already have it?** Click **Update** in the island. From the Microsoft Store, the update comes through the Store.

# 1.2.7 (2026-12-11)

New:

- **PixelPerch in your language:** Portuguese (Brazil), Spanish, French, German, Chinese (Simplified), Japanese, Korean, Hindi and Russian (Settings, General, Language).
- **Touch:** swipe the open island to change tabs or close it, and drag lists and Settings to scroll.
- **A new look for Settings**, with grouped cards and clearer switches.
- **The battery on the dock** opens the island's controls or Windows' quick settings, your choice (Settings, Taskbar). Windows' panel closes on a click anywhere, or on the battery again.
- **End task** in a dock app's right-click menu, when Windows' own End task setting is on (Settings, System, Advanced).
- **Right-click the dock's Start** for Windows' Win+X menu.
- **Click a notification** to open its app. Apps you mute in Windows' notification settings stay muted in PixelPerch.
- New options: **Windows go under the dock**, **Volume with the wheel** and **Line on Show desktop** (Settings, Taskbar); **Thin line while music plays** (Settings, General); **Solid when closed** (Settings, Appearance).
- **Change tabs with the wheel or touchpad**, one tab per notch.
- **The battery icon turns green while charging** (thanks, movlution).

Fixes:

- **The dock reserves its space the way Windows' taskbar does**, so snapping windows works again, and the screen no longer flickers on Alt+Tab or Win+Shift+S.
- **Full-screen games** no longer show the dock on top, and apps that draw their own title bar no longer make it bounce.
- **The previews stay open** when you move diagonally from an icon to them.
- **Tray icons of apps that were ended** go away by themselves.
- **Maximised windows** keep the dock's space after Windows changes it (#9).

**New here?** Download `PixelPerch-Setup.exe` below and open it. If Windows says "Windows protected your PC", click **More info**, then **Run anyway**. **Already have it?** Click **Update** in the island. From the Microsoft Store, the update comes through the Store.

# 1.2.6 (2026-12-10)

New:

- **Your calendars on the island.** Follow Google Calendar, Outlook or Todoist by their secret link (Settings, Calendar, Your calendars). Read only; the link stays on your PC.
- **The island in your music's colour** while something plays (Settings, Music). The open island keeps its own colours, so text stays easy to read.
- **Larger dock icons**, 100 to 150% (Settings, Taskbar, Icon size).
- **Dock animation speed**: calm, normal or quick, and an optional **Show desktop** strip at the end of the dock.

Fixes:

- **Bluetooth lists your devices.** The page no longer stays on "Looking...": it shows your paired devices at once and which one is connected. When Windows finds nothing, it offers Windows' troubleshooter.
- **Wi-Fi** shows no error while it is off or just turned on.
- **The island opens where it is**, without jumping aside first, and its closing animation no longer looks rushed.
- **The music picture follows the track.**
- **The dock** rests at a roomier size, grows a little under the pointer, and no longer jumps when the pointer leaves or moves between a button and its previews.

**New here?** Download `PixelPerch-Setup.exe` below and open it. If Windows says "Windows protected your PC", click **More info**, then **Run anyway**. **Already have it?** Click **Update** in the island. From the Microsoft Store, the update comes through the Store.

# 1.2.5 (2026-12-09)

Fixes for the dock:

- **The highlight follows the pointer.** It could stay behind on another button, whether you moved slowly or quickly.
- **Windows' own taskbar stays away** while the dock is on. Windows sometimes brought it back, and both were there until the next click.
- **A hidden dock comes out reliably.** Push the pointer against the bottom of the screen, anywhere along it.
- **Labels are centred over their button**, not over the one beside it.
- **The battery** sits in the middle of its highlight.

**New here?** Download `PixelPerch-Setup.exe` below and open it. If Windows says "Windows protected your PC", click **More info**, then **Run anyway**. **Already have it?** Click **Update** in the island. From the Microsoft Store, the update comes through the Store.

# 1.2.4 (2026-12-08)

The same app as 1.1.3 with a new version number. Nothing else has changed.

Coming from 1.1.2 or older? You also get the fixes of [1.1.3](#113-2026-12-08): the Bluetooth, Wi-Fi and night light switches in Quick Controls, and notifications that are no longer read once their tab is off.

**New here?** Download `PixelPerch-Setup.exe` below and open it. If Windows says "Windows protected your PC", click **More info**, then **Run anyway**. **Already have it?** Click **Update** in the island.

# 1.1.3 (2026-12-08)

- **Bluetooth and Wi-Fi:** the switch on their pages in Quick Controls could jump back, and everything waited while Windows was looking for devices or networks. Both are fixed.
- **Night light:** several fast clicks now end the way the last one left it.
- **Notifications:** they are no longer read once you switch their tab off. Before, that only counted after a restart.

**New here?** Download `PixelPerch-Setup.exe` below and open it. If Windows says "Windows protected your PC", click **More info**, then **Run anyway**. **Already have it?** Click **Update** in the island.

# 1.1.2 (2026-12-07)

- **Icons by the clock:** on some PCs a few of them, such as Steam's or PixelPerch's own, could not be clicked after signing in to Windows. That is fixed.
- **Right click:** some older apps did not open their menu when their icon by the clock was right-clicked. They do now.

**New here?** Download `PixelPerch-Setup.exe` below and open it. If Windows says "Windows protected your PC", click **More info**, then **Run anyway**. **Already have it?** Click **Update** in the island.

# 1.1.1 (2026-12-07)

- **Screen time:** it now also shows how long an app ran in the background, such as Discord behind a game. Only apps you have opened in the last days are counted, and only while you are at the PC. It isn't part of the total.
- **App names:** some apps, such as NVIDIA App, showed extra letters after their name. That is fixed.

**New here?** Download `PixelPerch-Setup.exe` below and open it. If Windows says "Windows protected your PC", click **More info**, then **Run anyway**. **Already have it?** Click **Update** in the island.

# 1.1.0 (2026-12-07)

**Fixed**
- **Dock:** apps that hide in the tray and come back, such as Discord, sometimes stayed missing from the dock. They show again now.

**New**
- **File shelf:** drop files on the island and drag them out again somewhere else. A switch picks **Copy** (the original stays) or **Move** (like cut and paste).
- **Reminders:** type "call mum 6pm" in the Calendar tab and the island tells you at that time. Days with a reminder get a dot.
- **Notes:** a small place to write things down. They save by themselves.
- **Screen time:** how long you used each app today and over the last 7 days. It is on from the start and stays on your PC. To switch it off, open Settings, **Tabs**.
- **Colours:** ready colour sets for the island, or one made from your wallpaper.

**New here?** Download `PixelPerch-Setup.exe` below and open it. If Windows says "Windows protected your PC", click **More info**, then **Run anyway**. **Already have it?** Click **Update** in the island.

# 1.0.2 (2026-12-07)

- **Wallpapers:** "Photos" no longer runs into the "Daily" switch.
- **Task Manager:** a fast disk or network no longer writes over its own label.
- **Settings:** the open island can't be made so narrow that things overlap.

**New here?** Download `PixelPerch-Setup.exe` below and open it. If Windows says "Windows protected your PC", click **More info**, then **Run anyway**. **Already have it?** Click **Update** in the island.

# 1.0.1 (2026-12-07)

- **Quick Controls:** what your PC doesn't have, such as Wi-Fi on a desktop with a cable, now comes last, and its grey tile no longer opens an empty list.

**New here?** Download `PixelPerch-Setup.exe` below and open it. If Windows says "Windows protected your PC", click **More info**, then **Run anyway**. **Already have it?** Click **Update** in the island.

# 1.0.0 (2026-12-07)

The first release.

**PixelPerch** puts a Dynamic Island at the top of your screen: music, search, clipboard history, notifications, quick settings, weather, wallpapers, screenshots, a file converter and more. If you like, it also replaces the taskbar with a glass dock.

**To install:** download `PixelPerch-Setup.exe` below and open it. If Windows says "Windows protected your PC", click **More info**, then **Run anyway**. You need Windows 11.

`update.json` is for PixelPerch's own updater; you don't need it.
