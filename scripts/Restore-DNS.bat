@echo off
setlocal EnableExtensions

:: ============================================================================
:: FamShield Emergency DNS Restore & Browser DoH Policy Cleanup Tool
:: Khoi phuc DNS (IPv4 & IPv6 -> DHCP), xoa rule NRPT va DoH policy khan cap
:: Run as Administrator
:: ============================================================================

net session >nul 2>&1
if %errorlevel% neq 0 (
    echo [ERROR] Vui long chay Restore-DNS.bat voi quyen Administrator ^(Run as administrator^).
    pause
    exit /b 1
)

echo [1/4] Dang xoa cac rule NRPT DNS cua FamShield...
for %%P in (
    "HKLM\SOFTWARE\Policies\Microsoft\Windows NT\DnsClient\DnsPolicyConfig\{E6B5D7A1-8843-4C49-B944-C5200E481230}"
    "HKLM\SYSTEM\CurrentControlSet\Services\Dnscache\Parameters\DnsPolicyConfig\{E6B5D7A1-8843-4C49-B944-C5200E481230}"
    "HKLM\SOFTWARE\Policies\Microsoft\Windows NT\DnsClient\DnsPolicyConfig\{FamShield-DNS-Filter}"
    "HKLM\SYSTEM\CurrentControlSet\Services\Dnscache\Parameters\DnsPolicyConfig\{FamShield-DNS-Filter}"
) do (
    reg delete %%P /f >nul 2>&1
)

echo [2/4] Dang khoi phuc DNS ^(IPv4 ^& IPv6^) cho tat ca card mang ve che do tu dong ^(DHCP^)...
powershell -NoProfile -ExecutionPolicy Bypass -Command "Get-NetIPInterface -ErrorAction SilentlyContinue | ForEach-Object { Set-DnsClientServerAddress -InterfaceIndex $_.InterfaceIndex -ResetServerAddresses -Confirm:$false -ErrorAction SilentlyContinue }; Get-NetAdapter -ErrorAction SilentlyContinue | ForEach-Object { netsh interface ip set dns name=\"$($_.Name)\" source=dhcp | Out-Null; netsh interface ipv6 set dnsservers name=\"$($_.Name)\" source=dhcp | Out-Null }"

echo [3/4] Dang xoa chinh sach DoH trinh duyet ^(Chrome, Edge, Brave, Coc Coc, Firefox^)...
for %%K in (
    "HKLM\SOFTWARE\Policies\Google\Chrome"
    "HKLM\SOFTWARE\Policies\Microsoft\Edge"
    "HKLM\SOFTWARE\Policies\BraveSoftware\Brave"
    "HKLM\SOFTWARE\Policies\CocCoc\Browser"
) do (
    reg delete %%K /v DnsOverHttpsMode /f >nul 2>&1
    reg delete %%K /v BuiltInDnsClientEnabled /f >nul 2>&1
)
reg delete "HKLM\SOFTWARE\Policies\Mozilla\Firefox\DNSOverHTTPS" /f >nul 2>&1

echo [4/4] Dang xoa bo nho dem DNS...
ipconfig /flushdns >nul 2>&1

echo Hoan tat! Tat ca rule NRPT, chinh sach DoH va DNS ^(IPv4/IPv6^) da duoc khoi phuc ve DHCP.
pause
exit /b 0
