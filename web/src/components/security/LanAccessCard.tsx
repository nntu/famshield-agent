import type React from 'react';
import { useEffect, useState } from 'react';
import { Copy, Globe, RefreshCw, ShieldAlert, Wifi } from 'lucide-react';
import { api, type LanAccessStatus } from '../../api';
import type { Language } from '../../types';

interface LanAccessCardProps {
  lang: Language;
  onShowToast: (msg: string, type?: 'success' | 'error' | 'info') => void;
}

export const LanAccessCard: React.FC<LanAccessCardProps> = ({ lang, onShowToast }) => {
  const isVi = lang === 'vi';
  const [status, setStatus] = useState<LanAccessStatus | null>(null);
  const [loading, setLoading] = useState(true);
  const [saving, setSaving] = useState(false);
  const [switchingPrivate, setSwitchingPrivate] = useState(false);
  const [restartNeeded, setRestartNeeded] = useState(false);

  const loadStatus = async () => {
    try {
      const data = await api.getLanAccess();
      setStatus(data);
    } catch {
      // ignore
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    loadStatus();
  }, []);

  const handleToggle = async (nextValue: boolean) => {
    setSaving(true);
    try {
      const res = await api.setLanAccess(nextValue);
      setStatus((prev) => (prev ? { ...prev, allow_lan: res.allow_lan } : prev));
      setRestartNeeded(res.restart_required);
      onShowToast(
        isVi
          ? nextValue
            ? 'Đã bật truy cập Web Admin qua mạng nội bộ (LAN). Cần khởi động lại dịch vụ để áp dụng.'
            : 'Đã tắt truy cập Web Admin qua mạng nội bộ (LAN). Cần khởi động lại dịch vụ để áp dụng.'
          : nextValue
            ? 'LAN Web Admin access enabled. Restart service to apply.'
            : 'LAN Web Admin access disabled. Restart service to apply.',
        'success'
      );
    } catch (err: any) {
      onShowToast(err?.message || (isVi ? 'Lỗi cập nhật cấu hình LAN' : 'Failed to update LAN config'), 'error');
    } finally {
      setSaving(false);
    }
  };

  const handleSetPrivate = async () => {
    setSwitchingPrivate(true);
    try {
      const res = await api.setNetworkPrivate();
      setStatus((prev) => (prev ? { ...prev, public_profiles: res.public_profiles } : prev));
      onShowToast(
        isVi ? 'Đã chuyển kết nối mạng sang chế độ Private!' : 'Switched network profile to Private!',
        'success'
      );
    } catch (err: any) {
      onShowToast(err?.message || (isVi ? 'Không thể chuyển mạng sang Private' : 'Failed to switch network'), 'error');
    } finally {
      setSwitchingPrivate(false);
    }
  };

  const handleRestartService = async () => {
    try {
      await api.restartService();
      setRestartNeeded(false);
      onShowToast(
        isVi ? 'Đang khởi động lại dịch vụ FamShield...' : 'Restarting FamShield service...',
        'info'
      );
      setTimeout(loadStatus, 3500);
    } catch (err: any) {
      onShowToast(err?.message || (isVi ? 'Không thể khởi động lại dịch vụ' : 'Restart failed'), 'error');
    }
  };

  const handleCopy = async (url: string) => {
    try {
      await navigator.clipboard.writeText(url);
      onShowToast(isVi ? `Đã sao chép: ${url}` : `Copied: ${url}`, 'success');
    } catch {
      onShowToast(url, 'info');
    }
  };

  return (
    <div className="bg-slate-900/60 border border-slate-800 rounded-2xl p-6 shadow-xl">
      <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-4 mb-4">
        <div className="flex items-center gap-3">
          <div className="w-10 h-10 rounded-xl bg-sky-500/10 border border-sky-500/20 flex items-center justify-center text-sky-400">
            <Wifi className="w-5 h-5" />
          </div>
          <div>
            <h3 className="text-lg font-semibold text-white">
              {isVi ? 'Truy cập Web Quản lý qua Mạng Nội bộ (LAN)' : 'LAN Web Admin Access'}
            </h3>
            <p className="text-xs text-slate-400">
              {isVi
                ? 'Cho phép mở trang quản lý từ điện thoại hoặc máy tính khác trong cùng mạng Wi-Fi/LAN.'
                : 'Allow opening this Web Admin dashboard from other devices on the same local network.'}
            </p>
          </div>
        </div>

        <label className="inline-flex items-center gap-3 cursor-pointer select-none">
          <span className="text-xs font-medium text-slate-300">
            {status?.allow_lan
              ? isVi
                ? 'Đang bật (0.0.0.0)'
                : 'Enabled (0.0.0.0)'
              : isVi
                ? 'Chỉ máy này (127.0.0.1)'
                : 'Localhost only (127.0.0.1)'}
          </span>
          <input
            type="checkbox"
            className="sr-only peer"
            disabled={loading || saving}
            checked={Boolean(status?.allow_lan)}
            onChange={(e) => handleToggle(e.target.checked)}
          />
          <div className="w-11 h-6 bg-slate-700 peer-focus:outline-none rounded-full peer peer-checked:after:translate-x-full after:content-[''] after:absolute after:top-[2px] after:left-[2px] after:bg-white after:rounded-full after:h-5 after:w-5 after:transition-all relative peer-checked:bg-sky-500" />
        </label>
      </div>

      {restartNeeded && (
        <div className="mb-4 p-3 rounded-xl bg-amber-500/10 border border-amber-500/30 flex items-center justify-between gap-3">
          <span className="text-xs text-amber-200">
            {isVi
              ? 'Cấu hình bind IP đã thay đổi. Cần khởi động lại dịch vụ FamShield để có hiệu lực.'
              : 'Bind address changed. Restart FamShield service to take effect.'}
          </span>
          <button
            type="button"
            onClick={handleRestartService}
            className="px-3 py-1.5 rounded-lg bg-amber-500 hover:bg-amber-400 text-slate-950 font-semibold text-xs flex items-center gap-1.5 shrink-0 cursor-pointer"
          >
            <RefreshCw className="w-3.5 h-3.5" />
            {isVi ? 'Khởi động lại ngay' : 'Restart now'}
          </button>
        </div>
      )}

      {status?.public_profiles && status.public_profiles.length > 0 && status.allow_lan && (
        <div className="mb-4 p-3 rounded-xl bg-rose-500/10 border border-rose-500/30 flex flex-col sm:flex-row sm:items-center justify-between gap-3">
          <div className="flex items-start gap-2.5 text-xs text-rose-200">
            <ShieldAlert className="w-4 h-4 text-rose-400 shrink-0 mt-0.5" />
            <span>
              {isVi
                ? `Mạng Windows (${status.public_profiles.join(', ')}) đang ở chế độ Public nên Firewall sẽ chặn máy khác truy cập.`
                : `Windows network (${status.public_profiles.join(', ')}) is set to Public, so Firewall blocks LAN access.`}
            </span>
          </div>
          <button
            type="button"
            disabled={switchingPrivate}
            onClick={handleSetPrivate}
            className="px-3 py-1.5 rounded-lg bg-rose-500 hover:bg-rose-400 text-white font-semibold text-xs shrink-0 cursor-pointer disabled:opacity-50"
          >
            {switchingPrivate
              ? isVi
                ? 'Đang chuyển...'
                : 'Switching...'
              : isVi
                ? 'Chuyển sang mạng Private'
                : 'Switch to Private'}
          </button>
        </div>
      )}

      {status?.allow_lan && (
        <div className="space-y-3">
          <div className="text-xs font-medium text-slate-300 flex items-center gap-2">
            <Globe className="w-4 h-4 text-sky-400" />
            <span>
              {isVi
                ? `Địa chỉ truy cập từ máy khác trong mạng nội bộ (Cổng ${status.active_port}):`
                : `LAN access URLs (Port ${status.active_port}):`}
            </span>
          </div>
          {status.lan_urls.length > 0 ? (
            <div className="grid grid-cols-1 sm:grid-cols-2 gap-2">
              {status.lan_urls.map((url) => (
                <div
                  key={url}
                  className="flex items-center justify-between gap-2 px-3 py-2 rounded-xl bg-slate-950/70 border border-slate-800 font-mono text-xs text-sky-300"
                >
                  <span className="truncate">{url}</span>
                  <button
                    type="button"
                    onClick={() => handleCopy(url)}
                    className="p-1.5 rounded-lg hover:bg-slate-800 text-slate-400 hover:text-white cursor-pointer"
                    title={isVi ? 'Sao chép' : 'Copy'}
                  >
                    <Copy className="w-3.5 h-3.5" />
                  </button>
                </div>
              ))}
            </div>
          ) : (
            <p className="text-xs text-slate-400">
              {isVi ? 'Chưa phát hiện địa chỉ IPv4 LAN đang hoạt động.' : 'No active LAN IPv4 address detected.'}
            </p>
          )}
          <p className="text-[11px] text-slate-400 leading-relaxed">
            {isVi
              ? 'Lưu ý: Khi đang bật Hẹn giờ ngắt mạng (chặn DNS), hãy truy cập trực tiếp bằng địa chỉ IP ở trên thay vì tên máy. Khuyến nghị bật Xác thực 2 lớp (TOTP) khi mở truy cập LAN.'
              : 'Note: While Network Schedule (DNS block) is active, use the direct IP URL above instead of hostname. Enabling 2FA TOTP is recommended for LAN access.'}
          </p>
        </div>
      )}
    </div>
  );
};
