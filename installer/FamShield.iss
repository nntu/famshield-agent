; ==============================================================================
; FamShield Windows Inno Setup Script
; Bundles: Windows Service, Session Helper, Local Admin UI
; Registers: Windows Service (SYSTEM), NRPT DnsPolicyConfig (127.0.0.2:53)
; ==============================================================================

#define MyAppName "FamShield"
#define MyAppVersion "1.1.13"
#define MyAppPublisher "FamShield Security Team"
#define MyAppURL "https://famshield.ttcantho.io.vn"
#define MyAppExeName "famshield-service.exe"

[Setup]
AppId={{D377B812-421E-4E3E-81BA-8D2930219EF4}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppPublisher={#MyAppPublisher}
AppPublisherURL={#MyAppURL}
AppSupportURL={#MyAppURL}
AppUpdatesURL={#MyAppURL}
DefaultDirName={autopf}\{#MyAppName}
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
DisableProgramGroupPage=yes
; Register into Windows Add/Remove Programs (anti-tamper is enforced via Master PIN verification in InitializeUninstall)
CreateUninstallRegKey=yes
UpdateUninstallLogAppName=yes
UninstallDisplayIcon={app}\famshield.ico
UninstallDisplayName={#MyAppName} Protection Platform
CloseApplications=no
RestartApplications=no
LicenseFile=..\LICENSE
PrivilegesRequired=admin
OutputBaseFilename=FamShieldSetup-{#MyAppVersion}
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern
SetupIconFile=..\assets\famshield.ico

; Windows PE Header Metadata (prevents generic heuristic false positives)
VersionInfoVersion={#MyAppVersion}
VersionInfoCompany={#MyAppPublisher}
VersionInfoDescription=FamShield Windows Protection Platform Setup
VersionInfoCopyright=Copyright (C) 2025-2026 FamShield Team
VersionInfoProductName={#MyAppName}
VersionInfoProductVersion={#MyAppVersion}
VersionInfoOriginalFileName=FamShieldSetup-{#MyAppVersion}.exe
AppComments=FamShield Windows Protection Platform - Parental Control and Endpoint Security
AppContact=support@famshield.ttcantho.io.vn

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked
Name: "allow_lan_admin"; Description: "Cho phép truy cập trang quản lý từ máy khác trong mạng nội bộ (LAN)"; GroupDescription: "Cấu hình mạng & Truy cập từ xa (LAN):"
Name: "set_private_network"; Description: "Tự động chuyển kết nối mạng hiện tại sang chế độ Private (để máy khác trong nhà truy cập được)"; GroupDescription: "Cấu hình mạng & Truy cập từ xa (LAN):"

[Files]
Source: "..\target\release\famshield-service.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\release\famshield-session.exe"; DestDir: "{app}"; Flags: ignoreversion
; Web Admin UI assets are now embedded directly into famshield-service.exe via rust-embed (Single-Binary architecture)
Source: "..\assets\famshield.ico"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\FamShield Security"; Filename: "{app}\famshield-session.exe"; IconFilename: "{app}\famshield.ico"
Name: "{autodesktop}\FamShield"; Filename: "{app}\famshield-session.exe"; IconFilename: "{app}\famshield.ico"; Tasks: desktopicon

[Dirs]
Name: "{commonappdata}\FamShield"
Name: "{commonappdata}\FamShield\logs"; Permissions: users-modify

[Registry]
; Clean up any legacy malformed NRPT keys
Root: HKLM; Subkey: "SOFTWARE\Policies\Microsoft\Windows NT\DnsClient\DnsPolicyConfig\{{FamShield-DNS-Filter}"; Flags: deletekey uninsdeletekey
Root: HKLM; Subkey: "SYSTEM\CurrentControlSet\Services\Dnscache\Parameters\DnsPolicyConfig\{{FamShield-DNS-Filter}"; Flags: deletekey uninsdeletekey
; Note: NRPT rule {{E6B5D7A1-8843-4C49-B944-C5200E481230} is applied dynamically by famshield-service.exe
; ONLY after the local DNS proxy (127.0.0.2:53) has bound successfully, preventing internet outage if service startup fails.

; Suppress browser DNS-over-HTTPS (DoH) bypass
Root: HKLM; Subkey: "SOFTWARE\Policies\Google\Chrome"; ValueType: string; ValueName: "DnsOverHttpsMode"; ValueData: "off"; Flags: uninsdeletevalue
Root: HKLM; Subkey: "SOFTWARE\Policies\Microsoft\Edge"; ValueType: string; ValueName: "DnsOverHttpsMode"; ValueData: "off"; Flags: uninsdeletevalue

[Run]
; Configure Windows Firewall & Network Profile for LAN Web Admin access (if selected)
Filename: "{sys}\netsh.exe"; Parameters: "advfirewall firewall delete rule name=""FamShield Local Admin (LAN)"""; Flags: runhidden
Filename: "{sys}\netsh.exe"; Parameters: "advfirewall firewall add rule name=""FamShield Local Admin (LAN)"" dir=in action=allow protocol=TCP localport=38123,18123,28123,48123 program=""{app}\famshield-service.exe"" profile=private,domain remoteip=localsubnet"; Tasks: allow_lan_admin; Flags: runhidden
Filename: "{sys}\WindowsPowerShell\v1.0\powershell.exe"; Parameters: "-NoProfile -WindowStyle Hidden -Command ""Get-NetConnectionProfile | Where-Object {{ $_.NetworkCategory -eq 'Public' }} | Set-NetConnectionProfile -NetworkCategory Private -ErrorAction SilentlyContinue"""; Tasks: set_private_network; Flags: runhidden
; Install and start Windows Service (handled with exit-code verification in CurStepChanged ssPostInstall)
; Note: Active network adapters DNS redirection to 127.0.0.2:53 and NRPT policies are applied safely by famshield-service natively upon launch.
; Auto-launch tray agent and open local admin setup wizard in default web browser
Filename: "{app}\famshield-session.exe"; Flags: nowait postinstall skipifsilent
Filename: "http://127.0.0.1:38123"; Description: "Mở Bảng Điều Khiển Quản Trị Cục Bộ (Web Admin)"; Flags: shellexec nowait postinstall

[UninstallRun]
; 1. Terminate user session helper and service processes so binary file locks are released
Filename: "{sys}\taskkill.exe"; Parameters: "/F /IM famshield-session.exe /T"; Flags: runhidden; RunOnceId: "KillFamShieldSession"
; 2. Stop and remove Windows Service cleanly
Filename: "{sys}\sc.exe"; Parameters: "stop FamShieldService"; Flags: runhidden; RunOnceId: "StopFamShieldService"
Filename: "{sys}\taskkill.exe"; Parameters: "/F /IM famshield-service.exe /T"; Flags: runhidden; RunOnceId: "KillFamShieldService"
Filename: "{sys}\sc.exe"; Parameters: "delete FamShieldService"; Flags: runhidden; RunOnceId: "DeleteFamShieldService"
; 3. Remove NRPT rules and reset network adapters DNS back to DHCP and flush cache
Filename: "{sys}\reg.exe"; Parameters: "delete ""HKLM\SOFTWARE\Policies\Microsoft\Windows NT\DnsClient\DnsPolicyConfig\{{E6B5D7A1-8843-4C49-B944-C5200E481230}"" /f"; Flags: runhidden; RunOnceId: "DelNrptPolicy"
Filename: "{sys}\reg.exe"; Parameters: "delete ""HKLM\SYSTEM\CurrentControlSet\Services\Dnscache\Parameters\DnsPolicyConfig\{{E6B5D7A1-8843-4C49-B944-C5200E481230}"" /f"; Flags: runhidden; RunOnceId: "DelNrptSystem"
Filename: "{sys}\WindowsPowerShell\v1.0\powershell.exe"; Parameters: "-NoProfile -WindowStyle Hidden -Command ""Get-NetAdapter | Where-Object {{ $_.Status -eq 'Up' }} | ForEach-Object {{ Set-DnsClientServerAddress -InterfaceIndex $_.InterfaceIndex -ResetServerAddresses -ErrorAction SilentlyContinue }}; ipconfig /flushdns"""; Flags: runhidden; RunOnceId: "ResetDnsAddresses"
; 4. Remove Code Signing certificate from stores if present
Filename: "{sys}\certutil.exe"; Parameters: "-delstore Root ""FamShield Root CA"""; Flags: runhidden; RunOnceId: "DelCertRoot"
Filename: "{sys}\certutil.exe"; Parameters: "-delstore TrustedPublisher ""FamShield Root CA"""; Flags: runhidden; RunOnceId: "DelCertPublisher"
; 5. Remove LAN Admin Windows Firewall rule if present
Filename: "{sys}\netsh.exe"; Parameters: "advfirewall firewall delete rule name=""FamShield Local Admin (LAN)"""; Flags: runhidden; RunOnceId: "DelLanFirewallRule"

[UninstallDelete]
Type: filesandordirs; Name: "{app}\web"
Type: files; Name: "{app}\famshield-service.exe"
Type: files; Name: "{app}\famshield-session.exe"
Type: files; Name: "{app}\*.ico"
Type: files; Name: "{app}\*.cer"
Type: filesandordirs; Name: "{commonappdata}\FamShield"

[Code]
var
  ConfigPage: TInputQueryWizardPage;

function IsProcessRunning(const ImageName: String): Boolean;
var
  ResultCode: Integer;
begin
  Result := False;
  if Exec(ExpandConstant('{cmd}'),
          '/C tasklist /FI "IMAGENAME eq ' + ImageName + '" /NH | find /I "' + ImageName + '"',
          '', SW_HIDE, ewWaitUntilTerminated, ResultCode) then
  begin
    Result := (ResultCode = 0);
  end;
end;

function InitializeSetup(): Boolean;
begin
  Result := True;
  if not IsAdmin then
  begin
    Log('ERROR: Setup was not launched with Administrator privileges.');
    SuppressibleMsgBox(
      'FamShield yêu cầu quyền Quản trị viên (Administrator) để dừng và cập nhật dịch vụ hệ thống (LocalSystem).' + #13#10#13#10 +
      'Vui lòng nhấp chuột phải vào file cài đặt và chọn "Run as administrator".',
      mbError, MB_OK, IDOK);
    Result := False;
  end;
end;

// Initialize custom wizard page for Server URL and Enrollment Code configuration
procedure InitializeWizard;
var
  DefaultServerUrl: String;
  DefaultCode: String;
begin
  // Support silent/command-line parameter overrides: /SERVER="https://..." /CODE="123456"
  DefaultServerUrl := ExpandConstant('{param:SERVER|https://famshield.ttcantho.io.vn}');
  DefaultCode := ExpandConstant('{param:CODE|}');

  // Create wizard page right after Destination Directory page
  ConfigPage := CreateInputQueryPage(wpSelectDir,
    'Cấu hình Máy chủ Cập nhật & Ghép nối',
    'Thiết lập địa chỉ máy chủ Cloud Server và mã ghép nối bảo vệ thiết bị',
    'FamShield hỗ trợ cả hai chế độ: Cloud Managed (kết nối máy chủ) và Standalone Free (chạy độc lập).'#13#10 +
    'Vui lòng nhập địa chỉ máy chủ cập nhật (Update / Cloud Server URL) và mã ghép nối bên dưới:');

  ConfigPage.Add('Địa chỉ máy chủ (Server URL / Update Check):', False);
  ConfigPage.Values[0] := DefaultServerUrl;

  ConfigPage.Add('Mã ghép nối thiết bị (Enrollment Code - 6 số, để trống nếu dùng Standalone Free):', False);
  ConfigPage.Values[1] := DefaultCode;
end;

// Validate user input before proceeding to next wizard page
function NextButtonClick(CurPageID: Integer): Boolean;
var
  ServerUrlInput: String;
  CodeInput: String;
  I: Integer;
begin
  Result := True;
  if CurPageID = ConfigPage.ID then
  begin
    ServerUrlInput := Trim(ConfigPage.Values[0]);
    if ServerUrlInput = '' then
    begin
      MsgBox('Vui lòng nhập địa chỉ máy chủ hợp lệ (ví dụ: https://famshield.ttcantho.io.vn hoặc https://cloud.famshield.vn)', mbError, MB_OK);
      Result := False;
      Exit;
    end;

    if (Pos('http://', Lowercase(ServerUrlInput)) <> 1) and (Pos('https://', Lowercase(ServerUrlInput)) <> 1) then
    begin
      MsgBox('Địa chỉ máy chủ phải bắt đầu bằng http:// hoặc https://', mbError, MB_OK);
      Result := False;
      Exit;
    end;

    CodeInput := Trim(ConfigPage.Values[1]);
    if CodeInput <> '' then
    begin
      if Length(CodeInput) <> 6 then
      begin
        MsgBox('Mã ghép nối phải đúng 6 chữ số (hoặc để trống nếu dùng chế độ Standalone Free)', mbError, MB_OK);
        Result := False;
        Exit;
      end;

      for I := 1 to Length(CodeInput) do
      begin
        if (CodeInput[I] < '0') or (CodeInput[I] > '9') then
        begin
          MsgBox('Mã ghép nối chỉ được chứa các ký tự số (0-9)', mbError, MB_OK);
          Result := False;
          Exit;
        end;
      end;
    end;
  end;
end;

procedure InstallAndStartService();
var
  ResultCode: Integer;
  AppDir: String;
  BinPathArg: String;
  ErrMsg: String;
begin
  AppDir := ExpandConstant('{app}');
  BinPathArg := '"' + AppDir + '\famshield-service.exe"';

  // 1. Create service (0 = created, 1073 = ERROR_SERVICE_EXISTS on upgrade)
  if not Exec(ExpandConstant('{sys}\sc.exe'),
              'create FamShieldService binPath= ' + BinPathArg + ' start= auto obj= LocalSystem DisplayName= "FamShield Security Platform"',
              '', SW_HIDE, ewWaitUntilTerminated, ResultCode) or ((ResultCode <> 0) and (ResultCode <> 1073)) then
  begin
    ErrMsg := Format('Không thể đăng ký dịch vụ FamShieldService (mã lỗi: %d). Vui lòng chạy bộ cài với quyền Administrator.', [ResultCode]);
    Log('ERROR: ' + ErrMsg);
    SuppressibleMsgBox(ErrMsg, mbError, MB_OK, IDOK);
    RaiseException(ErrMsg);
  end;

  // 2. Update service configuration (important on upgrade)
  if not Exec(ExpandConstant('{sys}\sc.exe'),
              'config FamShieldService binPath= ' + BinPathArg + ' start= auto obj= LocalSystem DisplayName= "FamShield Security Platform"',
              '', SW_HIDE, ewWaitUntilTerminated, ResultCode) or (ResultCode <> 0) then
  begin
    ErrMsg := Format('Không thể cấu hình dịch vụ FamShieldService (mã lỗi: %d).', [ResultCode]);
    Log('ERROR: ' + ErrMsg);
    SuppressibleMsgBox(ErrMsg, mbError, MB_OK, IDOK);
    RaiseException(ErrMsg);
  end;

  Exec(ExpandConstant('{sys}\sc.exe'),
       'description FamShieldService "Unified parental control, NUMA DNS proxy and application filtering"',
       '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
  Exec(ExpandConstant('{sys}\sc.exe'),
       'failure FamShieldService reset= 86400 actions= restart/2000/restart/5000/restart/10000',
       '', SW_HIDE, ewWaitUntilTerminated, ResultCode);

  // 3. Start service (0 = started, 1056 = ERROR_SERVICE_ALREADY_RUNNING)
  if not Exec(ExpandConstant('{sys}\sc.exe'),
              'start FamShieldService',
              '', SW_HIDE, ewWaitUntilTerminated, ResultCode) or ((ResultCode <> 0) and (ResultCode <> 1056)) then
  begin
    Exec(ExpandConstant('{sys}\reg.exe'), 'delete "HKLM\SOFTWARE\Policies\Microsoft\Windows NT\DnsClient\DnsPolicyConfig\{E6B5D7A1-8843-4C49-B944-C5200E481230}" /f', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
    Exec(ExpandConstant('{sys}\reg.exe'), 'delete "HKLM\SYSTEM\CurrentControlSet\Services\Dnscache\Parameters\DnsPolicyConfig\{E6B5D7A1-8843-4C49-B944-C5200E481230}" /f', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
    ErrMsg := Format('Không thể khởi động dịch vụ FamShieldService (mã lỗi: %d). Vui lòng kiểm tra quyền Administrator hoặc nhật ký hệ thống.', [ResultCode]);
    Log('ERROR: ' + ErrMsg);
    SuppressibleMsgBox(ErrMsg, mbError, MB_OK, IDOK);
    RaiseException(ErrMsg);
  end;

  // 4. Verify famshield-service.exe remains running after initial startup (catch immediate crash/exit)
  Sleep(1500);
  if not IsProcessRunning('famshield-service.exe') then
  begin
    Exec(ExpandConstant('{sys}\reg.exe'), 'delete "HKLM\SOFTWARE\Policies\Microsoft\Windows NT\DnsClient\DnsPolicyConfig\{E6B5D7A1-8843-4C49-B944-C5200E481230}" /f', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
    Exec(ExpandConstant('{sys}\reg.exe'), 'delete "HKLM\SYSTEM\CurrentControlSet\Services\Dnscache\Parameters\DnsPolicyConfig\{E6B5D7A1-8843-4C49-B944-C5200E481230}" /f', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
    ErrMsg := 'Dịch vụ FamShieldService đã tự thoát ngay sau khi khởi động. Vui lòng kiểm tra nhật ký tại C:\ProgramData\FamShield\logs.';
    Log('ERROR: ' + ErrMsg);
    SuppressibleMsgBox(ErrMsg, mbError, MB_OK, IDOK);
    RaiseException(ErrMsg);
  end;
end;

// Write bootstrap configuration and server_url.txt after installation files are extracted
procedure CurStepChanged(CurStep: TSetupStep);
var
  DataDir: String;
  ServerUrlVal: String;
  EnrollCodeVal: String;
  AllowLanParam: String;
  AllowLanVal: String;
  BootstrapJson: String;
begin
  if CurStep = ssPostInstall then
  begin
    DataDir := ExpandConstant('{commonappdata}\FamShield');
    ForceDirectories(DataDir);

    ServerUrlVal := Trim(ConfigPage.Values[0]);
    if ServerUrlVal = '' then
      ServerUrlVal := 'https://famshield.ttcantho.io.vn';

    EnrollCodeVal := Trim(ConfigPage.Values[1]);

    AllowLanParam := Trim(ExpandConstant('{param:ALLOW_LAN|}'));
    if AllowLanParam = '0' then
      AllowLanVal := 'false'
    else if AllowLanParam = '1' then
      AllowLanVal := 'true'
    else if WizardIsTaskSelected('allow_lan_admin') then
      AllowLanVal := 'true'
    else
      AllowLanVal := 'false';

    // Save server_url.txt for immediate resolution by agent and local admin
    SaveStringToFile(DataDir + '\server_url.txt', ServerUrlVal, False);

    // Save bootstrap.json for auto-enrollment and LAN admin bind configuration on first start
    BootstrapJson := '{"server_url":"' + ServerUrlVal + '","enrollment_code":"' + EnrollCodeVal + '","allow_lan_admin":' + AllowLanVal + '}';
    SaveStringToFile(DataDir + '\bootstrap.json', BootstrapJson, False);

    // Install, configure, and start Windows Service with explicit error reporting
    InstallAndStartService();
  end;
end;

// Clean up existing service and terminate running processes before files extraction
function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  ResultCode: Integer;
  WaitCount: Integer;
begin
  Result := '';

  if not IsAdmin then
  begin
    Result := 'FamShield yêu cầu quyền Quản trị viên (Administrator) để dừng dịch vụ hệ thống và ghi đè tập tin.' + #13#10 +
              'Vui lòng chạy lại bộ cài với quyền "Run as administrator".';
    Exit;
  end;

  // 1. Terminate user session helper first so it does not auto-restart the service during upgrade
  Exec(ExpandConstant('{sys}\taskkill.exe'), '/F /IM famshield-session.exe /T', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);

  // 2. Stop existing service cleanly and wait for famshield-service.exe to exit (sc stop is asynchronous)
  Exec(ExpandConstant('{sys}\sc.exe'), 'stop FamShieldService', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);

  WaitCount := 0;
  while IsProcessRunning('famshield-service.exe') and (WaitCount < 24) do
  begin
    Sleep(500);
    WaitCount := WaitCount + 1;
  end;

  // 3. Fallback: forcefully kill lingering famshield-service.exe if graceful stop timed out
  if IsProcessRunning('famshield-service.exe') then
  begin
    Exec(ExpandConstant('{sys}\taskkill.exe'), '/F /IM famshield-service.exe /T', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
    WaitCount := 0;
    while IsProcessRunning('famshield-service.exe') and (WaitCount < 6) do
    begin
      Sleep(500);
      WaitCount := WaitCount + 1;
    end;
  end;

  // 4. Abort with an explicit error if the SYSTEM service process is still locked/running
  if IsProcessRunning('famshield-service.exe') then
  begin
    Result := 'Không thể dừng dịch vụ FamShieldService (đang chạy với quyền SYSTEM).' + #13#10 +
              'Bộ cài cần quyền Administrator để dừng dịch vụ trước khi cập nhật. Vui lòng chạy lại với quyền "Run as administrator" hoặc khởi động lại máy rồi cài đặt lại.';
    Exit;
  end;

  // Brief settle for file handles to be fully released by Windows
  Sleep(500);
end;

// Prompt for parent confirmation when uninstaller is launched manually
function InitializeUninstall(): Boolean;
var
  ResultCode: Integer;
begin
  Result := True;
  if not UninstallSilent then
  begin
    // Anti-tamper: Direct execution of unins000.exe requires Master PIN authentication
    if FileExists(ExpandConstant('{app}\famshield-session.exe')) then
    begin
      MsgBox('CẢNH BÁO BẢO MẬT PHỤ HUYNH:' + #13#10#13#10 +
             'Để gỡ cài đặt FamShield, bạn cần xác thực Master PIN.' + #13#10 +
             'FamShield đang khởi chạy cửa sổ xác thực an toàn...',
             mbInformation, MB_OK);
      if Exec(ExpandConstant('{app}\famshield-session.exe'), '--uninstall', '', SW_SHOW, ewNoWait, ResultCode) then
      begin
        Result := False;
        Exit;
      end;
    end
    else
    begin
      if MsgBox('CẢNH BÁO BẢO MẬT:' + #13#10#13#10 +
                'Bạn có chắc chắn muốn gỡ bỏ FamShield?' + #13#10 +
                'Toàn bộ cấu hình bảo vệ sẽ bị dừng và cài đặt DNS mạng sẽ được khôi phục về ban đầu.',
                mbConfirmation, MB_YESNO or MB_DEFBUTTON2) <> IDYES then
      begin
        Result := False;
        Exit;
      end;
    end;
  end;
end;
