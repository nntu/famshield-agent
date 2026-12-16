# Đặc Tả Kỹ Thuật: Mở Khóa & Gỡ Cài Đặt Khẩn Cấp (Challenge–Response Khóa 1 → Khóa 2)

Tài liệu này mô tả chi tiết giao thức **Challenge–Response (Khóa 1 → Khóa 2)** dùng để:
1. **Đặt lại Master PIN** khi phụ huynh quên PIN (tại màn hình `PinModal` trên Web Local Admin).
2. **Gỡ cài đặt không cần Master PIN** (tại hộp thoại `famshield-session.exe --uninstall` hoặc API `POST /api/system/uninstall`).

Giao thức hoạt động **100% ngoại tuyến (Offline)** trên máy trạm, **không giới hạn thời gian hết hạn của Khóa 1** (chỉ hủy sau khi dùng thành công 1 lần hoặc khi người dùng bấm tạo mã mới), và hỗ trợ cả 2 chế độ **StandaloneFree** lẫn **OnlineManaged (Cloud)**.

---

## 1. Cấu trúc Khóa 1 (Challenge Code)

Client Agent sinh **Khóa 1** theo định dạng:

```text
FS1-<MODE>-<DEVICE>-<NONCE>
```

| Thành phần | Giá trị | Ý nghĩa |
| :--- | :--- | :--- |
| Prefix | `FS1` | Phiên bản giao thức Challenge–Response v1 |
| `<MODE>` | `C` hoặc `S` | `C` = **OnlineManaged** (đã ghép nối Cloud, có `enrolled_command_signing_key`)<br>`S` = **StandaloneFree** (chạy độc lập ngoại tuyến) |
| `<DEVICE>` | Chuỗi chữ/số viết hoa | Với `C`: tối đa 10 ký tự chữ/số của `device_id` (ví dụ `DEV887990`)<br>Với `S`: `LOCAL` |
| `<NONCE>` | 8 ký tự ngẫu nhiên | Sinh từ bảng `23456789ABCDEFGHJKLMNPQRSTUVWXYZ` |

Ví dụ:
- Cloud (`OnlineManaged`): `FS1-C-DEV887990-K7M4P9QX`
- Standalone (`StandaloneFree`): `FS1-S-LOCAL-9B3T7W2N`

---

## 2. Thuật toán sinh Khóa 2 (Response Code) phía Server / Admin

Phía **Cloud Server (`famshield-server`)** hoặc **công cụ Admin nội bộ** nhận **Khóa 1** từ người dùng và tính **Khóa 2** như sau:

### Bước 1: Chọn thuật toán theo chế độ của Khóa 1
- **Trường hợp A — `FS1-C-...` (`OnlineManaged`, đã ghép nối Cloud):**
  - Dùng `HMAC-SHA256` với `command_signing_key` riêng của thiết bị trong DB của `famshield-server`.
  - Chuẩn hóa thông điệp: `message = "FAMSHIELD-RECOVERY-V1:" + strings.ToUpper(strings.TrimSpace(challenge_code))`
  - Lấy **6 bytes đầu (`mac[0..6]`)**, mã hóa Hex viết hoa dạng `XXXX-XXXX-XXXX`.

- **Trường hợp B — `FS1-S-...` (`StandaloneFree`, chạy độc lập):**
  - Dùng **chữ ký bất đối xứng ECDSA P-256 (SHA-256)** để đảm bảo dù mã nguồn Agent công khai 100%, không ai có thể tự sinh Khóa 2 ngoài Admin (`ngoctuct@gmail.com`).
  - Client Agent chỉ nhúng **Public Key nén SEC1** (`03b856cc2cb88d0abe4cf8092986ada99219c88d17c4300af14192f91b1b234e64`, có thể thay thế khi build qua biến môi trường `FAMSHIELD_STANDALONE_RECOVERY_PUBKEY`).
  - Admin giữ **Private Key P-256** ngoài repo để ký thông điệp `message = "FAMSHIELD-RECOVERY-V1:" + strings.ToUpper(strings.TrimSpace(challenge_code))`.
  - **Khóa 2** là chữ ký ECDSA P-256 dạng compact 64 bytes (`r || s`, mỗi thành phần 32 bytes big-endian), mã hóa **Base64url không padding** (`86` ký tự).

---

## 3. Code mẫu cho Cloud Server (`famshield-server` - Go)

```go
package recovery

import (
	"crypto/ecdsa"
	"crypto/hmac"
	"crypto/rand"
	"crypto/sha256"
	"encoding/base64"
	"encoding/hex"
	"fmt"
	"math/big"
	"strings"
)

// ComputeCloudResponseCode computes Khóa 2 (XXXX-XXXX-XXXX) for OnlineManaged (FS1-C-...).
func ComputeCloudResponseCode(deviceSigningKey string, challengeCode string) string {
	normalized := strings.ToUpper(strings.TrimSpace(challengeCode))
	message := "FAMSHIELD-RECOVERY-V1:" + normalized

	mac := hmac.New(sha256.New, []byte(deviceSigningKey))
	mac.Write([]byte(message))
	sum := mac.Sum(nil)

	code := strings.ToUpper(hex.EncodeToString(sum[:6]))
	return fmt.Sprintf("%s-%s-%s", code[0:4], code[4:8], code[8:12])
}

// ComputeStandaloneResponseCode signs Khóa 1 (FS1-S-...) with the Admin ECDSA P-256 private key
// and returns Base64url (no-padding) 64-byte compact (r || s) signature as Khóa 2.
func ComputeStandaloneResponseCode(priv *ecdsa.PrivateKey, challengeCode string) (string, error) {
	normalized := strings.ToUpper(strings.TrimSpace(challengeCode))
	message := "FAMSHIELD-RECOVERY-V1:" + normalized
	digest := sha256.Sum256([]byte(message))

	r, s, err := ecdsa.Sign(rand.Reader, priv, digest[:])
	if err != nil {
		return "", err
	}
	var sig [64]byte
	r.FillBytes(sig[:32])
	s.FillBytes(sig[32:])
	// Ensure low-S normalization if needed by verifier, or use standard P-256 curve order check
	_ = new(big.Int)
	return base64.RawURLEncoding.EncodeToString(sig[:]), nil
}
```

### Đề xuất Endpoint trên `famshield-server` (Go API & Web Admin)
1. **API dành cho Admin / Phụ huynh đã đăng nhập Cloud:**
   - `POST /v1/devices/{device_id}/recovery/respond`
   - Request body: `{ "challenge_code": "FS1-C-DEV887990-K7M4P9QX" }`
   - Server kiểm tra quyền sở hữu `device_id` thuộc `tenant_id` của phụ huynh, lấy `command_signing_key` của thiết bị từ DB, gọi `ComputeResponseCode(device.CommandSigningKey, req.ChallengeCode)` và trả về:
     ```json
     {
       "challenge_code": "FS1-C-DEV887990-K7M4P9QX",
       "response_code": "A1B2-C3D4-E5F6"
     }
     ```
2. **API dành riêng cho Super Admin (hỗ trợ StandaloneFree qua email `ngoctuct@gmail.com`):**
   - `POST /v1/admin/recovery/standalone/respond`
   - Trong trang quản trị hệ thống (chỉ Super Admin), cho phép nhập `FS1-S-LOCAL-...` để tính `ComputeStandaloneResponseCode(privKey, challengeCode)` bằng Private Key ECDSA P-256 cấu hình qua biến môi trường `FAMSHIELD_STANDALONE_RECOVERY_PRIVKEY` (không lưu vào git).
   - Ghi audit log mỗi lần sinh Khóa 2 để phục vụ truy vết (`GET /v1/admin/recovery/audit`).

---

## 4. API tương ứng trên Client Agent (`famshield-local-admin`)

- `GET /api/auth/recovery/challenge?regenerate=false`
  - Trả về `{ challenge_code, mode, device_id, support_email: "ngoctuct@gmail.com" }`.
- `POST /api/auth/recovery/reset`
  - Body: `{ "response_code": "XXXX-XXXX-XXXX", "new_pin": "654321" }`
  - Đặt lại Master PIN mới và tiêu hủy Khóa 1 hiện tại.
- `POST /api/system/uninstall`
  - Body: `{ "recovery_response": "XXXX-XXXX-XXXX" }` (không cần `master_pin` và bỏ qua 2FA OTP).
