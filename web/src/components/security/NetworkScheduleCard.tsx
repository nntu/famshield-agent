import type React from 'react';
import { useCallback, useEffect, useState } from 'react';
import {
  AlertTriangle,
  CalendarClock,
  Check,
  Clock,
  Plus,
  RefreshCw,
  ShieldAlert,
  ShieldCheck,
  Timer,
  Trash2,
  Wifi,
  WifiOff,
} from 'lucide-react';
import { api } from '../../api';
import type {
  DayOfWeek,
  Language,
  NetworkScheduleConfig,
  NetworkScheduleMode,
  NetworkScheduleResponse,
  NetworkScheduleWindow,
} from '../../types';

interface NetworkScheduleCardProps {
  lang: Language;
  onShowToast: (msg: string, type?: 'success' | 'error' | 'info') => void;
}

const ALL_DAYS: { id: DayOfWeek; vi: string; en: string }[] = [
  { id: 'mon', vi: 'T2', en: 'Mon' },
  { id: 'tue', vi: 'T3', en: 'Tue' },
  { id: 'wed', vi: 'T4', en: 'Wed' },
  { id: 'thu', vi: 'T5', en: 'Thu' },
  { id: 'fri', vi: 'T6', en: 'Fri' },
  { id: 'sat', vi: 'T7', en: 'Sat' },
  { id: 'sun', vi: 'CN', en: 'Sun' },
];

const WEEKDAYS: DayOfWeek[] = ['mon', 'tue', 'wed', 'thu', 'fri'];
const WEEKEND: DayOfWeek[] = ['sat', 'sun'];

export const NetworkScheduleCard: React.FC<NetworkScheduleCardProps> = ({ lang, onShowToast }) => {
  const isVi = lang === 'vi';

  const [config, setConfig] = useState<NetworkScheduleConfig>({
    enabled: false,
    mode: 'block_only_in_windows',
    windows: [],
    block_dns: true,
    allow_lan: true,
    bypass_cloud: true,
    override_allow_until: null,
  });
  const [runtime, setRuntime] = useState<NetworkScheduleResponse | null>(null);
  const [loading, setLoading] = useState(true);
  const [saving, setSaving] = useState(false);
  const [dirty, setDirty] = useState(false);

  // New window form state
  const [newLabel, setNewLabel] = useState('');
  const [newStart, setNewStart] = useState('22:00');
  const [newEnd, setNewEnd] = useState('06:00');
  const [newDays, setNewDays] = useState<DayOfWeek[]>(['mon', 'tue', 'wed', 'thu', 'fri', 'sat', 'sun']);

  const fetchSchedule = useCallback(async () => {
    try {
      const res = await api.getNetworkSchedule();
      setConfig({
        ...res.config,
        block_dns: res.config.block_dns ?? true,
        allow_lan: res.config.allow_lan ?? true,
        bypass_cloud: res.config.bypass_cloud ?? true,
      });
      setRuntime(res);
      setDirty(false);
    } catch {
      // ignore initial error if unauthenticated
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    fetchSchedule();
  }, [fetchSchedule]);

  const handleSave = async (nextConfig: NetworkScheduleConfig = config) => {
    setSaving(true);
    try {
      const res = await api.saveNetworkSchedule(nextConfig);
      setConfig(res.config);
      setRuntime(res);
      setDirty(false);
      onShowToast(
        isVi ? 'Đã lưu và áp dụng lịch ngắt mạng' : 'Network schedule saved & applied',
        'success'
      );
    } catch (e: any) {
      onShowToast(
        e.message || (isVi ? 'Lỗi lưu lịch ngắt mạng' : 'Failed to save network schedule'),
        'error'
      );
    } finally {
      setSaving(false);
    }
  };

  // Auto-save when toggling the master switch so users don't forget to click Save
  const toggleMasterEnabled = async () => {
    const next = { ...config, enabled: !config.enabled };
    setConfig(next);
    await handleSave(next);
  };

  const handleOverride = async (minutes: number) => {
    setSaving(true);
    try {
      const res = await api.setNetworkScheduleOverride(minutes);
      setConfig(res.config);
      setRuntime(res);
      onShowToast(
        minutes === 0
          ? isVi
            ? 'Đã hủy mở mạng tạm thời'
            : 'Temporary override cancelled'
          : isVi
            ? `Đã mở mạng tạm thời trong ${minutes} phút`
            : `Network temporarily allowed for ${minutes} minutes`,
        'success'
      );
    } catch (e: any) {
      onShowToast(e.message || 'Failed to set override', 'error');
    } finally {
      setSaving(false);
    }
  };

  const todayLocalStr = (() => {
    const d = new Date();
    const y = d.getFullYear();
    const m = String(d.getMonth() + 1).padStart(2, '0');
    const day = String(d.getDate()).padStart(2, '0');
    return `${y}-${m}-${day}`;
  })();

  const activeTodayOverride =
    config.today_override && config.today_override.date === todayLocalStr
      ? config.today_override
      : null;

  const handleTodayOverride = async (payload: {
    extra_quota_minutes?: number;
    bedtime_extension_minutes?: number;
    disable_bedtime_today?: boolean;
    reset?: boolean;
  }) => {
    setSaving(true);
    try {
      const res = await api.saveTodayOverride(payload);
      setConfig(res.config);
      setRuntime(res);
      onShowToast(
        payload.reset
          ? isVi
            ? 'Đã đặt lại ngoại lệ hôm nay'
            : 'Today-only override reset'
          : isVi
            ? 'Đã áp dụng ngoại lệ "Chỉ hôm nay thôi" (tự hết hạn sau 00:00)'
            : 'Applied "Today Only" override (resets at midnight)',
        'success'
      );
    } catch (e: any) {
      onShowToast(e.message || 'Failed to save today override', 'error');
    } finally {
      setSaving(false);
    }
  };

  const selectMode = (mode: NetworkScheduleMode) => {
    setConfig({ ...config, mode });
    setDirty(true);
  };

  const toggleNewDay = (day: DayOfWeek) => {
    setNewDays((prev) =>
      prev.includes(day) ? prev.filter((d) => d !== day) : [...prev, day]
    );
  };

  const handleAddWindow = () => {
    if (newDays.length === 0) {
      onShowToast(
        isVi ? 'Vui lòng chọn ít nhất 1 ngày trong tuần' : 'Select at least one day of the week',
        'error'
      );
      return;
    }
    if (!newStart || !newEnd || newStart === newEnd) {
      onShowToast(
        isVi ? 'Giờ bắt đầu và kết thúc không được trùng nhau' : 'Start and end time must differ',
        'error'
      );
      return;
    }

    const orderedDays = ALL_DAYS.map((d) => d.id).filter((id) => newDays.includes(id));
    const win: NetworkScheduleWindow = {
      id: `win-${Date.now()}-${Math.random().toString(36).slice(2, 6)}`,
      label: newLabel.trim() || undefined,
      days: orderedDays,
      start: newStart,
      end: newEnd,
      enabled: true,
    };

    setConfig({
      ...config,
      windows: [...config.windows, win],
    });
    setNewLabel('');
    setDirty(true);
  };

  const toggleWindowEnabled = (id: string) => {
    setConfig({
      ...config,
      windows: config.windows.map((w) => (w.id === id ? { ...w, enabled: !w.enabled } : w)),
    });
    setDirty(true);
  };

  const removeWindow = (id: string) => {
    setConfig({
      ...config,
      windows: config.windows.filter((w) => w.id !== id),
    });
    setDirty(true);
  };

  const applyPreset = (label: string, start: string, end: string, days: DayOfWeek[]) => {
    const win: NetworkScheduleWindow = {
      id: `win-${Date.now()}-${Math.random().toString(36).slice(2, 6)}`,
      label,
      days,
      start,
      end,
      enabled: true,
    };
    setConfig({
      ...config,
      windows: [...config.windows, win],
    });
    setDirty(true);
  };

  const isCurrentlyBlocked = runtime?.should_block ?? false;
  const wfpMismatch = Boolean(runtime?.should_block && !runtime?.wfp_kill_switch_active);
  const overrideActive = Boolean(runtime?.override_active);
  const overrideUntilStr =
    overrideActive && config.override_allow_until
      ? new Date(config.override_allow_until * 1000).toLocaleTimeString([], {
          hour: '2-digit',
          minute: '2-digit',
        })
      : null;

  return (
    <div className="bg-white rounded-2xl border border-slate-200/80 shadow-xs overflow-hidden">
      {/* Header */}
      <div className="px-6 py-4 border-b border-slate-100 flex flex-wrap items-center justify-between gap-3 bg-slate-50/60">
        <div className="flex items-center gap-3">
          <div
            className={`w-10 h-10 rounded-xl flex items-center justify-center shrink-0 ${
              isCurrentlyBlocked
                ? 'bg-rose-100 text-rose-600'
                : config.enabled
                  ? 'bg-emerald-100 text-emerald-600'
                  : 'bg-sky-100 text-sky-600'
            }`}
          >
            {isCurrentlyBlocked ? <WifiOff className="w-5 h-5" /> : <CalendarClock className="w-5 h-5" />}
          </div>
          <div>
            <div className="flex items-center gap-2 flex-wrap">
              <h3 className="text-sm font-bold text-slate-900">
                {isVi ? 'Lịch Ngắt Mạng Theo Khung Giờ & Tuần' : 'Weekly Network Kill-Switch Schedule'}
              </h3>
              {runtime && (
                <span
                  className={`inline-flex items-center gap-1 text-[11px] font-bold px-2.5 py-0.5 rounded-full ${
                    !config.enabled
                      ? 'bg-slate-100 text-slate-600'
                      : overrideActive
                        ? 'bg-amber-100 text-amber-800'
                        : isCurrentlyBlocked
                          ? 'bg-rose-100 text-rose-700'
                          : 'bg-emerald-100 text-emerald-700'
                  }`}
                >
                  {!config.enabled ? (
                    isVi ? 'Đang tắt lịch' : 'Schedule Off'
                  ) : overrideActive ? (
                    <>
                      <Timer className="w-3 h-3" />
                      {isVi ? `Mở tạm đến ${overrideUntilStr}` : `Override until ${overrideUntilStr}`}
                    </>
                  ) : isCurrentlyBlocked ? (
                    <>
                      <WifiOff className="w-3 h-3" />
                      {runtime.should_block_dns
                        ? isVi
                          ? 'Đang ngắt mạng + DNS'
                          : 'Network + DNS Blocked'
                        : isVi
                          ? 'Đang ngắt mạng'
                          : 'Network Blocked'}
                    </>
                  ) : (
                    <>
                      <Wifi className="w-3 h-3" />
                      {isVi ? 'Đang mở mạng' : 'Network Allowed'}
                    </>
                  )}
                </span>
              )}
            </div>
            <p className="text-xs text-slate-500 mt-0.5">
              {isVi
                ? 'Tự động ngắt kết nối Internet & DNS ở tầng WFP theo khung giờ và thứ trong tuần.'
                : 'Automatically block Internet & DNS via Windows WFP based on weekly time slots.'}
            </p>
          </div>
        </div>

        <div className="flex items-center gap-2">
          <button
            type="button"
            onClick={fetchSchedule}
            className="p-2 rounded-lg text-slate-500 hover:text-slate-700 hover:bg-slate-100 transition cursor-pointer"
            title={isVi ? 'Làm mới trạng thái' : 'Refresh status'}
          >
            <RefreshCw className={`w-4 h-4 ${loading ? 'animate-spin' : ''}`} />
          </button>

          <button
            type="button"
            onClick={toggleMasterEnabled}
            disabled={saving}
            className={`relative inline-flex h-6 w-11 items-center rounded-full transition-colors cursor-pointer ${
              config.enabled ? 'bg-sky-600' : 'bg-slate-300'
            }`}
            aria-label={isVi ? 'Bật/tắt lịch ngắt mạng' : 'Toggle network schedule'}
          >
            <span
              className={`inline-block h-4 w-4 transform rounded-full bg-white transition-transform ${
                config.enabled ? 'translate-x-6' : 'translate-x-1'
              }`}
            />
          </button>
          <span className="text-xs font-semibold text-slate-700 min-w-[44px]">
            {config.enabled ? (isVi ? 'Đang bật' : 'Enabled') : isVi ? 'Đang tắt' : 'Disabled'}
          </span>
        </div>
      </div>

      <div className="p-6 space-y-6">
        {/* WFP Verification Mismatch Warning */}
        {wfpMismatch && (
          <div className="flex items-start gap-2.5 p-3.5 rounded-xl bg-rose-50 border border-rose-200 text-xs text-rose-800">
            <AlertTriangle className="w-4 h-4 text-rose-600 shrink-0 mt-0.5" />
            <div>
              <span className="font-bold">
                {isVi
                  ? 'Cảnh báo: Bộ lọc WFP chưa được kích hoạt! '
                  : 'Warning: WFP Kill-Switch is not armed! '}
              </span>
              {isVi
                ? 'Lịch đang yêu cầu ngắt mạng nhưng dịch vụ nền chưa cài đặt được filter WFP (kiểm tra quyền LocalSystem của FamShield Service).'
                : 'Schedule requires blocking, but the Windows Service could not arm WFP filters.'}
            </div>
          </div>
        )}

        {/* Temporary Override Controls */}
        {config.enabled && (isCurrentlyBlocked || overrideActive) && (
          <div className="flex flex-wrap items-center justify-between gap-3 p-3.5 rounded-xl bg-amber-50/80 border border-amber-200/80">
            <div className="flex items-center gap-2 text-xs text-amber-900">
              <Timer className="w-4 h-4 text-amber-600 shrink-0" />
              <span className="font-semibold">
                {overrideActive
                  ? isVi
                    ? `Đang mở mạng tạm thời đến ${overrideUntilStr}`
                    : `Temporary override active until ${overrideUntilStr}`
                  : isVi
                    ? 'Cần dùng mạng gấp? Mở mạng tạm thời:'
                    : 'Need urgent access? Temporarily allow network:'}
              </span>
            </div>
            <div className="flex flex-wrap items-center gap-1.5">
              {[15, 30, 60].map((mins) => (
                <button
                  key={mins}
                  type="button"
                  disabled={saving}
                  onClick={() => handleOverride(mins)}
                  className="px-2.5 py-1 rounded-lg bg-white border border-amber-300 hover:bg-amber-100 text-amber-900 text-xs font-semibold transition cursor-pointer"
                >
                  +{mins} {isVi ? 'phút' : 'min'}
                </button>
              ))}
              {overrideActive && (
                <button
                  type="button"
                  disabled={saving}
                  onClick={() => handleOverride(0)}
                  className="px-2.5 py-1 rounded-lg bg-rose-600 hover:bg-rose-700 text-white text-xs font-semibold transition cursor-pointer"
                >
                  {isVi ? 'Hủy mở tạm' : 'Cancel Override'}
                </button>
              )}
            </div>
          </div>
        )}

        {/* Today Only Override ("Chỉ hôm nay thôi") */}
        <div className="flex flex-wrap items-center justify-between gap-3 p-3.5 rounded-xl bg-sky-50/80 border border-sky-200 text-xs text-sky-900">
          <div>
            <div className="font-semibold flex items-center gap-1.5">
              <Clock className="w-4 h-4 text-sky-600 shrink-0" />
              <span>
                {isVi
                  ? 'Chỉ hôm nay thôi (Tự đặt lại sau 00:00)'
                  : 'Today Only Override (Auto-resets at midnight)'}
              </span>
            </div>
            {activeTodayOverride && (
              <div className="text-[11px] text-sky-700 mt-0.5">
                {isVi ? 'Đang áp dụng: ' : 'Active today: '}
                {activeTodayOverride.extra_quota_minutes > 0 &&
                  `+${activeTodayOverride.extra_quota_minutes}p ${isVi ? 'hạn mức' : 'quota'} • `}
                {activeTodayOverride.bedtime_extension_minutes > 0 &&
                  `+${activeTodayOverride.bedtime_extension_minutes}p ${isVi ? 'nới giờ ngủ' : 'bedtime'} • `}
                {activeTodayOverride.disable_bedtime_today &&
                  (isVi ? 'Miễn lịch ngắt mạng hôm nay' : 'Bedtime disabled today')}
              </div>
            )}
          </div>
          <div className="flex flex-wrap items-center gap-1.5">
            <button
              type="button"
              disabled={saving}
              onClick={() =>
                handleTodayOverride({
                  extra_quota_minutes: (activeTodayOverride?.extra_quota_minutes ?? 0) + 30,
                  bedtime_extension_minutes: activeTodayOverride?.bedtime_extension_minutes ?? 0,
                  disable_bedtime_today: activeTodayOverride?.disable_bedtime_today ?? false,
                })
              }
              className="px-2.5 py-1 rounded-lg bg-white border border-sky-300 hover:bg-sky-100 text-sky-900 text-xs font-semibold transition cursor-pointer"
            >
              +30p {isVi ? 'hạn mức' : 'quota'}
            </button>
            <button
              type="button"
              disabled={saving}
              onClick={() =>
                handleTodayOverride({
                  extra_quota_minutes: activeTodayOverride?.extra_quota_minutes ?? 0,
                  bedtime_extension_minutes:
                    (activeTodayOverride?.bedtime_extension_minutes ?? 0) + 30,
                  disable_bedtime_today: activeTodayOverride?.disable_bedtime_today ?? false,
                })
              }
              className="px-2.5 py-1 rounded-lg bg-white border border-sky-300 hover:bg-sky-100 text-sky-900 text-xs font-semibold transition cursor-pointer"
            >
              +30p {isVi ? 'giờ ngủ' : 'bedtime'}
            </button>
            <button
              type="button"
              disabled={saving}
              onClick={() =>
                handleTodayOverride({
                  extra_quota_minutes: activeTodayOverride?.extra_quota_minutes ?? 0,
                  bedtime_extension_minutes: activeTodayOverride?.bedtime_extension_minutes ?? 0,
                  disable_bedtime_today: !(activeTodayOverride?.disable_bedtime_today ?? false),
                })
              }
              className={`px-2.5 py-1 rounded-lg border text-xs font-semibold transition cursor-pointer ${
                activeTodayOverride?.disable_bedtime_today
                  ? 'bg-sky-600 border-sky-600 text-white'
                  : 'bg-white border-sky-300 hover:bg-sky-100 text-sky-900'
              }`}
            >
              {isVi ? 'Miễn giờ ngủ hôm nay' : 'No bedtime today'}
            </button>
            {activeTodayOverride && (
              <button
                type="button"
                disabled={saving}
                onClick={() => handleTodayOverride({ reset: true })}
                className="px-2.5 py-1 rounded-lg bg-rose-600 hover:bg-rose-700 text-white text-xs font-semibold transition cursor-pointer"
              >
                {isVi ? 'Đặt lại' : 'Reset'}
              </button>
            )}
          </div>
        </div>

        {/* 2 Mode Selector */}
        <div>
          <label className="block text-xs font-bold text-slate-700 uppercase tracking-wider mb-2.5">
            {isVi ? '1. Chọn Chế Độ Hoạt Động' : '1. Select Schedule Mode'}
          </label>
          <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
            {/* Mode 1: Block only in windows */}
            <button
              type="button"
              onClick={() => selectMode('block_only_in_windows')}
              className={`p-4 rounded-xl border text-left transition-all cursor-pointer ${
                config.mode === 'block_only_in_windows'
                  ? 'border-sky-500 bg-sky-50/70 ring-2 ring-sky-100'
                  : 'border-slate-200 hover:border-slate-300 bg-white'
              }`}
            >
              <div className="flex items-center justify-between gap-2">
                <div className="flex items-center gap-2">
                  <ShieldCheck
                    className={`w-4 h-4 ${
                      config.mode === 'block_only_in_windows' ? 'text-sky-600' : 'text-slate-400'
                    }`}
                  />
                  <span className="text-xs font-bold text-slate-900">
                    {isVi
                      ? 'Mở hết, chỉ ngắt tại khung giờ chỉ định'
                      : 'Allow All, Block Only in Time Slots'}
                  </span>
                </div>
                {config.mode === 'block_only_in_windows' && (
                  <Check className="w-4 h-4 text-sky-600 shrink-0" />
                )}
              </div>
              <p className="text-[11px] text-slate-500 mt-1.5 leading-relaxed">
                {isVi
                  ? 'Bình thường máy tính có mạng. Khi rơi vào khung giờ đã thêm bên dưới, mạng sẽ tự động bị ngắt.'
                  : 'Internet is allowed by default, and automatically disconnected during the listed time slots.'}
              </p>
            </button>

            {/* Mode 2: Allow only in windows */}
            <button
              type="button"
              onClick={() => selectMode('allow_only_in_windows')}
              className={`p-4 rounded-xl border text-left transition-all cursor-pointer ${
                config.mode === 'allow_only_in_windows'
                  ? 'border-rose-500 bg-rose-50/60 ring-2 ring-rose-100'
                  : 'border-slate-200 hover:border-slate-300 bg-white'
              }`}
            >
              <div className="flex items-center justify-between gap-2">
                <div className="flex items-center gap-2">
                  <ShieldAlert
                    className={`w-4 h-4 ${
                      config.mode === 'allow_only_in_windows' ? 'text-rose-600' : 'text-slate-400'
                    }`}
                  />
                  <span className="text-xs font-bold text-slate-900">
                    {isVi
                      ? 'Luôn tắt mạng, chỉ mở tại khung giờ chỉ định'
                      : 'Always Block, Allow Only in Time Slots'}
                  </span>
                </div>
                {config.mode === 'allow_only_in_windows' && (
                  <Check className="w-4 h-4 text-rose-600 shrink-0" />
                )}
              </div>
              <p className="text-[11px] text-slate-500 mt-1.5 leading-relaxed">
                {isVi
                  ? 'Mạng bị ngắt 24/7 và CHỈ được mở trong các khung giờ cho phép bên dưới (chế độ nghiêm ngặt).'
                  : 'Internet is blocked 24/7 and ONLY permitted during the listed time slots (strict mode).'}
              </p>
            </button>
          </div>

          {/* Kill-switch options: Block DNS, Allow LAN, Bypass Cloud/NATS */}
          <div className="grid grid-cols-1 sm:grid-cols-3 gap-2.5 mt-3">
            <label className="flex items-center gap-2.5 p-3 rounded-xl border border-slate-200 bg-slate-50/60 cursor-pointer hover:bg-slate-50">
              <input
                type="checkbox"
                checked={config.block_dns ?? true}
                onChange={(e) => {
                  setConfig({ ...config, block_dns: e.target.checked });
                  setDirty(true);
                }}
                className="w-4 h-4 accent-sky-600 rounded"
              />
              <div>
                <div className="text-xs font-bold text-slate-800">
                  {isVi ? 'Ngắt luôn DNS' : 'Block DNS too'}
                </div>
                <div className="text-[11px] text-slate-500">
                  {isVi ? 'Từ chối phân giải tên miền' : 'Refuse DNS & cache'}
                </div>
              </div>
            </label>

            <label className="flex items-center gap-2.5 p-3 rounded-xl border border-slate-200 bg-slate-50/60 cursor-pointer hover:bg-slate-50">
              <input
                type="checkbox"
                checked={config.allow_lan ?? true}
                onChange={(e) => {
                  setConfig({ ...config, allow_lan: e.target.checked });
                  setDirty(true);
                }}
                className="w-4 h-4 accent-sky-600 rounded"
              />
              <div>
                <div className="text-xs font-bold text-slate-800">
                  {isVi ? 'Giữ mạng nội bộ (LAN)' : 'Keep Local LAN'}
                </div>
                <div className="text-[11px] text-slate-500">
                  {isVi ? 'Giữ máy in, NAS, DHCP' : 'Printers, NAS, DHCP'}
                </div>
              </div>
            </label>

            <label className="flex items-center gap-2.5 p-3 rounded-xl border border-slate-200 bg-slate-50/60 cursor-pointer hover:bg-slate-50">
              <input
                type="checkbox"
                checked={config.bypass_cloud ?? true}
                onChange={(e) => {
                  setConfig({ ...config, bypass_cloud: e.target.checked });
                  setDirty(true);
                }}
                className="w-4 h-4 accent-sky-600 rounded"
              />
              <div>
                <div className="text-xs font-bold text-slate-800">
                  {isVi ? 'Bypass Cloud / NATS' : 'Bypass Cloud / NATS'}
                </div>
                <div className="text-[11px] text-slate-500">
                  {isVi ? 'Giữ điều khiển từ xa' : 'Allow remote unlock'}
                </div>
              </div>
            </label>
          </div>

          {config.enabled &&
            config.mode === 'allow_only_in_windows' &&
            config.windows.filter((w) => w.enabled).length === 0 && (
              <div className="mt-2.5 px-3 py-2 rounded-lg bg-amber-50 border border-amber-200 text-xs text-amber-800">
                {isVi
                  ? '⚠️ Bạn đang chọn chế độ "Luôn tắt mạng" nhưng chưa có khung giờ mở nào đang bật. Mạng sẽ bị ngắt toàn bộ thời gian.'
                  : '⚠️ "Always Block" mode has no active allow windows. Internet will remain blocked 24/7.'}
              </div>
            )}
        </div>

        {/* Weekly Windows List */}
        <div>
          <div className="flex flex-wrap items-center justify-between gap-2 mb-2.5">
            <label className="text-xs font-bold text-slate-700 uppercase tracking-wider">
              {isVi ? '2. Khung Giờ Theo Tuần' : '2. Weekly Time Slots'} ({config.windows.length})
            </label>
            <div className="flex flex-wrap items-center gap-1.5">
              <button
                type="button"
                onClick={() =>
                  applyPreset(
                    isVi ? 'Giờ ngủ đêm' : 'Bedtime',
                    '22:00',
                    '06:00',
                    ['mon', 'tue', 'wed', 'thu', 'fri', 'sat', 'sun']
                  )
                }
                className="text-[11px] px-2.5 py-1 rounded-lg bg-slate-100 hover:bg-slate-200 text-slate-700 font-medium transition cursor-pointer"
              >
                + {isVi ? 'Ngủ đêm (22:00-06:00)' : 'Bedtime (22:00-06:00)'}
              </button>
              <button
                type="button"
                onClick={() =>
                  applyPreset(
                    isVi ? 'Giờ học tối' : 'Study Evening',
                    '19:00',
                    '21:00',
                    WEEKDAYS
                  )
                }
                className="text-[11px] px-2.5 py-1 rounded-lg bg-slate-100 hover:bg-slate-200 text-slate-700 font-medium transition cursor-pointer"
              >
                + {isVi ? 'Giờ học (19:00-21:00 T2-T6)' : 'Study (19:00-21:00 Mon-Fri)'}
              </button>
            </div>
          </div>

          {config.windows.length === 0 ? (
            <div className="rounded-xl border border-dashed border-slate-200 p-6 text-center text-xs text-slate-500">
              {isVi
                ? 'Chưa có khung giờ nào. Thêm khung giờ mới bên dưới hoặc chọn mẫu nhanh.'
                : 'No time slots yet. Add a new time slot below or pick a quick preset.'}
            </div>
          ) : (
            <div className="space-y-2">
              {config.windows.map((win) => {
                const isOvernight = win.start > win.end;
                return (
                  <div
                    key={win.id}
                    className={`flex flex-wrap items-center justify-between gap-3 p-3.5 rounded-xl border transition ${
                      win.enabled
                        ? 'border-slate-200 bg-white'
                        : 'border-slate-100 bg-slate-50/70 opacity-60'
                    }`}
                  >
                    <div className="flex items-center gap-3 min-w-0">
                      <input
                        type="checkbox"
                        checked={win.enabled}
                        onChange={() => toggleWindowEnabled(win.id)}
                        className="w-4 h-4 accent-sky-600 rounded cursor-pointer"
                      />
                      <div className="min-w-0">
                        <div className="flex items-center gap-2 flex-wrap">
                          <span className="inline-flex items-center gap-1 text-sm font-bold text-slate-900 font-mono">
                            <Clock className="w-3.5 h-3.5 text-sky-600" />
                            {win.start} – {win.end}
                          </span>
                          {isOvernight && (
                            <span className="text-[10px] font-semibold px-1.5 py-0.5 rounded bg-indigo-50 text-indigo-700">
                              {isVi ? 'Qua đêm' : 'Overnight'}
                            </span>
                          )}
                          {win.label && (
                            <span className="text-xs font-semibold text-slate-700 truncate">
                              • {win.label}
                            </span>
                          )}
                        </div>
                        <div className="flex flex-wrap gap-1 mt-1.5">
                          {ALL_DAYS.map((d) => {
                            const active = win.days.includes(d.id);
                            return (
                              <span
                                key={d.id}
                                className={`text-[10px] font-bold px-1.5 py-0.5 rounded ${
                                  active
                                    ? 'bg-sky-100 text-sky-800'
                                    : 'bg-slate-100 text-slate-400'
                                }`}
                              >
                                {isVi ? d.vi : d.en}
                              </span>
                            );
                          })}
                        </div>
                      </div>
                    </div>

                    <button
                      type="button"
                      onClick={() => removeWindow(win.id)}
                      className="p-2 rounded-lg text-slate-400 hover:text-rose-600 hover:bg-rose-50 transition cursor-pointer"
                      title={isVi ? 'Xóa khung giờ' : 'Remove time slot'}
                    >
                      <Trash2 className="w-4 h-4" />
                    </button>
                  </div>
                );
              })}
            </div>
          )}
        </div>

        {/* Add New Window Form */}
        <div className="rounded-xl bg-slate-50 border border-slate-200/80 p-4 space-y-3">
          <div className="text-xs font-bold text-slate-800">
            {isVi ? '+ Thêm Khung Giờ Mới' : '+ Add New Time Slot'}
          </div>
          <div className="grid grid-cols-1 sm:grid-cols-3 gap-3">
            <div>
              <label className="block text-[11px] font-semibold text-slate-600 mb-1">
                {isVi ? 'Tên gợi nhớ (tuỳ chọn)' : 'Label (optional)'}
              </label>
              <input
                type="text"
                value={newLabel}
                onChange={(e) => setNewLabel(e.target.value)}
                placeholder={isVi ? 'VD: Giờ học bài, Ngủ đêm...' : 'e.g., Study, Bedtime...'}
                className="w-full px-3 py-2 text-xs rounded-lg border border-slate-200 bg-white focus:outline-none focus:ring-2 focus:ring-sky-500/20 focus:border-sky-500"
              />
            </div>
            <div>
              <label className="block text-[11px] font-semibold text-slate-600 mb-1">
                {isVi ? 'Từ giờ' : 'Start time'}
              </label>
              <input
                type="time"
                value={newStart}
                onChange={(e) => setNewStart(e.target.value)}
                className="w-full px-3 py-2 text-xs rounded-lg border border-slate-200 bg-white focus:outline-none focus:ring-2 focus:ring-sky-500/20 focus:border-sky-500"
              />
            </div>
            <div>
              <label className="block text-[11px] font-semibold text-slate-600 mb-1">
                {isVi ? 'Đến giờ' : 'End time'}
              </label>
              <input
                type="time"
                value={newEnd}
                onChange={(e) => setNewEnd(e.target.value)}
                className="w-full px-3 py-2 text-xs rounded-lg border border-slate-200 bg-white focus:outline-none focus:ring-2 focus:ring-sky-500/20 focus:border-sky-500"
              />
            </div>
          </div>

          <div className="flex flex-wrap items-center justify-between gap-3 pt-1">
            <div className="flex flex-wrap items-center gap-1.5">
              {ALL_DAYS.map((d) => {
                const selected = newDays.includes(d.id);
                return (
                  <button
                    key={d.id}
                    type="button"
                    onClick={() => toggleNewDay(d.id)}
                    className={`px-2.5 py-1.5 rounded-lg text-xs font-bold transition cursor-pointer ${
                      selected
                        ? 'bg-sky-600 text-white shadow-2xs'
                        : 'bg-white border border-slate-200 text-slate-600 hover:bg-slate-100'
                    }`}
                  >
                    {isVi ? d.vi : d.en}
                  </button>
                );
              })}
              <span className="mx-1 text-slate-300">|</span>
              <button
                type="button"
                onClick={() => setNewDays(ALL_DAYS.map((d) => d.id))}
                className="text-[11px] font-semibold text-sky-700 hover:underline cursor-pointer"
              >
                {isVi ? 'Cả tuần' : 'All'}
              </button>
              <button
                type="button"
                onClick={() => setNewDays(WEEKDAYS)}
                className="text-[11px] font-semibold text-sky-700 hover:underline cursor-pointer ml-1"
              >
                {isVi ? 'T2-T6' : 'Mon-Fri'}
              </button>
              <button
                type="button"
                onClick={() => setNewDays(WEEKEND)}
                className="text-[11px] font-semibold text-sky-700 hover:underline cursor-pointer ml-1"
              >
                {isVi ? 'T7-CN' : 'Weekend'}
              </button>
            </div>

            <button
              type="button"
              onClick={handleAddWindow}
              className="inline-flex items-center gap-1.5 px-3.5 py-2 rounded-lg bg-slate-800 hover:bg-slate-900 text-white text-xs font-semibold transition cursor-pointer"
            >
              <Plus className="w-3.5 h-3.5" />
              {isVi ? 'Thêm khung giờ' : 'Add Time Slot'}
            </button>
          </div>
        </div>

        {/* Footer Save & Info */}
        <div className="flex flex-wrap items-center justify-between gap-3 pt-2 border-t border-slate-100">
          <p className="text-[11px] text-slate-500">
            {isVi
              ? 'Lưu ý: Giao diện quản trị cục bộ (localhost) luôn được giữ kết nối ngay cả khi đang ngắt mạng.'
              : 'Note: Local admin UI (localhost) remains accessible even while Internet is blocked.'}
          </p>
          <button
            type="button"
            onClick={() => handleSave()}
            disabled={saving}
            className={`inline-flex items-center gap-2 px-5 py-2.5 rounded-xl text-xs font-bold text-white shadow-xs transition cursor-pointer ${
              dirty
                ? 'bg-sky-600 hover:bg-sky-700 ring-2 ring-sky-200'
                : 'bg-sky-600 hover:bg-sky-700'
            } disabled:opacity-50`}
          >
            <Check className="w-4 h-4" />
            {saving
              ? isVi
                ? 'Đang lưu...'
                : 'Saving...'
              : isVi
                ? 'Lưu & Áp Dụng Lịch'
                : 'Save & Apply Schedule'}
          </button>
        </div>
      </div>
    </div>
  );
};
