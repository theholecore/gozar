import { useQuery } from "@tanstack/react-query";
import { Send } from "lucide-react";
import { useEffect, useState } from "react";
import { toast } from "sonner";
import { Badge, Button, Card, Input } from "@/components/ui/primitives";
import { Switch } from "@/components/ui/switch";
import { opsParityApi } from "@/lib/api";
import { useI18n } from "@/lib/i18n";

export function TelegramMiniAppSettingsCard() {
  const { locale } = useI18n();
  const fa = locale === "fa";
  const query = useQuery({
    queryKey: ["telegram-miniapp-settings"],
    queryFn: opsParityApi.getTelegramMiniApp,
  });
  const [enabled, setEnabled] = useState(false);
  const [botUsername, setBotUsername] = useState("");
  const [botToken, setBotToken] = useState("");
  const [maxAge, setMaxAge] = useState("86400");
  const [saving, setSaving] = useState(false);

  useEffect(() => {
    if (!query.data) return;
    setEnabled(query.data.enabled);
    setBotUsername(query.data.bot_username);
    setMaxAge(String(query.data.max_auth_age_secs || 86400));
  }, [query.data]);

  const handleSave = async () => {
    if (saving) return;
    setSaving(true);
    try {
      await opsParityApi.updateTelegramMiniApp({
        enabled,
        bot_username: botUsername,
        bot_token: botToken.trim() || null,
        max_auth_age_secs: Number(maxAge) || 86400,
      });
      setBotToken("");
      void query.refetch();
      toast.success(
        fa ? "تنظیمات Telegram Mini App ذخیره شد" : "Telegram Mini App auth settings saved",
      );
    } catch (err) {
      toast.error(err instanceof Error ? err.message : "Failed to save settings");
    } finally {
      setSaving(false);
    }
  };

  return (
    <Card className="p-5 space-y-4 text-xs">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex items-center gap-2 text-sm font-medium text-[#FDFDFD]">
          <Send className="h-4 w-4 text-[#007BB5]" strokeWidth={1.75} />
          {fa ? "ورود با Telegram Mini App (WebAppData HMAC)" : "Telegram Mini App Authentication"}
        </div>
        <div className="flex items-center gap-2">
          {query.data?.has_bot_token && <Badge tone="blue">Bot Token Stored</Badge>}
          <Switch checked={enabled} onCheckedChange={setEnabled} />
        </div>
      </div>

      <p className="text-[#6E6E6E]">
        {fa
          ? "ادمین‌هایی که شناسه تلگرام خود را در صفحه امنیت ثبت کرده‌اند می‌توانند با امضای HMAC-SHA256 مستقیم از Telegram WebApp وارد شوند."
          : "Admins with a bound Telegram ID in Security can authenticate directly via Telegram WebApp HMAC-SHA256 initData."}
      </p>

      <div className="grid gap-3 sm:grid-cols-3">
        <label className="space-y-1">
          <span className="text-[#FDFDFD]/75">{fa ? "نام کاربری ربات" : "Bot Username"}</span>
          <Input
            dir="ltr"
            className="font-mono"
            value={botUsername}
            onChange={(e) => setBotUsername(e.target.value)}
            placeholder="didvan_admin_bot"
          />
        </label>
        <label className="space-y-1">
          <span className="text-[#FDFDFD]/75">{fa ? "توکن ربات تلگرام" : "Telegram Bot Token"}</span>
          <Input
            dir="ltr"
            type="password"
            className="font-mono"
            value={botToken}
            onChange={(e) => setBotToken(e.target.value)}
            placeholder={query.data?.has_bot_token ? "Stored (leave blank to keep)" : "123456:ABC..."}
          />
        </label>
        <label className="space-y-1">
          <span className="text-[#FDFDFD]/75">{fa ? "حداکثر عمر امضا (ثانیه)" : "Max Auth Age (secs)"}</span>
          <Input
            dir="ltr"
            type="number"
            min={60}
            className="font-mono"
            value={maxAge}
            onChange={(e) => setMaxAge(e.target.value)}
          />
        </label>
      </div>

      <div className="flex justify-end">
        <Button size="sm" variant="primary" disabled={saving} onClick={handleSave}>
          {saving
            ? fa
              ? "در حال ذخیره..."
              : "Saving..."
            : fa
              ? "ذخیره تنظیمات Mini App"
              : "Save Mini App Auth"}
        </Button>
      </div>
    </Card>
  );
}
