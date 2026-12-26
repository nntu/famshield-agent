# Changelog

Tất cả các thay đổi quan trọng của dự án **FamShield Windows Agent** được ghi lại theo từng ngày trong thư mục [`docs/changelog/`](docs/changelog/).

Định dạng tài liệu dựa trên [Keep a Changelog](https://keepachangelog.com/vi/1.0.0/), và dự án tuân thủ [Semantic Versioning](https://semver.org/).

> 📚 **Kiến trúc lưu trữ Changelog 3 tầng:**
> - **`CHANGELOG.md` (Root):** Mục lục tổng hợp trỏ tới nhật ký theo ngày.
> - **[`docs/changelog/YYYY-MM-DD.md`](docs/changelog/):** Nhật ký thay đổi chi tiết theo từng ngày phát triển / phát hành.
> - **[`docs/releases/vX.Y.Z.md`](docs/releases/):** Tài liệu kỹ thuật chuyên sâu cho từng phiên bản phát hành chính thức.

---

## Mục Lục Theo Ngày (Daily Changelog Index)

| Ngày | Phiên bản / Trạng thái | Tóm tắt nổi bật | Nhật ký chi tiết | Release Notes |
| :--- | :--- | :--- | :--- | :--- |
| **2026-12-26** | `v1.1.13` | Sửa lỗi mất Internet / DNS không chạy khi nâng cấp: chỉ áp NRPT & WFP DNS sau khi `DnsProxy` bind thành công, retry bind UDP, bảo vệ rollback NRPT trong service & `FamShield.iss` | [2026-12-26.md](docs/changelog/2026-12-26.md) | [v1.1.13.md](docs/releases/v1.1.13.md) |
| **2026-12-18** | `v1.1.13` | Bắt buộc quyền Admin và báo lỗi rõ ràng khi dừng/cài đặt/khởi động `FamShieldService` trong `FamShield.iss` | [2026-12-18.md](docs/changelog/2026-12-18.md) | [v1.1.13.md](docs/releases/v1.1.13.md) |
| **2026-12-17** | `v1.0.12` | Sửa lỗi crash lặp TLS/NATS (`rustls` `aws_lc_rs` CryptoProvider) cho bản phát hành `v1.0.12` | [2026-12-17.md](docs/changelog/2026-12-17.md) | [v1.0.12.md](docs/releases/v1.0.12.md) |
| **2026-12-16** | `v1.0.12` | Sửa vòng lặp nâng cấp/gỡ cài đặt, bổ sung gỡ bằng 2FA, Khóa 1 → Khóa 2 (P-256/HMAC) & script xóa thủ công | [2026-12-16.md](docs/changelog/2026-12-16.md) | [v1.0.12.md](docs/releases/v1.0.12.md) |
| **2026-12-15** | `v1.0.11` | Mở port & truy cập Web Admin qua mạng nội bộ (LAN); Lịch ngắt mạng; Nâng cấp `windows 0.62`, Crypto/Random & Async/HTTP | [2026-12-15.md](docs/changelog/2026-12-15.md) | [v1.0.11.md](docs/releases/v1.0.11.md) |
| **2026-11-14** | `v1.0.10` | Tối ưu DNS hot-path, blocklist/whitelist, thống kê domain/program, `AgentConfig`, `rust-embed 8.14` | [2026-11-14.md](docs/changelog/2026-11-14.md) | [v1.0.10.md](docs/releases/v1.0.10.md) |
| **2026-11-06** | `v1.0.6` | Sửa quota app, Excel import, zero-panic, bỏ lazy-loading, tách SecurityTab & AuthorTab | [2026-11-06.md](docs/changelog/2026-11-06.md) | [v1.0.6.md](docs/releases/v1.0.6.md) |
| **2026-10-31** | `v1.0.5`, `v1.0.4` | Tối ưu Inno Setup & Frontend, TanStack Table, `test.ps1`, ServiceWatcher, MachineGuid, `sysinfo` | [2026-10-31.md](docs/changelog/2026-10-31.md) | [v1.0.5.md](docs/releases/v1.0.5.md) · [v1.0.4.md](docs/releases/v1.0.4.md) |
| **2026-10-24** | `v1.0.3` | Tham số hóa cấu hình động, NATS WSS, Stealth NXDOMAIN, Silent Mode, sửa spin loop | [2026-10-24.md](docs/changelog/2026-10-24.md) | [v1.0.3.md](docs/releases/v1.0.3.md) |
| **2026-10-22** | `v1.0.2` | Refinery migration + snapshot, NATS real-time, Telemetry v1.1, NUMA DNS balancer, gỡ cài đặt PIN | [2026-10-22.md](docs/changelog/2026-10-22.md) | [v1.0.2.md](docs/releases/v1.0.2.md) |
| **2026-10-21** | `v1.0.1` | Auto-update Cloudflare Worker + A/B Rollback, Biome + pnpm, Visual Verification, Tailwind v4 | [2026-10-21.md](docs/changelog/2026-10-21.md) | [v1.0.1.md](docs/releases/v1.0.1.md) |
| **2026-10-20** | `v1.0.0` | Phát hành chính thức v1.0.0: Quota app, WFP VPN/DoT block, 2FA TOTP, DNS cache, React 19 UI | [2026-10-20.md](docs/changelog/2026-10-20.md) | [v1.0.0.md](docs/releases/v1.0.0.md) |
| **2026-10-19** | `v0.1.0-rc.1` | Khởi tạo kiến trúc Windows Service, ETW, Freemium, SQLite Outbox, WFP Port 53, Argon2id + DPAPI | [2026-10-19.md](docs/changelog/2026-10-19.md) | [v0.1.0-rc.1.md](docs/releases/v0.1.0-rc.1.md) |
