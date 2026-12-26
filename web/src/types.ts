export interface NetworkInterfaceInfo {
  name: string;
  mac_address: string;
  ip_addresses: string[];
  total_received_bytes: number;
  total_transmitted_bytes: number;
}

export interface SystemInfo {
  computer_name: string;
  host_name: string;
  os_name: string;
  os_version: string;
  kernel_version: string;
  cpu_arch: string;
  cpu_brand: string;
  cpu_cores: number;
  total_memory_bytes: number;
  used_memory_bytes: number;
  uptime_seconds: number;
  machine_guid?: string | null;
  networks?: NetworkInterfaceInfo[];
}

export interface StatusResponse {
  protection_active: boolean;
  monitor_mode: boolean;
  silent_mode?: boolean;
  dns_block_action?: string;
  session_helper_running: boolean;
  session_helper_status: string;
  dns_proxy_addr: string;
  wfp_status: string;
  operating_mode: 'StandaloneFree' | 'OnlineManaged';
  device_id: string;
  active_foreground_app: string;
  daily_quota_minutes: number;
  used_today_minutes: number;
  blocked_queries_today: number;
  total_queries_today: number;
  rules_count: number;
  evidence_count: number;
  app_version?: string;
  network_blocked_by_schedule?: boolean;
  system_info?: SystemInfo;
}

export interface LocalRuleRecord {
  rule_id: string;
  rule_type: 'domain' | 'application';
  payload: string;
  enabled: boolean;
  created_at: string;
  updated_at: string;
  source?: 'local' | 'cloud';
}

export interface CategorySourceFile {
  id: string;
  category_id: string;
  file_name: string;
  uploaded_at: string;
  domain_count: number;
  size_bytes?: number;
}

export interface CloudPolicyData {
  version: number;
  block_adult: boolean;
  block_gambling: boolean;
  block_violence: boolean;
  block_social: boolean;
  block_gaming: boolean;
  safesearch_enabled: boolean;
  youtube_restricted: boolean;
  silent_mode?: boolean;
  paused_until?: number;
  custom_blocked_domains?: string[];
  custom_allowed_domains?: string[];
  category_custom_domains?: Record<string, string[]>;
  category_source_files?: CategorySourceFile[];
  custom_categories?: any[];
  updated_at?: string;
}

export interface ResolvePolicyResult {
  domain: string;
  action: 'allow' | 'block' | 'monitor';
  effective_category: string;
  reason: string;
}

export interface FilterCategory {
  id: string;
  name: string;
  description: string;
  sample_seeds: string[];
}

export interface QueryLogRecord {
  domain: string;
  qtype: string;
  action: 'ALLOW' | 'BLOCK' | 'MONITOR' | 'ERROR';
  reason: string;
  rule_id?: string | null;
  occurred_at: string;
}

export interface DomainQuerySummary {
  domain: string;
  total_queries: number;
  allowed_count: number;
  blocked_count: number;
  monitored_count: number;
  error_count: number;
  last_seen_at: string;
}

export interface EvidenceItem {
  evidence_id: string;
  event_id: string;
  occurred_at: string;
  trigger: string;
  size_bytes: number;
  expires_at: string;
  thumbnail_url: string;
}

export interface SystemLogsResponse {
  lines: string[];
  total_lines: number;
  file_name: string;
}

export interface ErrorLogItem {
  error_id: string;
  module: string;
  severity: string;
  message: string;
  stack_trace?: string | null;
  occurrence_count: number;
  first_seen_at: string;
  last_seen_at: string;
  synced: boolean;
}

export interface ListErrorsResponse {
  total_count: number;
  unsynced_count: number;
  errors: ErrorLogItem[];
}

export interface PushErrorsNatsResponse {
  success: boolean;
  pushed_count: number;
  message: string;
  nats_url?: string;
}

export type TabType = 'dashboard' | 'activity' | 'rules' | 'logs' | 'system_logs' | 'evidence' | 'security' | 'author';
export type Language = 'vi' | 'en';

export interface SetupStatusResponse {
  is_configured: boolean;
  operating_mode: string;
  device_id: string;
  app_version?: string;
}

export interface InitializeSetupRequest {
  pin: string;
  profile?: string;
  blocked_categories?: string[];
  operating_mode?: string;
  enrollment_code?: string;
  server_url?: string;
}

export interface InitializeSetupResponse {
  success: boolean;
  token: string;
  recovery_key: string;
  rules_created: number;
}

export interface ServerConfig {
  operating_mode: 'StandaloneFree' | 'OnlineManaged';
  server_url: string;
  version_check_url?: string;
  tenant_id: string;
  device_id: string;
  device_name: string;
  enrollment_code?: string;
  sync_interval_secs: number;
  tls_verify: boolean;
  connection_status: string;
  last_sync_time?: string | null;
  policy_version: number;
}

export interface UpdateServerConfigRequest {
  operating_mode?: 'StandaloneFree' | 'OnlineManaged';
  server_url?: string;
  version_check_url?: string;
  tenant_id?: string;
  device_name?: string;
  enrollment_code?: string;
  sync_interval_secs?: number;
  tls_verify?: boolean;
}


export interface SystemSettings {
  server_url: string;
  version_check_url: string;
  nats_url: string;
  sync_interval_secs: number;
  heartbeat_interval_secs: number;
  dns_upstream: string;
  dns_block_action: string;
  dns_cache_ttl_secs: number;
  dns_timeout_ms: number;
  silent_mode: boolean;
  monitor_mode: boolean;
  screenshot_blur_mode: string;
  dns_log_retention_days: number;
  dns_auto_prune_enabled: boolean;
  keyboard_monitoring_enabled: boolean;
  max_pin_attempts: number;
  pin_lockout_duration_mins: number;
}

export type UpdateSystemSettingsRequest = Partial<SystemSettings>;

export interface TestConnectionResponse {
  success: boolean;
  latency_ms: number;
  message: string;
}

export interface SyncResponse {
  success: boolean;
  synced_at: string;
  policies_received: number;
  message?: string;
}

export interface BackupSettings {
  operating_mode: string;
  server_url: string;
  version_check_url?: string;
  tenant_id: string;
  device_name: string;
  sync_interval_secs: number;
  tls_verify: boolean;
  monitor_mode: boolean;
  silent_mode?: boolean;
}

export interface BackupPayload {
  format_version: string;
  created_at: string;
  app_version: string;
  device_id: string;
  settings: BackupSettings;
  rules: LocalRuleRecord[];
  checksum: string;
}

export interface RestoreResponse {
  success: boolean;
  rules_restored: number;
  message: string;
}

export interface ProtectionModeResponse {
  success: boolean;
  monitor_mode: boolean;
  silent_mode?: boolean;
  dns_block_action?: string;
}

export interface AppActivityItem {
  id: string;
  app_name: string;
  app_title: string;
  category: string;
  category_id?: string;
  is_system?: boolean;
  start_time: string;
  end_time: string;
  duration_minutes: number;
  duration_formatted: string;
  status: 'Active' | 'Normal' | 'QuotaWarning' | 'Exceeded';
}

export interface AppUsageSummary {
  app_name: string;
  app_title: string;
  category: string;
  category_id?: string;
  is_system?: boolean;
  total_duration_minutes: number;
  total_duration_formatted: string;
  percentage: number;
  session_count: number;
  first_seen_at: string;
  last_seen_at: string;
  is_active_now: boolean;
  status: 'Active' | 'QuotaWarning' | 'Normal';
}

export interface AppCategoryMetadata {
  id: string;
  name_vi: string;
  name_en: string;
  icon: string;
  is_system: boolean;
  description: string;
  app_count: number;
  total_duration_minutes: number;
  percentage: number;
}

export interface HourlyUsagePoint {
  hour: number;
  label: string;
  user_minutes: number;
  system_minutes: number;
}

export interface AppCategoryUsageBreakdown {
  category_id: string;
  category_name: string;
  total_minutes: number;
  percentage: number;
  app_count: number;
  icon: string;
  is_system: boolean;
}

export interface TimeAggregatedReport {
  period: string;
  start_date: string;
  end_date: string;
  total_active_minutes: number;
  total_system_minutes: number;
  total_screen_time_formatted: string;
  user_apps_count: number;
  system_apps_count: number;
  category_breakdown: AppCategoryUsageBreakdown[];
  hourly_distribution: HourlyUsagePoint[];
  top_user_apps: AppUsageSummary[];
  all_apps: AppUsageSummary[];
}

export interface SyncAppsResponse {
  success: boolean;
  synced_at: string;
  apps_synced: number;
  total_apps: number;
  message: string;
}

export interface WebActivityItem {
  id: number;
  domain: string;
  category: string;
  action: 'ALLOW' | 'BLOCK' | 'MONITOR';
  reason: string;
  occurred_at: string;
  source_app: string;
}

export interface UnifiedTimelineItem {
  id: string;
  item_type: 'app' | 'web' | 'keyword';
  title: string;
  subtitle: string;
  category: string;
  action: 'ALLOW' | 'BLOCK' | 'MONITOR' | 'ACTIVE' | 'VIOLATION';
  timestamp: string;
  duration_minutes: number;
}

export interface KeywordRule {
  id: string;
  pattern: string;
  category: string;
  category_name: string;
  severity: 'low' | 'medium' | 'high' | 'critical';
  enabled: boolean;
  is_custom: boolean;
}

export interface KeywordViolation {
  id: string;
  timestamp: string;
  app_name: string;
  keyword_matched: string;
  category: string;
  severity: 'low' | 'medium' | 'high' | 'critical';
  snippet_masked: string;
}

export interface KeywordConfigResponse {
  keyboard_monitoring_enabled: boolean;
  total_rules_count: number;
  violations_today_count: number;
  rules: KeywordRule[];
  recent_violations: KeywordViolation[];
}

export interface ActivitySummaryResponse {
  date: string;
  total_screen_time_minutes: number;
  total_screen_time_formatted: string;
  active_apps_count: number;
  total_web_visits_count: number;
  blocked_events_count: number;
  monitored_events_count: number;
  keyword_violations_count: number;
  app_activities: AppActivityItem[];
  grouped_apps?: AppUsageSummary[];
  web_activities: WebActivityItem[];
  keyword_violations: KeywordViolation[];
  unified_timeline: UnifiedTimelineItem[];
}

export interface UpstreamDiagnostic {
  target: string;
  addr: string;
  latency_ms: number;
  total_queries: number;
  success_count: number;
  failure_count: number;
  consecutive_fails: number;
  is_optimal: boolean;
}

export interface DnsConfigResponse {
  detected_system_dns: string[];
  current_upstream: string;
  optimal_upstream?: string | null;
  upstream_diagnostics?: UpstreamDiagnostic[];
  cache_entries: number;
  cache_hits: number;
  cache_misses: number;
}

export interface HourlyFrequency {
  hour: number;
  total_count: number;
  allowed_count: number;
  blocked_count: number;
}

export interface CaptureBlurConfig {
  blur_mode: 'none' | 'reduced' | 'full';
}

export interface SetDnsConfigResponse {
  success: boolean;
  current_upstream: string;
  message: string;
}

export interface LoginResponse {
  success: boolean;
  token?: string;
  expires_at?: string;
  requires_totp?: boolean;
  temp_auth_token?: string;
  message?: string;
  error?: string;
}

export interface TotpStatusResponse {
  enabled: boolean;
  created_at: string | null;
  last_verified_at: string | null;
  unused_backup_codes: number;
  totp_only_on_pc?: boolean;
}

export interface AuthModeResponse {
  totp_enabled: boolean;
  totp_only_on_pc: boolean;
}

export interface TotpSetupResponse {
  success: boolean;
  secret: string;
  url: string;
  qr_base64: string;
  backup_codes: string[];
}

export interface DnsRetentionConfig {
  retention_days: number;
  auto_prune: boolean;
  raw_query_logs_count: number;
  aggregated_domains_count: number;
  last_pruned_at: string | null;
}

export interface ResetReportStats {
  dns_cleared: number;
  apps_cleared: number;
  evidence_cleared: number;
  keywords_cleared: number;
}

export interface ResetReportsPayload {
  master_pin: string;
  otp_code?: string;
  scope?: string[];
}

export interface ResetReportsResponse {
  success: boolean;
  message: string;
  stats?: ResetReportStats;
  requires_otp?: boolean;
  invalid_otp?: boolean;
  locked?: boolean;
}

export interface UpdateUrlRequest {
  server_url: string;
  version_check_url?: string;
}

export interface UpdateUrlResponse {
  success: boolean;
  message: string;
  server_url: string;
  version_check_url: string;
}

export type DayOfWeek = 'mon' | 'tue' | 'wed' | 'thu' | 'fri' | 'sat' | 'sun';

export type NetworkScheduleMode = 'allow_only_in_windows' | 'block_only_in_windows';

export interface NetworkScheduleWindow {
  id: string;
  label?: string | null;
  days: DayOfWeek[];
  start: string;
  end: string;
  enabled: boolean;
}

export interface TodayOverride {
  date: string;
  extra_quota_minutes: number;
  bedtime_extension_minutes: number;
  disable_bedtime_today: boolean;
}

export interface NetworkScheduleConfig {
  enabled: boolean;
  mode: NetworkScheduleMode;
  windows: NetworkScheduleWindow[];
  block_dns?: boolean;
  allow_lan?: boolean;
  bypass_cloud?: boolean;
  override_allow_until?: number | null;
  today_override?: TodayOverride | null;
}

export interface NetworkScheduleResponse {
  success: boolean;
  config: NetworkScheduleConfig;
  should_block: boolean;
  should_block_dns: boolean;
  in_active_window: boolean;
  override_active: boolean;
  matched_window: NetworkScheduleWindow | null;
  wfp_kill_switch_active: boolean;
  local_time: string;
}
