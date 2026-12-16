<#
.SYNOPSIS
    Manual / Emergency Force-Uninstall Script for FamShield Windows Agent.

.DESCRIPTION
    Removes FamShield completely when the standard uninstaller cannot run
    (for example, if FamShieldService is stopped or stuck in MARKED_FOR_DELETE).
    Requires Administrator privileges.

.PARAMETER KeepData
    Preserve C:\ProgramData\FamShield (database, Master PIN, rules, logs) for reinstallation.
#>

[CmdletBinding(SupportsShouldProcess = $true)]
param (
    [switch]$KeepData,
    [switch]$ForceNoBinary
)

$ErrorActionPreference = "Continue"

$currentPrincipal = New-Object Security.Principal.WindowsPrincipal([Security.Principal.WindowsIdentity]::GetCurrent())
if (-not $currentPrincipal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
    Write-Error "Script nay yeu cau quyen Administrator. Vui long mo PowerShell bang 'Run as Administrator'."
    exit 1
}

$installDir = Join-Path $env:ProgramFiles "FamShield"
$dataDir = Join-Path $env:ProgramData "FamShield"
$serviceExe = Join-Path $installDir "famshield-service.exe"
$dbPath = Join-Path $dataDir "famshield.db"

if (Test-Path $dbPath) {
    if (Test-Path $serviceExe) {
        $securePin = Read-Host "Nhap Master PIN Phu Huynh de xac nhan go bo" -AsSecureString
        $bstr = [Runtime.InteropServices.Marshal]::SecureStringToBSTR($securePin)
        try {
            $plainPin = [Runtime.InteropServices.Marshal]::PtrToStringAuto($bstr)
        } finally {
            [Runtime.InteropServices.Marshal]::ZeroFreeBSTR($bstr)
        }

        if ([string]::IsNullOrWhiteSpace($plainPin)) {
            Write-Error "Master PIN khong duoc de trong. Huy go cai dat."
            exit 1
        }

        & $serviceExe --verify-pin $plainPin
        if ($LASTEXITCODE -eq 2) {
            $otpCode = Read-Host "Tai khoan bat 2FA. Nhap ma OTP 6 so (hoac ma du phong)"
            & $serviceExe --verify-pin $plainPin --otp $otpCode
        }
        if ($LASTEXITCODE -ne 0) {
            Write-Error "Xac thuc Master PIN / 2FA that bai. Huy go cai dat."
            exit 1
        }
    } elseif (-not $ForceNoBinary) {
        Write-Error "Khong tim thay $serviceExe de xac thuc Master PIN. Neu file da bi xoa do loi cai dat, hay chay lai voi tham so -ForceNoBinary."
        exit 1
    }
}

Write-Host "==> [1/7] Dung tien trinh famshield-session va FamShieldService..." -ForegroundColor Cyan
& taskkill.exe /F /IM famshield-session.exe /T 2>$null | Out-Null
& sc.exe stop FamShieldService 2>$null | Out-Null
Start-Sleep -Milliseconds 800
& taskkill.exe /F /IM famshield-service.exe /T 2>$null | Out-Null
& sc.exe delete FamShieldService 2>$null | Out-Null
Start-Sleep -Milliseconds 800

Write-Host "==> [2/7] Go bo rule NRPT DNS va khoi phuc DNS mang ve DHCP..." -ForegroundColor Cyan
$nrptPaths = @(
    "HKLM:\SOFTWARE\Policies\Microsoft\Windows NT\DnsClient\DnsPolicyConfig\{E6B5D7A1-8843-4C49-B944-C5200E481230}",
    "HKLM:\SYSTEM\CurrentControlSet\Services\Dnscache\Parameters\DnsPolicyConfig\{E6B5D7A1-8843-4C49-B944-C5200E481230}",
    "HKLM:\SOFTWARE\Policies\Microsoft\Windows NT\DnsClient\DnsPolicyConfig\{FamShield-DNS-Filter}",
    "HKLM:\SYSTEM\CurrentControlSet\Services\Dnscache\Parameters\DnsPolicyConfig\{FamShield-DNS-Filter}"
)
foreach ($p in $nrptPaths) {
    if (Test-Path $p) {
        Remove-Item -Path $p -Recurse -Force -ErrorAction SilentlyContinue
    }
}

$dohPaths = @(
    "HKLM:\SOFTWARE\Policies\Google\Chrome",
    "HKLM:\SOFTWARE\Policies\Microsoft\Edge"
)
foreach ($p in $dohPaths) {
    if (Test-Path $p) {
        Remove-ItemProperty -Path $p -Name "DnsOverHttpsMode" -ErrorAction SilentlyContinue
    }
}

Get-NetAdapter -ErrorAction SilentlyContinue | ForEach-Object {
    Set-DnsClientServerAddress -InterfaceIndex $_.InterfaceIndex -ResetServerAddresses -ErrorAction SilentlyContinue
}
& ipconfig.exe /flushdns 2>$null | Out-Null

Write-Host "==> [3/7] Xoa rule Windows Firewall (LAN Admin)..." -ForegroundColor Cyan
& netsh.exe advfirewall firewall delete rule name="FamShield Local Admin (LAN)" 2>$null | Out-Null

Write-Host "==> [4/7] Go bo chung chi FamShield Root CA (neu co)..." -ForegroundColor Cyan
& certutil.exe -delstore Root "FamShield Root CA" 2>$null | Out-Null
& certutil.exe -delstore TrustedPublisher "FamShield Root CA" 2>$null | Out-Null

Write-Host "==> [5/7] Xoa thu muc cai dat va shortcut..." -ForegroundColor Cyan
if (Test-Path $installDir) {
    Remove-Item -Path $installDir -Recurse -Force -ErrorAction SilentlyContinue
}

$startMenuShortcut = Join-Path $env:ProgramData "Microsoft\Windows\Start Menu\Programs\FamShield Security.lnk"
if (Test-Path $startMenuShortcut) {
    Remove-Item -Path $startMenuShortcut -Force -ErrorAction SilentlyContinue
}
$desktopShortcut = Join-Path $env:Public "Desktop\FamShield.lnk"
if (Test-Path $desktopShortcut) {
    Remove-Item -Path $desktopShortcut -Force -ErrorAction SilentlyContinue
}

Write-Host "==> [6/7] Xoa thong tin go cai dat trong Registry..." -ForegroundColor Cyan
$uninstReg = "HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\{D377B812-421E-4E3E-81BA-8D2930219EF4}_is1"
if (Test-Path $uninstReg) {
    Remove-Item -Path $uninstReg -Recurse -Force -ErrorAction SilentlyContinue
}

Write-Host "==> [7/7] Xu ly du lieu tai ProgramData..." -ForegroundColor Cyan
if ($KeepData) {
    Write-Host "    Giu lai du lieu cau hinh tai $dataDir (-KeepData)." -ForegroundColor Yellow
} elseif (Test-Path $dataDir) {
    Remove-Item -Path $dataDir -Recurse -Force -ErrorAction SilentlyContinue
}

Write-Host ""
Write-Host "Hoan tat go bo thu cong FamShield!" -ForegroundColor Green
if (Get-Service -Name "FamShieldService" -ErrorAction SilentlyContinue) {
    Write-Warning "FamShieldService van con trong danh sach SCM (co the dang cho khoi dong lai). Hay khoi dong lai Windows neu can cai lai ngay."
}
