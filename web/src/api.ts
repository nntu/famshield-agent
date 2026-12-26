import type {
  ActivitySummaryResponse,
  AppCategoryMetadata,
  AppUsageSummary,
  BackupPayload,
  CaptureBlurConfig,
  CloudPolicyData,
  DnsConfigResponse,
  DnsRetentionConfig,
  DomainQuerySummary,
  EvidenceItem,
  HourlyFrequency,
  InitializeSetupRequest,
  ListErrorsResponse,
  PushErrorsNatsResponse,
  SystemLogsResponse,
  InitializeSetupResponse,
  KeywordConfigResponse,
  KeywordRule,
  LocalRuleRecord,
  LoginResponse,
  ProtectionModeResponse,
  QueryLogRecord,
  ResetReportsPayload,
  ResetReportsResponse,
  RestoreResponse,
  ServerConfig,
  SetDnsConfigResponse,
  SetupStatusResponse,
  StatusResponse,
  SyncAppsResponse,
  SystemInfo,
  SyncResponse,
  TestConnectionResponse,
  TimeAggregatedReport,
  TotpSetupResponse,
  TotpStatusResponse,
  SystemSettings,
  UpdateSystemSettingsRequest,
  UpdateServerConfigRequest,
} from './types';

let sessionToken = localStorage.getItem('famshield_token') || '';

export const getSessionToken = () => sessionToken;

export const setSessionToken = (token: string) => {
  sessionToken = token;
  if (token) {
    localStorage.setItem('famshield_token', token);
  } else {
    localStorage.removeItem('famshield_token');
  }
};

async function apiRequest<T>(endpoint: string, options: RequestInit = {}): Promise<T> {
  const headers = new Headers(options.headers || {});
  if (sessionToken) {
    headers.set('X-FamShield-Token', sessionToken);
  }

  const response = await fetch(endpoint, {
    ...options,
    headers,
  });

  if (response.status === 401) {
    setSessionToken('');
    window.dispatchEvent(new CustomEvent('famshield_unauthorized'));
    throw new Error('Unauthorized');
  }

  if (!response.ok) {
    let errMessage = 'Request failed';
    try {
      const err = await response.json();
      if (err.error) errMessage = err.error;
    } catch {}
    throw new Error(errMessage);
  }

  return response.json();
}

export interface LanAccessStatus {
  allow_lan: boolean;
  active_port: number;
  lan_ips: string[];
  lan_urls: string[];
  public_profiles: string[];
}

export interface RecoveryChallengeResponse {
  challenge_code: string;
  mode: string;
  device_id: string;
  support_email: string;
}

export const api = {
  async verifyAuth(): Promise<boolean> {
    if (!sessionToken) return false;
    try {
      const res = await apiRequest<{ authenticated: boolean }>('/api/auth/verify');
      return res.authenticated;
    } catch {
      return false;
    }
  },

  async login(pin: string): Promise<LoginResponse> {
    try {
      const res = await fetch('/api/auth/login', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ pin }),
      });

      const data: LoginResponse = await res.json();
      if (res.ok && data.success) {
        if (data.token) {
          setSessionToken(data.token);
        }
        return data;
      }
      return { success: false, error: data.error || 'Mã PIN không chính xác' };
    } catch {
      return {
        success: false,
        error:
          'Không thể kết nối tới FamShield Service (Failed to fetch). Vui lòng kiểm tra dịch vụ FamShieldService đang chạy hoặc tải lại trang.',
      };
    }
  },

  async getAuthMode(): Promise<import('./types').AuthModeResponse> {
    try {
      const res = await fetch('/api/auth/mode');
      if (res.ok) return await res.json();
    } catch {}
    return { totp_enabled: false, totp_only_on_pc: false };
  },

  async loginTotpOnly(code: string): Promise<LoginResponse> {
    try {
      const res = await fetch('/api/auth/login/totp-only', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ code }),
      });

      const data: LoginResponse = await res.json();
      if (res.ok && data.success && data.token) {
        setSessionToken(data.token);
        return data;
      }
      return { success: false, error: data.error || 'Mã OTP không chính xác' };
    } catch {
      return {
        success: false,
        error:
          'Không thể kết nối tới FamShield Service (Failed to fetch). Vui lòng kiểm tra dịch vụ FamShieldService đang chạy hoặc tải lại trang.',
      };
    }
  },

  async loginTotp(tempAuthToken: string, code: string): Promise<LoginResponse> {
    try {
      const res = await fetch('/api/auth/login/totp', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ temp_auth_token: tempAuthToken, code }),
      });

      const data: LoginResponse = await res.json();
      if (res.ok && data.success && data.token) {
        setSessionToken(data.token);
        return data;
      }
      return { success: false, error: data.error || 'Mã xác thực không chính xác' };
    } catch {
      return {
        success: false,
        error:
          'Không thể kết nối tới FamShield Service (Failed to fetch). Vui lòng kiểm tra dịch vụ FamShieldService đang chạy hoặc tải lại trang.',
      };
    }
  },

  async logout(): Promise<void> {
    try {
      await apiRequest('/api/auth/logout', { method: 'POST' });
    } catch {}
    setSessionToken('');
  },

  async getRecoveryChallenge(regenerate = false): Promise<RecoveryChallengeResponse> {
    const query = regenerate ? '?regenerate=true' : '';
    const res = await fetch(`/api/auth/recovery/challenge${query}`);
    if (!res.ok) {
      throw new Error('Không thể tạo mã yêu cầu mở khóa (Khóa 1)');
    }
    return res.json();
  },

  async resetPinWithRecovery(
    responseCode: string,
    newPin: string
  ): Promise<{ success: boolean; message?: string; error?: string }> {
    try {
      const res = await fetch('/api/auth/recovery/reset', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ response_code: responseCode, new_pin: newPin }),
      });
      const data = await res.json();
      if (res.ok && data.success) {
        return data;
      }
      return { success: false, error: data.error || 'Khóa 2 không chính xác' };
    } catch {
      return {
        success: false,
        error:
          'Không thể kết nối tới FamShield Service. Vui lòng kiểm tra dịch vụ đang chạy.',
      };
    }
  },

  async getStatus(): Promise<StatusResponse> {
    return apiRequest<StatusResponse>('/api/status');
  },

  async getSystemInfo(): Promise<SystemInfo> {
    return apiRequest<SystemInfo>('/api/system/info');
  },

  async restartService(payload: { master_pin?: string; otp_code?: string } = {}): Promise<{
    success: boolean;
    message: string;
  }> {
    return apiRequest<{ success: boolean; message: string }>('/api/system/service/restart', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(payload),
    });
  },

  async getRules(): Promise<LocalRuleRecord[]> {
    return apiRequest<LocalRuleRecord[]>('/api/rules');
  },

  async createRule(rule: {
    rule_id: string;
    rule_type: 'domain' | 'application';
    payload_json: string;
    enabled: boolean;
  }): Promise<{ success: boolean }> {
    return apiRequest<{ success: boolean }>('/api/rules', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(rule),
    });
  },

  async createRulesBulk(
    rules: {
      rule_id: string;
      rule_type: 'domain' | 'application';
      payload_json: string;
      enabled: boolean;
    }[]
  ): Promise<{ success: boolean; imported: number }> {
    return apiRequest<{ success: boolean; imported: number }>('/api/rules/bulk', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(rules),
    });
  },

  async deleteRule(ruleId: string): Promise<{ success: boolean }> {
    return apiRequest<{ success: boolean }>(`/api/rules/${encodeURIComponent(ruleId)}`, {
      method: 'DELETE',
    });
  },

  async syncRulesToCloud(): Promise<{
    success: boolean;
    synced_domains_count: number;
    message: string;
  }> {
    return apiRequest<{ success: boolean; synced_domains_count: number; message: string }>(
      '/api/rules/sync-to-cloud',
      { method: 'POST' }
    );
  },

  async pullRulesFromCloud(): Promise<{
    success: boolean;
    policy_version: number;
    cloud_domains_count: number;
    message: string;
  }> {
    return apiRequest<{
      success: boolean;
      policy_version: number;
      cloud_domains_count: number;
      message: string;
    }>('/api/rules/pull-from-cloud', { method: 'POST' });
  },

  async getCloudPolicy(): Promise<CloudPolicyData | null> {
    try {
      return await apiRequest<CloudPolicyData>('/api/policy/cloud');
    } catch {
      return null;
    }
  },

  async updateCloudPolicy(
    patch: Partial<CloudPolicyData>
  ): Promise<{ success: boolean; policy: CloudPolicyData; message?: string }> {
    return apiRequest<{ success: boolean; policy: CloudPolicyData; message?: string }>(
      '/api/policy/cloud',
      {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify(patch),
      }
    );
  },

  async pauseFilter(seconds: number): Promise<{ success: boolean; paused_until: number }> {
    return apiRequest<{ success: boolean; paused_until: number }>('/api/filter/pause', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ seconds }),
    });
  },

  async unpauseFilter(): Promise<{ success: boolean; paused_until: number }> {
    return apiRequest<{ success: boolean; paused_until: number }>('/api/filter/unpause', {
      method: 'POST',
    });
  },

  async inspectDomain(domain: string): Promise<import('./types').ResolvePolicyResult> {
    return apiRequest<import('./types').ResolvePolicyResult>('/api/filter/inspect', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ domain }),
    });
  },

  async getDnsSummary(
    limit: number = 200,
    startTime?: string,
    endTime?: string
  ): Promise<DomainQuerySummary[]> {
    const params = new URLSearchParams();
    params.append('limit', limit.toString());
    if (startTime) params.append('start_time', startTime);
    if (endTime) params.append('end_time', endTime);
    return apiRequest<DomainQuerySummary[]>(`/api/logs/dns/summary?${params.toString()}`);
  },

  async getSystemLogs(limit: number = 200): Promise<SystemLogsResponse> {
    return apiRequest<SystemLogsResponse>(`/api/logs/system?limit=${limit}`);
  },

  getSystemLogsDownloadUrl(): string {
    const token = getSessionToken();
    return `/api/logs/system/download${token ? `?token=${encodeURIComponent(token)}` : ''}`;
  },

  async getErrors(): Promise<ListErrorsResponse> {
    return apiRequest<ListErrorsResponse>('/api/errors');
  },

  async clearErrors(): Promise<{ success: boolean; cleared_count: number }> {
    return apiRequest<{ success: boolean; cleared_count: number }>('/api/errors', {
      method: 'DELETE',
    });
  },

  async pushErrorsNats(): Promise<PushErrorsNatsResponse> {
    return apiRequest<PushErrorsNatsResponse>('/api/errors/push-nats', {
      method: 'POST',
    });
  },

  async getLogs(
    limit: number = 100,
    domain?: string,
    startTime?: string,
    endTime?: string,
    action?: string
  ): Promise<QueryLogRecord[]> {
    const params = new URLSearchParams();
    params.append('limit', limit.toString());
    if (domain) params.append('domain', domain);
    if (startTime) params.append('start_time', startTime);
    if (endTime) params.append('end_time', endTime);
    if (action) params.append('action', action);
    return apiRequest<QueryLogRecord[]>(`/api/logs/dns?${params.toString()}`);
  },

  async getDnsHourly(
    domain?: string,
    startTime?: string,
    endTime?: string
  ): Promise<HourlyFrequency[]> {
    const params = new URLSearchParams();
    if (domain) params.append('domain', domain);
    if (startTime) params.append('start_time', startTime);
    if (endTime) params.append('end_time', endTime);
    const qs = params.toString();
    return apiRequest<HourlyFrequency[]>(`/api/logs/dns/hourly${qs ? `?${qs}` : ''}`);
  },

  async getEvidence(limit: number = 50): Promise<EvidenceItem[]> {
    return apiRequest<EvidenceItem[]>(`/api/evidence?limit=${limit}`);
  },

  async changePin(payload: {
    current_pin?: string;
    recovery_key?: string;
    new_pin: string;
  }): Promise<{ success: boolean; recovery_key?: string }> {
    return apiRequest<{ success: boolean; recovery_key?: string }>('/api/settings/pin', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(payload),
    });
  },

  async enrollCloud(
    code: string
  ): Promise<{ success: boolean; operating_mode: string; device_id: string }> {
    return apiRequest<{ success: boolean; operating_mode: string; device_id: string }>(
      '/api/cloud/enroll',
      {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ enrollment_code: code }),
      }
    );
  },

  async disenrollCloud(): Promise<{ success: boolean; operating_mode: string }> {
    return apiRequest<{ success: boolean; operating_mode: string }>('/api/cloud/disenroll', {
      method: 'POST',
    });
  },

  async getSetupStatus(): Promise<SetupStatusResponse> {
    const res = await fetch('/api/setup/status');
    if (!res.ok) throw new Error('Failed to get setup status');
    return res.json();
  },

  async initializeSetup(payload: InitializeSetupRequest): Promise<InitializeSetupResponse> {
    const res = await fetch('/api/setup/initialize', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(payload),
    });
    const data = await res.json();
    if (!res.ok || !data.success) {
      throw new Error(data.error || 'Failed to initialize setup');
    }
    if (data.token) {
      setSessionToken(data.token);
    }
    return data;
  },

  async getServerConfig(): Promise<ServerConfig> {
    return apiRequest<ServerConfig>('/api/settings/server');
  },

  async updateServerConfig(req: UpdateServerConfigRequest): Promise<ServerConfig> {
    return apiRequest<ServerConfig>('/api/settings/server', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(req),
    });
  },


  async getSystemSettings(): Promise<SystemSettings> {
    return apiRequest<SystemSettings>('/api/settings/system');
  },

  async updateSystemSettings(req: UpdateSystemSettingsRequest): Promise<SystemSettings> {
    return apiRequest<SystemSettings>('/api/settings/system', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(req),
    });
  },

  async testServerConnection(serverUrl: string): Promise<TestConnectionResponse> {
    return apiRequest<TestConnectionResponse>('/api/settings/server/test', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ server_url: serverUrl }),
    });
  },

  async updateServerUrl(
    serverUrl?: string,
    versionCheckUrl?: string
  ): Promise<{
    success: boolean;
    message: string;
    server_url: string;
    version_check_url: string;
    effective_version_check_url: string;
    operating_mode: string;
  }> {
    return apiRequest('/api/system/update/url', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ server_url: serverUrl, version_check_url: versionCheckUrl }),
    });
  },

  async getUpdateUrls(): Promise<{
    operating_mode: 'StandaloneFree' | 'OnlineManaged';
    server_url: string;
    version_check_url: string;
    effective_version_check_url: string;
    auto_version_check_url: string;
    download_url: string;
  }> {
    return apiRequest('/api/system/update/url');
  },

  async syncServer(): Promise<SyncResponse> {
    return apiRequest<SyncResponse>('/api/settings/server/sync', {
      method: 'POST',
    });
  },

  async getProtectionMode(): Promise<ProtectionModeResponse> {
    return apiRequest<ProtectionModeResponse>('/api/settings/protection-mode');
  },

  async setProtectionMode(monitorMode?: boolean, silentMode?: boolean): Promise<ProtectionModeResponse> {
    const body: Record<string, any> = {};
    if (monitorMode !== undefined) body.monitor_mode = monitorMode;
    if (silentMode !== undefined) body.silent_mode = silentMode;
    return apiRequest<ProtectionModeResponse>('/api/settings/protection-mode', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(body),
    });
  },

  async setSilentMode(silentMode: boolean): Promise<any> {
    return apiRequest<any>('/api/settings/silent-mode', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ silent_mode: silentMode }),
    });
  },

  async getLanAccess(): Promise<LanAccessStatus> {
    return apiRequest<LanAccessStatus>('/api/settings/lan-access');
  },

  async setLanAccess(allowLan: boolean): Promise<{ success: boolean; allow_lan: boolean; restart_required: boolean }> {
    return apiRequest('/api/settings/lan-access', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ allow_lan: allowLan }),
    });
  },

  async setNetworkPrivate(): Promise<{ success: boolean; public_profiles: string[] }> {
    return apiRequest('/api/system/network/set-private', {
      method: 'POST',
    });
  },

  async exportBackup(): Promise<BackupPayload> {
    return apiRequest<BackupPayload>('/api/backup/export');
  },

  async restoreBackup(payload: BackupPayload): Promise<RestoreResponse> {
    return apiRequest<RestoreResponse>('/api/backup/restore', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(payload),
    });
  },

  async getActivitySummary(): Promise<ActivitySummaryResponse> {
    return apiRequest<ActivitySummaryResponse>('/api/activity/summary');
  },

  async getAppUsageSummary(
    startTime?: string,
    endTime?: string,
    excludeSystem?: boolean
  ): Promise<AppUsageSummary[]> {
    const params = new URLSearchParams();
    if (startTime) params.append('start_time', startTime);
    if (endTime) params.append('end_time', endTime);
    if (excludeSystem !== undefined) params.append('exclude_system', String(excludeSystem));
    const query = params.toString() ? `?${params.toString()}` : '';
    return apiRequest<AppUsageSummary[]>(`/api/activity/apps/summary${query}`);
  },

  async getAppCategories(startTime?: string, endTime?: string): Promise<AppCategoryMetadata[]> {
    const params = new URLSearchParams();
    if (startTime) params.append('start_time', startTime);
    if (endTime) params.append('end_time', endTime);
    const query = params.toString() ? `?${params.toString()}` : '';
    return apiRequest<AppCategoryMetadata[]>(`/api/activity/apps/categories${query}`);
  },

  async getTimeAggregatedReport(options?: {
    period?: string;
    startTime?: string;
    endTime?: string;
    excludeSystem?: boolean;
  }): Promise<TimeAggregatedReport> {
    const params = new URLSearchParams();
    if (options?.period) params.append('period', options.period);
    if (options?.startTime) params.append('start_time', options.startTime);
    if (options?.endTime) params.append('end_time', options.endTime);
    if (options?.excludeSystem !== undefined)
      params.append('exclude_system', String(options.excludeSystem));
    const query = params.toString() ? `?${params.toString()}` : '';
    return apiRequest<TimeAggregatedReport>(`/api/activity/apps/report${query}`);
  },

  async syncAppsToServer(): Promise<SyncAppsResponse> {
    return apiRequest<SyncAppsResponse>('/api/activity/apps/sync-to-server', {
      method: 'POST',
    });
  },

  async getKeywordConfig(): Promise<KeywordConfigResponse> {
    return apiRequest<KeywordConfigResponse>('/api/keywords');
  },

  async addCustomKeyword(
    pattern: string,
    category?: string,
    severity?: string
  ): Promise<KeywordRule> {
    return apiRequest<KeywordRule>('/api/keywords', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ pattern, category, severity }),
    });
  },

  async deleteCustomKeyword(id: string): Promise<void> {
    return apiRequest<void>(`/api/keywords/${id}`, {
      method: 'DELETE',
    });
  },

  async toggleKeyword(id: string, enabled: boolean): Promise<void> {
    return apiRequest<void>('/api/keywords/toggle', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ id, enabled }),
    });
  },

  async toggleKeyboardMonitoring(
    enabled: boolean
  ): Promise<{ success: boolean; enabled: boolean }> {
    return apiRequest<{ success: boolean; enabled: boolean }>('/api/keywords/monitoring', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ enabled }),
    });
  },

  async restartSessionHelper(): Promise<{
    success: boolean;
    launched: boolean;
    running: boolean;
    message: string;
  }> {
    return apiRequest<{ success: boolean; launched: boolean; running: boolean; message: string }>(
      '/api/system/session-helper/start',
      {
        method: 'POST',
      }
    );
  },

  async uninstallSystem(
    masterPin: string,
    otpCode?: string
  ): Promise<{ success: boolean; message: string; requires_otp?: boolean }> {
    return apiRequest<{ success: boolean; message: string; requires_otp?: boolean }>(
      '/api/system/uninstall',
      {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ master_pin: masterPin, otp_code: otpCode }),
      }
    );
  },

  async resetReports(payload: ResetReportsPayload): Promise<ResetReportsResponse> {
    return apiRequest<ResetReportsResponse>('/api/activity/reset', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(payload),
    });
  },

  async checkSoftwareUpdate(): Promise<{
    current_version: string;
    latest_version: string;
    update_available: boolean;
    release_date?: string;
    channel?: string;
    min_supported_version?: string;
    changelog?: string[];
    download_url?: string;
    sha256?: string;
    check_url?: string;
    message?: string;
  }> {
    return apiRequest('/api/system/update/check');
  },

  async getTotpStatus(): Promise<TotpStatusResponse> {
    return apiRequest<TotpStatusResponse>('/api/auth/totp/status');
  },

  async setTotpPcMode(totpOnlyOnPc: boolean): Promise<{
    success: boolean;
    totp_only_on_pc: boolean;
    message: string;
  }> {
    return apiRequest('/api/auth/totp/pc-mode', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ totp_only_on_pc: totpOnlyOnPc }),
    });
  },

  async setupTotp(): Promise<TotpSetupResponse> {
    return apiRequest<TotpSetupResponse>('/api/auth/totp/setup', {
      method: 'POST',
    });
  },

  async confirmTotp(code: string): Promise<{ success: boolean; message: string }> {
    return apiRequest<{ success: boolean; message: string }>('/api/auth/totp/confirm', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ code }),
    });
  },

  async disableTotp(pin: string, code?: string): Promise<{ success: boolean; message: string }> {
    return apiRequest<{ success: boolean; message: string }>('/api/auth/totp/disable', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ pin, code }),
    });
  },

  async getDnsConfig(): Promise<DnsConfigResponse> {
    return apiRequest<DnsConfigResponse>('/api/dns/config');
  },

  async setDnsConfig(upstream: string): Promise<SetDnsConfigResponse> {
    return apiRequest<SetDnsConfigResponse>('/api/dns/config', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ upstream }),
    });
  },

  async flushDnsCache(): Promise<{ success: boolean; message: string }> {
    return apiRequest<{ success: boolean; message: string }>('/api/dns/cache/flush', {
      method: 'POST',
    });
  },

  async getDnsRetention(): Promise<DnsRetentionConfig> {
    return apiRequest<DnsRetentionConfig>('/api/settings/dns-retention');
  },

  async setDnsRetention(
    retentionDays: number,
    autoPrune: boolean
  ): Promise<{ success: boolean; message: string }> {
    return apiRequest<{ success: boolean; message: string }>('/api/settings/dns-retention', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ retention_days: retentionDays, auto_prune: autoPrune }),
    });
  },

  async pruneDnsLogsNow(): Promise<{
    success: boolean;
    deleted_raw_logs: number;
    message: string;
  }> {
    return apiRequest<{ success: boolean; deleted_raw_logs: number; message: string }>(
      '/api/settings/dns-retention/prune-now',
      {
        method: 'POST',
      }
    );
  },

  async getCaptureBlur(): Promise<CaptureBlurConfig> {
    return apiRequest<CaptureBlurConfig>('/api/settings/capture-blur');
  },

  async setCaptureBlur(
    blur_mode: 'none' | 'reduced' | 'full'
  ): Promise<{ success: boolean; blur_mode: string; message: string }> {
    return apiRequest('/api/settings/capture-blur', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ blur_mode }),
    });
  },

  async getNetworkSchedule(): Promise<import('./types').NetworkScheduleResponse> {
    return apiRequest('/api/network/schedule');
  },

  async saveNetworkSchedule(
    config: import('./types').NetworkScheduleConfig
  ): Promise<import('./types').NetworkScheduleResponse> {
    return apiRequest('/api/network/schedule', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(config),
    });
  },

  async setNetworkScheduleOverride(
    minutes: number
  ): Promise<import('./types').NetworkScheduleResponse> {
    return apiRequest('/api/network/schedule/override', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ minutes }),
    });
  },

  async getBlockedServices(): Promise<{
    blocked_services: string[];
    catalog: { id: string; label: string; domains: string[] }[];
  }> {
    return apiRequest('/api/rules/services');
  },

  async setBlockedServices(
    blockedServices: string[]
  ): Promise<{ success: boolean; blocked_services: string[] }> {
    return apiRequest('/api/rules/services', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ blocked_services: blockedServices }),
    });
  },

  async saveTodayOverride(payload: {
    extra_quota_minutes?: number;
    bedtime_extension_minutes?: number;
    disable_bedtime_today?: boolean;
    reset?: boolean;
  }): Promise<import('./types').NetworkScheduleResponse> {
    return apiRequest('/api/network/schedule/today-override', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(payload),
    });
  },
};
