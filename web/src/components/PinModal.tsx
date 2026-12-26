import { ArrowLeft, Check, Copy, KeyRound, Mail, RefreshCw, ShieldAlert, ShieldCheck } from 'lucide-react';
import type React from 'react';
import { useEffect, useRef, useState } from 'react';
import { api, type RecoveryChallengeResponse } from '../api';
import { translations } from '../i18n';
import type { Language } from '../types';

interface PinModalProps {
  isOpen: boolean;
  lang: Language;
  onSuccess: () => void;
  appVersion?: string;
}

export const PinModal: React.FC<PinModalProps> = ({ isOpen, lang, onSuccess, appVersion }) => {
  const t = translations[lang];
  const isVi = lang === 'vi';

  // Step: 'pin' | 'totp' | 'totp_only' | 'recovery'
  const [step, setStep] = useState<'pin' | 'totp' | 'totp_only' | 'recovery'>('pin');
  const [tempAuthToken, setTempAuthToken] = useState<string>('');
  const [totpOnlyMode, setTotpOnlyMode] = useState<boolean>(false);

  // PIN State
  const [pin, setPin] = useState<string[]>(['', '', '', '', '', '']);

  // TOTP State
  const [otpCode, setOtpCode] = useState<string>('');

  // Recovery State (Khóa 1 -> Khóa 2)
  const [challenge, setChallenge] = useState<RecoveryChallengeResponse | null>(null);
  const [responseCode, setResponseCode] = useState<string>('');
  const [recoveryNewPin, setRecoveryNewPin] = useState<string>('');
  const [copiedChallenge, setCopiedChallenge] = useState<boolean>(false);
  const [successMsg, setSuccessMsg] = useState<string>('');

  const [error, setError] = useState<string>('');
  const [isSubmitting, setIsSubmitting] = useState<boolean>(false);
  const [isShaking, setIsShaking] = useState<boolean>(false);
  const dialogRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!isOpen) {
      setStep('pin');
      setTotpOnlyMode(false);
      setPin(['', '', '', '', '', '']);
      setOtpCode('');
      setResponseCode('');
      setRecoveryNewPin('');
      setSuccessMsg('');
      setError('');
      return;
    }

    let cancelled = false;
    api.getAuthMode().then((mode) => {
      if (!cancelled && mode.totp_enabled && mode.totp_only_on_pc) {
        setTotpOnlyMode(true);
        setStep('totp_only');
      }
    });

    const handleKeyDown = (e: KeyboardEvent) => {
      if (step === 'pin') {
        if (e.key >= '0' && e.key <= '9') {
          handlePressDigit(e.key);
        } else if (e.key === 'Backspace') {
          handleBackspace();
        } else if (e.key === 'Escape' || e.key.toLowerCase() === 'c') {
          handleClear();
        }
      } else if (step === 'totp' || step === 'totp_only') {
        if (e.key === 'Enter') {
          if (otpCode.trim().length >= 6) {
            submitTotp(otpCode.trim());
          }
        }
      }
    };

    window.addEventListener('keydown', handleKeyDown);
    return () => {
      cancelled = true;
      window.removeEventListener('keydown', handleKeyDown);
    };
  }, [isOpen, pin, step, otpCode]);

  useEffect(() => {
    if (!isOpen) return;

    const previouslyFocused = document.activeElement as HTMLElement | null;
    const dialog = dialogRef.current;
    const focusableSelector =
      'button:not([disabled]), input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])';
    const focusFirst = () => dialog?.querySelector<HTMLElement>(focusableSelector)?.focus();
    const frame = window.requestAnimationFrame(focusFirst);

    const trapFocus = (event: KeyboardEvent) => {
      if (event.key !== 'Tab' || !dialog) return;
      const focusable = Array.from(dialog.querySelectorAll<HTMLElement>(focusableSelector));
      if (focusable.length === 0) return;
      const first = focusable[0];
      const last = focusable[focusable.length - 1];

      if (event.shiftKey && document.activeElement === first) {
        event.preventDefault();
        last.focus();
      } else if (!event.shiftKey && document.activeElement === last) {
        event.preventDefault();
        first.focus();
      }
    };

    document.addEventListener('keydown', trapFocus);
    return () => {
      window.cancelAnimationFrame(frame);
      document.removeEventListener('keydown', trapFocus);
      previouslyFocused?.focus();
    };
  }, [isOpen, step]);

  if (!isOpen) return null;

  const handlePressDigit = (digit: string) => {
    const nextPin = [...pin];
    const emptyIndex = nextPin.indexOf('');
    if (emptyIndex !== -1) {
      nextPin[emptyIndex] = digit;
      setPin(nextPin);
      setError('');
      if (emptyIndex === 5) {
        submitPin(nextPin.join(''));
      }
    }
  };

  const handleBackspace = () => {
    const nextPin = [...pin];
    for (let i = 5; i >= 0; i--) {
      if (nextPin[i] !== '') {
        nextPin[i] = '';
        setPin(nextPin);
        setError('');
        break;
      }
    }
  };

  const handleClear = () => {
    setPin(['', '', '', '', '', '']);
    setError('');
  };

  const submitPin = async (fullPin: string) => {
    setIsSubmitting(true);
    setError('');

    try {
      const res = await api.login(fullPin);
      if (res.requires_totp && res.temp_auth_token) {
        setTempAuthToken(res.temp_auth_token);
        setStep('totp');
        setOtpCode('');
      } else if (res.success) {
        onSuccess();
      } else {
        triggerShake(res.error || t.modal_pin_error);
      }
    } catch (e: unknown) {
      const msg = e instanceof Error ? e.message : String(e);
      triggerShake(msg || t.modal_pin_error);
    } finally {
      setIsSubmitting(false);
    }
  };

  const submitTotp = async (code: string) => {
    if (!code.trim()) return;
    if (step === 'totp' && !tempAuthToken) return;
    setIsSubmitting(true);
    setError('');

    try {
      const res =
        step === 'totp_only'
          ? await api.loginTotpOnly(code.trim())
          : await api.loginTotp(tempAuthToken, code.trim());
      if (res.success) {
        onSuccess();
      } else {
        triggerShake(
          res.error || (isVi ? 'Mã xác thực không hợp lệ' : 'Invalid verification code')
        );
      }
    } catch (e: unknown) {
      const msg = e instanceof Error ? e.message : String(e);
      triggerShake(msg || (isVi ? 'Lỗi xác thực 2FA' : '2FA authentication error'));
    } finally {
      setIsSubmitting(false);
    }
  };

  const triggerShake = (errMsg: string) => {
    setError(errMsg);
    setIsShaking(true);
    if (step === 'pin') {
      setPin(['', '', '', '', '', '']);
    }
    setTimeout(() => setIsShaking(false), 500);
  };

  const openRecoveryMode = async (regenerate = false) => {
    setStep('recovery');
    setError('');
    setSuccessMsg('');
    try {
      const info = await api.getRecoveryChallenge(regenerate);
      setChallenge(info);
    } catch (e: unknown) {
      setError(e instanceof Error ? e.message : 'Không thể tạo Khóa 1');
    }
  };

  const handleCopyChallenge = async () => {
    if (!challenge?.challenge_code) return;
    try {
      await navigator.clipboard.writeText(challenge.challenge_code);
      setCopiedChallenge(true);
      setTimeout(() => setCopiedChallenge(false), 2000);
    } catch {}
  };

  const submitRecoveryReset = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!responseCode.trim() || !recoveryNewPin.trim()) return;
    setIsSubmitting(true);
    setError('');
    try {
      const res = await api.resetPinWithRecovery(responseCode.trim(), recoveryNewPin.trim());
      if (res.success) {
        setSuccessMsg(
          isVi
            ? 'Đã đặt lại Master PIN mới thành công! Vui lòng đăng nhập.'
            : 'Master PIN reset successfully! Please log in.'
        );
        setResponseCode('');
        setRecoveryNewPin('');
        setPin(['', '', '', '', '', '']);
        setStep('pin');
      } else {
        triggerShake(res.error || (isVi ? 'Khóa 2 không chính xác' : 'Invalid response key'));
      }
    } finally {
      setIsSubmitting(false);
    }
  };

  return (
    <div className="fixed inset-0 bg-slate-900/40 backdrop-blur-xs flex items-center justify-center z-50 p-4 animate-in fade-in duration-200">
      <div
        ref={dialogRef}
        role="dialog"
        aria-modal="true"
        aria-labelledby="pin-modal-title"
        aria-describedby="pin-modal-description"
        className={`bg-white border border-slate-200 rounded-3xl p-8 sm:p-9 w-full max-w-md text-center shadow-2xl transition-transform duration-100 ${
          isShaking ? '-translate-x-2' : ''
        }`}
      >
        {step === 'pin' ? (
          <>
            {/* PIN Icon */}
            <div className="w-16 h-16 rounded-full bg-sky-50 border border-sky-100 flex items-center justify-center mx-auto mb-4 text-sky-600 shadow-inner">
              <KeyRound size={28} />
            </div>

            <h2 id="pin-modal-title" className="text-xl font-bold text-slate-900 mb-1">
              {t.modal_pin_title}
            </h2>
            <p id="pin-modal-description" className="text-sm text-slate-500 mb-6 font-medium">
              {t.modal_pin_sub}
            </p>

            {/* 6 PIN Slots */}
            <div
              className="flex justify-center gap-2.5 mb-6"
              role="status"
              aria-label={
                isVi
                  ? `Đã nhập ${pin.filter(Boolean).length} trên 6 chữ số`
                  : `${pin.filter(Boolean).length} of 6 digits entered`
              }
            >
              {pin.map((digit, idx) => (
                <div
                  key={`pin-slot-${idx}`}
                  className={`w-11 h-13 rounded-xl flex items-center justify-center text-2xl font-bold transition-all ${
                    digit
                      ? 'bg-sky-50 border-2 border-sky-500 text-sky-600 shadow-xs'
                      : 'bg-slate-50 border-2 border-slate-200 text-slate-400'
                  }`}
                >
                  {digit ? '•' : ''}
                </div>
              ))}
            </div>

            {/* Error / success alert */}
            <div className="min-h-[24px] mb-4">
              {successMsg && (
                <div className="flex items-center justify-center gap-1.5 text-emerald-700 text-xs font-semibold">
                  <ShieldCheck size={15} />
                  <span>{successMsg}</span>
                </div>
              )}
              {error && (
                <div
                  role="alert"
                  className="flex items-center justify-center gap-1.5 text-rose-700 text-xs font-semibold"
                >
                  <ShieldAlert size={15} />
                  <span>{error}</span>
                </div>
              )}
              {isSubmitting && (
                <div className="text-sky-600 text-xs font-semibold">{t.modal_pin_verifying}</div>
              )}
            </div>

            {/* Keypad */}
            <div className="grid grid-cols-3 gap-2.5 max-w-[300px] mx-auto">
              {['1', '2', '3', '4', '5', '6', '7', '8', '9'].map((n) => (
                <button
                  key={n}
                  type="button"
                  aria-label={isVi ? `Số ${n}` : `Digit ${n}`}
                  onClick={() => handlePressDigit(n)}
                  disabled={isSubmitting}
                  className="bg-slate-100 hover:bg-slate-200 text-slate-800 border border-slate-200/80 text-xl font-semibold py-3 rounded-xl cursor-pointer active:scale-95 transition-all shadow-2xs"
                >
                  {n}
                </button>
              ))}
              <button
                type="button"
                aria-label={isVi ? 'Xóa toàn bộ mã PIN' : 'Clear PIN'}
                onClick={handleClear}
                disabled={isSubmitting}
                className="bg-slate-100 hover:bg-slate-200 text-slate-500 border border-slate-200/80 text-base font-semibold py-3 rounded-xl cursor-pointer active:scale-95 transition-all"
              >
                C
              </button>
              <button
                type="button"
                aria-label={isVi ? 'Số 0' : 'Digit 0'}
                onClick={() => handlePressDigit('0')}
                disabled={isSubmitting}
                className="bg-slate-100 hover:bg-slate-200 text-slate-800 border border-slate-200/80 text-xl font-semibold py-3 rounded-xl cursor-pointer active:scale-95 transition-all shadow-2xs"
              >
                0
              </button>
              <button
                type="button"
                aria-label={isVi ? 'Xóa chữ số cuối' : 'Delete last digit'}
                onClick={handleBackspace}
                disabled={isSubmitting}
                className="bg-slate-100 hover:bg-slate-200 text-slate-500 border border-slate-200/80 text-lg font-semibold py-3 rounded-xl cursor-pointer active:scale-95 transition-all"
              >
                ⌫
              </button>
            </div>

            <div className="mt-4">
              <button
                type="button"
                onClick={() => openRecoveryMode(false)}
                className="text-xs font-semibold text-sky-600 hover:text-sky-800 hover:underline cursor-pointer"
              >
                {isVi ? 'Quên Master PIN? Yêu cầu mở khóa từ Admin' : 'Forgot Master PIN? Request Admin Unlock'}
              </button>
            </div>
          </>
        ) : step === 'recovery' ? (
          /* Step 3: Challenge-Response Recovery (Khóa 1 -> Khóa 2) */
          <div className="text-left">
            <div className="flex items-center gap-3 mb-3">
              <div className="w-11 h-11 rounded-full bg-amber-50 border border-amber-200 flex items-center justify-center text-amber-600 shrink-0">
                <KeyRound size={22} />
              </div>
              <div>
                <h2 id="pin-modal-title" className="text-lg font-bold text-slate-900">
                  {isVi ? 'Khôi phục Master PIN' : 'Recover Master PIN'}
                </h2>
                <p id="pin-modal-description" className="text-xs text-slate-500">
                  {isVi
                    ? 'Gửi Khóa 1 cho Admin để nhận Khóa 2 (không giới hạn thời gian).'
                    : 'Send Key 1 to Admin to receive Key 2 (no expiration).'}
                </p>
              </div>
            </div>

            <div className="bg-slate-50 border border-slate-200 rounded-xl p-3 mb-3">
              <div className="flex items-center justify-between text-[11px] font-semibold text-slate-500 mb-1">
                <span>{isVi ? 'KHÓA 1 (CHALLENGE)' : 'KEY 1 (CHALLENGE)'}</span>
                <button
                  type="button"
                  onClick={() => openRecoveryMode(true)}
                  className="inline-flex items-center gap-1 text-sky-600 hover:text-sky-800 cursor-pointer"
                >
                  <RefreshCw size={12} />
                  {isVi ? 'Tạo mã mới' : 'New code'}
                </button>
              </div>
              <div className="flex items-center gap-2">
                <code className="flex-1 font-mono text-sm font-bold text-slate-900 bg-white border border-slate-200 rounded-lg px-2.5 py-2 select-all break-all">
                  {challenge?.challenge_code || '...'}
                </code>
                <button
                  type="button"
                  onClick={handleCopyChallenge}
                  aria-label="Copy Key 1"
                  className="p-2 rounded-lg bg-white border border-slate-200 hover:bg-slate-100 text-slate-700 cursor-pointer"
                >
                  {copiedChallenge ? <Check size={16} className="text-emerald-600" /> : <Copy size={16} />}
                </button>
              </div>
            </div>

            <div className="bg-sky-50 border border-sky-200/80 rounded-xl p-2.5 mb-3 text-xs text-sky-900 flex items-start gap-2">
              <Mail size={15} className="text-sky-600 shrink-0 mt-0.5" />
              <div>
                {isVi ? 'Hỗ trợ mở khóa (Standalone / Admin): ' : 'Unlock support: '}
                <a
                  href="mailto:ngoctuct@gmail.com"
                  className="font-semibold underline text-sky-700"
                >
                  ngoctuct@gmail.com
                </a>
                {challenge?.mode === 'OnlineManaged' && (
                  <div className="text-[11px] text-sky-700 mt-0.5">
                    {isVi
                      ? 'Thiết bị Cloud: Admin có thể nhập Khóa 1 trên Web Server để tạo Khóa 2.'
                      : 'Cloud device: Admin can generate Key 2 from the Cloud Web Admin.'}
                  </div>
                )}
              </div>
            </div>

            <form onSubmit={submitRecoveryReset} className="space-y-2.5">
              <div>
                <label htmlFor="recovery-response" className="block text-xs font-semibold text-slate-700 mb-1">
                  {isVi ? 'Khóa 2 (từ Admin / Server)' : 'Key 2 (from Admin / Server)'}
                </label>
                <input
                  id="recovery-response"
                  type="text"
                  value={responseCode}
                  onChange={(e) => {
                    setResponseCode(e.target.value);
                    setError('');
                  }}
                  placeholder="XXXX-XXXX-XXXX"
                  className="w-full bg-slate-50 border border-slate-300 rounded-xl px-3 py-2 text-sm font-mono font-bold tracking-wider uppercase text-slate-900 outline-none focus:border-sky-500"
                />
              </div>
              <div>
                <label htmlFor="recovery-new-pin" className="block text-xs font-semibold text-slate-700 mb-1">
                  {isVi ? 'Master PIN mới (6 chữ số)' : 'New Master PIN (6 digits)'}
                </label>
                <input
                  id="recovery-new-pin"
                  type="password"
                  inputMode="numeric"
                  maxLength={6}
                  value={recoveryNewPin}
                  onChange={(e) => {
                    setRecoveryNewPin(e.target.value.replace(/\D/g, '').slice(0, 6));
                    setError('');
                  }}
                  placeholder="••••••"
                  className="w-full bg-slate-50 border border-slate-300 rounded-xl px-3 py-2 text-sm font-bold tracking-widest text-slate-900 outline-none focus:border-sky-500"
                />
              </div>

              {error && (
                <div role="alert" className="flex items-center gap-1.5 text-rose-700 text-xs font-semibold">
                  <ShieldAlert size={14} />
                  <span>{error}</span>
                </div>
              )}

              <div className="flex gap-2 pt-1">
                <button
                  type="button"
                  onClick={() => {
                    setStep('pin');
                    setError('');
                  }}
                  className="flex-1 inline-flex items-center justify-center gap-1.5 bg-slate-100 hover:bg-slate-200 border border-slate-200 rounded-xl p-2.5 text-slate-700 text-xs font-semibold cursor-pointer"
                >
                  <ArrowLeft size={14} />
                  {isVi ? 'Quay lại' : 'Back'}
                </button>
                <button
                  type="submit"
                  disabled={isSubmitting || !responseCode.trim() || !recoveryNewPin.trim()}
                  className="flex-2 bg-sky-600 hover:bg-sky-700 disabled:bg-sky-300 rounded-xl p-2.5 text-white text-xs font-semibold cursor-pointer disabled:cursor-not-allowed"
                >
                  {isVi ? 'Xác nhận & Đặt lại PIN' : 'Verify & Reset PIN'}
                </button>
              </div>
            </form>
          </div>
        ) : (
          /* Step 2: TOTP / Backup Code */
          <div>
            <div className="w-16 h-16 rounded-full bg-emerald-50 border border-emerald-100 flex items-center justify-center mx-auto mb-4 text-emerald-600 shadow-inner">
              <ShieldCheck size={32} />
            </div>

            <h2 id="pin-modal-title" className="text-xl font-bold text-slate-900 mb-1">
              {step === 'totp_only'
                ? isVi
                  ? 'Chỉ Dùng Mã 1 Lần (TOTP)'
                  : 'One-Time Code Only (TOTP)'
                : isVi
                  ? 'Xác Thực 2 Lớp (2FA)'
                  : 'Two-Factor Authentication'}
            </h2>
            <p
              id="pin-modal-description"
              className="text-sm text-slate-500 mb-6 font-medium leading-relaxed"
            >
              {step === 'totp_only'
                ? isVi
                  ? 'PIN tĩnh trên máy con đã tắt. Nhập mã OTP 6 số từ ứng dụng Authenticator hoặc mã dự phòng để mở khóa.'
                  : 'Static PIN on PC is disabled. Enter the 6-digit TOTP code or an emergency backup code.'
                : isVi
                  ? 'Nhập mã 6 chữ số từ ứng dụng Authenticator hoặc một mã dự phòng khẩn cấp.'
                  : 'Enter the 6-digit code from your Authenticator app or an emergency backup code.'}
            </p>

            <form
              onSubmit={(e) => {
                e.preventDefault();
                submitTotp(otpCode);
              }}
            >
              <div className="mb-5">
                <label htmlFor="totp-code" className="sr-only">
                  {isVi ? 'Mã xác thực hoặc mã dự phòng' : 'Verification or backup code'}
                </label>
                <input
                  id="totp-code"
                  type="text"
                  autoFocus
                  value={otpCode}
                  onChange={(e) => {
                    setOtpCode(e.target.value);
                    setError('');
                  }}
                  placeholder={isVi ? 'Nhập mã 6 số hoặc ABCD-1234' : 'Enter 6-digit or ABCD-1234'}
                  className="w-full bg-slate-50 border-2 border-sky-400 rounded-xl px-4 py-3.5 text-xl font-bold text-center tracking-widest text-sky-700 outline-none focus:ring-2 focus:ring-sky-200 shadow-inner"
                />
              </div>

              {/* Error display */}
              <div className="min-h-[24px] mb-4">
                {error && (
                  <div
                    role="alert"
                    className="flex items-center justify-center gap-1.5 text-rose-700 text-xs font-semibold"
                  >
                    <ShieldAlert size={15} />
                    <span>{error}</span>
                  </div>
                )}
                {isSubmitting && (
                  <div className="text-sky-600 text-xs font-semibold">
                    {isVi ? 'Đang xác thực...' : 'Verifying...'}
                  </div>
                )}
              </div>

              <div className="flex gap-2.5">
                {!totpOnlyMode && (
                  <button
                    type="button"
                    onClick={() => {
                      setStep('pin');
                      setPin(['', '', '', '', '', '']);
                      setError('');
                    }}
                    className="flex-1 inline-flex items-center justify-center gap-1.5 bg-slate-100 hover:bg-slate-200 border border-slate-200 rounded-xl p-3 text-slate-700 text-sm font-semibold cursor-pointer transition-colors"
                  >
                    <ArrowLeft size={16} />
                    {isVi ? 'Quay lại PIN' : 'Back to PIN'}
                  </button>
                )}
                <button
                  type="submit"
                  disabled={isSubmitting || !otpCode.trim()}
                  className="flex-2 bg-sky-600 hover:bg-sky-700 disabled:bg-sky-300 rounded-xl p-3 text-white text-sm font-semibold cursor-pointer disabled:cursor-not-allowed transition-colors shadow-xs"
                >
                  {isVi ? 'Xác Nhận Đăng Nhập' : 'Verify & Login'}
                </button>
              </div>
            </form>
          </div>
        )}

        {/* Footer version indicator */}
        <div className="mt-5 pt-3 border-t border-slate-100 flex flex-col gap-1.5 text-2xs text-slate-400 font-medium">
          <div className="flex items-center justify-between">
            <span>FamShield Windows Agent</span>
            <span className="font-mono text-slate-500 bg-slate-100 px-2 py-0.5 rounded border border-slate-200/60 font-semibold">
              v{appVersion || '1.0.6'}
            </span>
          </div>
          <div className="flex items-center justify-between text-[10px] text-slate-500 pt-1 border-t border-slate-50">
            <span>
              {isVi ? 'Tác giả:' : 'Author:'} <strong className="text-slate-700">Nguyễn Ngọc Tú</strong>
            </span>
            <div className="flex items-center gap-1.5">
              <a
                href="https://github.com/nntu/famshield-agent"
                target="_blank"
                rel="noopener noreferrer"
                className="text-sky-600 hover:text-sky-800 hover:underline font-mono"
              >
                GitHub
              </a>
              <span>•</span>
              <span className="text-emerald-700 font-semibold">MIT License</span>
            </div>
          </div>
        </div>
      </div>
    </div>
  );
};
