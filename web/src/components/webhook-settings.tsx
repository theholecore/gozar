import { useQuery, useQueryClient } from "@tanstack/react-query";
import { BellRing, Plus, RefreshCw, RotateCcw, Save, Send, Trash2, Webhook } from "lucide-react";
import { useEffect, useState } from "react";
import { toast } from "sonner";
import { Badge, Button, Card, InlineAlert, Input } from "@/components/ui/primitives";
import { Switch } from "@/components/ui/switch";
import {
  webhooksApi,
  type AdvancedNotificationSettings,
  type NotificationEntityRoutes,
  type WebhookEndpointConfig,
  type WebhookSettings,
} from "@/lib/api";
import { useI18n } from "@/lib/i18n";

function parseNumberList(raw: string): number[] {
  return raw
    .split(",")
    .map((s) => Number(s.trim()))
    .filter((n) => Number.isFinite(n) && n > 0)
    .map((n) => Math.floor(n));
}

function parseOptionalTopic(raw: string): number | null {
  const t = raw.trim();
  if (!t) return null;
  const n = Number(t);
  return Number.isFinite(n) ? Math.floor(n) : null;
}

const ENTITY_KEYS: (keyof NotificationEntityRoutes)[] = [
  "user",
  "admin",
  "node",
  "core",
  "group",
  "host",
  "api_key",
];

export function StructuredWebhookPanel() {
  const { locale } = useI18n();
  const fa = locale === "fa";
  const queryClient = useQueryClient();

  const whQuery = useQuery({
    queryKey: ["webhook-settings"],
    queryFn: webhooksApi.getSettings,
  });

  const outboxQuery = useQuery({
    queryKey: ["webhook-outbox"],
    queryFn: () => webhooksApi.listOutbox(30),
    refetchInterval: 15_000,
  });

  const advQuery = useQuery({
    queryKey: ["advanced-notifications"],
    queryFn: webhooksApi.getAdvancedNotifications,
  });

  const [enable, setEnable] = useState(false);
  const [endpoints, setEndpoints] = useState<WebhookEndpointConfig[]>([]);
  const [daysLeftStr, setDaysLeftStr] = useState("1, 3");
  const [usagePctStr, setUsagePctStr] = useState("80, 90");
  const [timeoutSecs, setTimeoutSecs] = useState("10");
  const [maxRetries, setMaxRetries] = useState("3");
  const [proxyUrl, setProxyUrl] = useState("");
  const [savingWh, setSavingWh] = useState(false);
  const [testingWh, setTestingWh] = useState(false);
  const [whError, setWhError] = useState<string | null>(null);

  const [adv, setAdv] = useState<AdvancedNotificationSettings | null>(null);
  const [adminPctStr, setAdminPctStr] = useState("80, 90");
  const [savingAdv, setSavingAdv] = useState(false);
  const [advError, setAdvError] = useState<string | null>(null);

  useEffect(() => {
    const d = whQuery.data;
    if (!d) return;
    setEnable(d.enable);
    setEndpoints(d.webhooks);
    setDaysLeftStr(d.days_left.join(", "));
    setUsagePctStr(d.usage_percent.join(", "));
    setTimeoutSecs(String(d.timeout_secs));
    setMaxRetries(String(d.max_retries));
    setProxyUrl(d.proxy_url);
  }, [whQuery.data]);

  useEffect(() => {
    const d = advQuery.data;
    if (!d) return;
    setAdv(d);
    setAdminPctStr(d.events.admin_usage_warning_percentages.join(", "));
  }, [advQuery.data]);

  const handleSaveWh = async () => {
    setWhError(null);
    setSavingWh(true);
    try {
      const payload: WebhookSettings = {
        enable,
        webhooks: endpoints.filter((e) => e.url.trim().length > 0),
        days_left: parseNumberList(daysLeftStr),
        usage_percent: parseNumberList(usagePctStr),
        timeout_secs: Math.max(2, Number(timeoutSecs) || 10),
        max_retries: Math.max(1, Number(maxRetries) || 3),
        proxy_url: proxyUrl.trim(),
      };
      await webhooksApi.updateSettings(payload);
      await queryClient.invalidateQueries({ queryKey: ["webhook-settings"] });
      toast.success(fa ? "تنظیمات وبهوک HMAC ذخیره شد." : "HMAC webhook settings saved.");
    } catch (err) {
      setWhError(err instanceof Error ? err.message : "Failed to save webhook settings");
    } finally {
      setSavingWh(false);
    }
  };

  const handleTestWh = async () => {
    setWhError(null);
    setTestingWh(true);
    try {
      await webhooksApi.test();
      await queryClient.invalidateQueries({ queryKey: ["webhook-outbox"] });
      toast.success(fa ? "رویداد تست وبهوک ارسال شد." : "Signed test webhook dispatched.");
    } catch (err) {
      setWhError(err instanceof Error ? err.message : "Webhook test failed");
    } finally {
      setTestingWh(false);
    }
  };

  const handleSaveAdv = async () => {
    if (!adv) return;
    setAdvError(null);
    setSavingAdv(true);
    try {
      const payload: AdvancedNotificationSettings = {
        ...adv,
        events: {
          ...adv.events,
          admin_usage_warning_percentages: parseNumberList(adminPctStr),
        },
      };
      await webhooksApi.updateAdvancedNotifications(payload);
      await queryClient.invalidateQueries({ queryKey: ["advanced-notifications"] });
      toast.success(fa ? "مسیریابی پیشرفته اعلان‌ها ذخیره شد." : "Advanced notification routing saved.");
    } catch (err) {
      setAdvError(err instanceof Error ? err.message : "Failed to save routing settings");
    } finally {
      setSavingAdv(false);
    }
  };

  return (
    <div className="space-y-4">
      <Card className="p-5 space-y-4">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="flex items-center gap-2 text-sm font-medium">
            <Webhook className="h-4 w-4 text-[#007BB5]" strokeWidth={1.75} />
            {fa ? "وبهوک ساختاریافته (HMAC-SHA256، صف پایدار و هشدار آستانه)" : "Structured Webhooks (HMAC-SHA256, Outbox & Thresholds)"}
          </div>
          <div className="flex items-center gap-2">
            <label className="inline-flex items-center gap-2 text-xs text-[#FDFDFD]/85">
              <Switch checked={enable} onCheckedChange={setEnable} />
              <span>{fa ? "فعال" : "Enabled"}</span>
            </label>
            <Button type="button" size="sm" variant="secondary" disabled={testingWh} onClick={() => void handleTestWh()}>
              <Send className="h-3.5 w-3.5" />
              {fa ? "تست وبهوک" : "Test"}
            </Button>
            <Button type="button" size="sm" disabled={savingWh} onClick={() => void handleSaveWh()}>
              <Save className="h-3.5 w-3.5" />
              {fa ? "ذخیره وبهوک" : "Save Webhooks"}
            </Button>
          </div>
        </div>

        <InlineAlert message={whError ?? whQuery.error?.message ?? null} />

        <div className="space-y-2">
          <div className="flex items-center justify-between">
            <span className="text-xs text-[#FDFDFD]/75">{fa ? "مقصدهای وبهوک (URL + Secret)" : "Webhook Endpoints (URL + HMAC Secret)"}</span>
            <Button
              type="button"
              size="sm"
              variant="secondary"
              onClick={() => setEndpoints((prev) => [...prev, { url: "", secret: "" }])}
            >
              <Plus className="h-3.5 w-3.5" />
              {fa ? "افزودن مقصد" : "Add Endpoint"}
            </Button>
          </div>
          {endpoints.map((ep, idx) => (
            <div key={idx} className="grid grid-cols-1 sm:grid-cols-12 gap-2 items-center">
              <div className="sm:col-span-6">
                <Input
                  dir="ltr"
                  value={ep.url}
                  onChange={(e) =>
                    setEndpoints((prev) =>
                      prev.map((row, i) => (i === idx ? { ...row, url: e.target.value } : row)),
                    )
                  }
                  placeholder="https://bot.example.com/webhooks/didvan"
                  className="font-mono text-xs"
                />
              </div>
              <div className="sm:col-span-5">
                <Input
                  dir="ltr"
                  type="password"
                  value={ep.secret}
                  onChange={(e) =>
                    setEndpoints((prev) =>
                      prev.map((row, i) => (i === idx ? { ...row, secret: e.target.value } : row)),
                    )
                  }
                  placeholder="HMAC Secret"
                  className="font-mono text-xs"
                />
              </div>
              <div className="sm:col-span-1 flex justify-end">
                <Button
                  type="button"
                  size="icon"
                  variant="ghost"
                  onClick={() => setEndpoints((prev) => prev.filter((_, i) => i !== idx))}
                >
                  <Trash2 className="h-4 w-4 text-[#F08700]" />
                </Button>
              </div>
            </div>
          ))}
        </div>

        <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-5 gap-3">
          <div className="space-y-1">
            <label className="text-xs text-[#FDFDFD]/75">{fa ? "آستانه درصد مصرف" : "Usage % Thresholds"}</label>
            <Input dir="ltr" value={usagePctStr} onChange={(e) => setUsagePctStr(e.target.value)} placeholder="80, 90" className="font-mono text-xs" />
          </div>
          <div className="space-y-1">
            <label className="text-xs text-[#FDFDFD]/75">{fa ? "آستانه روز مانده" : "Days Left Thresholds"}</label>
            <Input dir="ltr" value={daysLeftStr} onChange={(e) => setDaysLeftStr(e.target.value)} placeholder="1, 3" className="font-mono text-xs" />
          </div>
          <div className="space-y-1">
            <label className="text-xs text-[#FDFDFD]/75">{fa ? "تایم‌اوت (ثانیه)" : "Timeout (s)"}</label>
            <Input dir="ltr" type="number" min={2} max={60} value={timeoutSecs} onChange={(e) => setTimeoutSecs(e.target.value)} className="font-mono text-xs" />
          </div>
          <div className="space-y-1">
            <label className="text-xs text-[#FDFDFD]/75">{fa ? "تلاش مجدد" : "Max Retries"}</label>
            <Input dir="ltr" type="number" min={1} max={10} value={maxRetries} onChange={(e) => setMaxRetries(e.target.value)} className="font-mono text-xs" />
          </div>
          <div className="space-y-1">
            <label className="text-xs text-[#FDFDFD]/75">{fa ? "پروکسی (HTTP/SOCKS5)" : "Proxy URL"}</label>
            <Input dir="ltr" value={proxyUrl} onChange={(e) => setProxyUrl(e.target.value)} placeholder="http://127.0.0.1:8080" className="font-mono text-xs" />
          </div>
        </div>

        <div className="space-y-2 border-t border-[#6E6E6E]/20 pt-3">
          <div className="flex items-center justify-between">
            <span className="text-xs font-medium text-[#FDFDFD]/80">
              {fa ? "صف ارسال وبهوک (Outbox)" : "Webhook Delivery Outbox"} ({outboxQuery.data?.length ?? 0})
            </span>
            <Button type="button" size="icon" variant="ghost" onClick={() => void outboxQuery.refetch()}>
              <RefreshCw className={`h-3.5 w-3.5 ${outboxQuery.isFetching ? "animate-spin" : ""}`} />
            </Button>
          </div>
          {!(outboxQuery.data?.length) ? (
            <div className="rounded-lg bg-[#161616] border border-[#6E6E6E]/20 px-3 py-2.5 text-xs text-[#6E6E6E]">
              {fa ? "هنوز رویداد وبهوکی در صف ثبت نشده است." : "No webhook deliveries recorded yet."}
            </div>
          ) : (
            <div className="max-h-52 overflow-y-auto space-y-1.5">
              {outboxQuery.data.map((item) => (
                <div
                  key={item.id}
                  className="flex flex-wrap items-center justify-between gap-2 rounded-lg bg-[#161616] border border-[#6E6E6E]/20 px-3 py-2 text-xs"
                >
                  <div className="flex flex-wrap items-center gap-2 min-w-0">
                    <Badge tone={item.status === "delivered" ? "blue" : item.status === "failed" ? "orange" : "grey"}>
                      {item.status}
                    </Badge>
                    <span dir="ltr" className="font-mono text-[#FDFDFD]">{item.event}</span>
                    <span dir="ltr" className="font-mono text-[11px] text-[#6E6E6E] truncate max-w-xs">{item.target_url}</span>
                  </div>
                  <div className="flex items-center gap-2">
                    <span dir="ltr" className="font-mono text-[11px] text-[#6E6E6E]">
                      {item.attempts}/{item.max_attempts}
                    </span>
                    {item.last_error && (
                      <span dir="ltr" className="font-mono text-[11px] text-[#F08700] truncate max-w-[160px]">
                        {item.last_error}
                      </span>
                    )}
                    {item.status !== "delivered" && (
                      <Button
                        type="button"
                        size="icon"
                        variant="ghost"
                        onClick={async () => {
                          await webhooksApi.retryOutbox(item.id);
                          void outboxQuery.refetch();
                        }}
                      >
                        <RotateCcw className="h-3.5 w-3.5 text-[#007BB5]" />
                      </Button>
                    )}
                  </div>
                </div>
              ))}
            </div>
          )}
        </div>
      </Card>

      {adv && (
        <Card className="p-5 space-y-4">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="flex items-center gap-2 text-sm font-medium">
              <BellRing className="h-4 w-4 text-[#007BB5]" strokeWidth={1.75} />
              {fa ? "مسیریابی اعلان به تفکیک موجودیت و تاپیک تلگرام" : "Per-Entity Notification Routing & Telegram Topics"}
            </div>
            <Button type="button" size="sm" disabled={savingAdv} onClick={() => void handleSaveAdv()}>
              <Save className="h-3.5 w-3.5" />
              {fa ? "ذخیره مسیریابی" : "Save Routing"}
            </Button>
          </div>

          <InlineAlert message={advError ?? advQuery.error?.message ?? null} />

          <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-3">
            <label className="flex items-center justify-between rounded-lg bg-[#161616] border border-[#6E6E6E]/20 px-3 py-2 text-xs">
              <span>{fa ? "ارسال تلگرام" : "Telegram Alerts"}</span>
              <Switch checked={adv.notify_telegram} onCheckedChange={(v) => setAdv({ ...adv, notify_telegram: v })} />
            </label>
            <label className="flex items-center justify-between rounded-lg bg-[#161616] border border-[#6E6E6E]/20 px-3 py-2 text-xs">
              <span>{fa ? "ارسال دیسکورد" : "Discord Alerts"}</span>
              <Switch checked={adv.notify_discord} onCheckedChange={(v) => setAdv({ ...adv, notify_discord: v })} />
            </label>
            <Input
              dir="ltr"
              value={adv.proxy_url}
              onChange={(e) => setAdv({ ...adv, proxy_url: e.target.value })}
              placeholder={fa ? "پروکسی تلگرام/دیسکورد" : "Proxy URL (HTTP/SOCKS5)"}
              className="font-mono text-xs"
            />
            <Input
              dir="ltr"
              value={adminPctStr}
              onChange={(e) => setAdminPctStr(e.target.value)}
              placeholder={fa ? "هشدار سهمیه نماینده: 80, 90" : "Admin Quota %: 80, 90"}
              className="font-mono text-xs"
            />
          </div>

          <div className="grid grid-cols-1 sm:grid-cols-4 gap-3">
            <Input
              dir="ltr"
              type="password"
              value={adv.telegram_bot_token}
              onChange={(e) => setAdv({ ...adv, telegram_bot_token: e.target.value })}
              placeholder="Telegram Bot Token"
              className="font-mono text-xs"
            />
            <Input
              dir="ltr"
              value={adv.telegram_chat_id}
              onChange={(e) => setAdv({ ...adv, telegram_chat_id: e.target.value })}
              placeholder="Fallback Chat ID (-100...)"
              className="font-mono text-xs"
            />
            <Input
              dir="ltr"
              value={adv.telegram_topic_id === null ? "" : String(adv.telegram_topic_id)}
              onChange={(e) => setAdv({ ...adv, telegram_topic_id: parseOptionalTopic(e.target.value) })}
              placeholder="Fallback Topic ID"
              className="font-mono text-xs"
            />
            <Input
              dir="ltr"
              value={adv.discord_webhook_url}
              onChange={(e) => setAdv({ ...adv, discord_webhook_url: e.target.value })}
              placeholder="Fallback Discord Webhook"
              className="font-mono text-xs"
            />
          </div>

          <div className="grid grid-cols-1 md:grid-cols-2 gap-2.5">
            {ENTITY_KEYS.map((key) => {
              const row = adv.routes[key];
              return (
                <div
                  key={key}
                  className="rounded-lg bg-[#161616] border border-[#6E6E6E]/20 p-2.5 grid grid-cols-1 sm:grid-cols-12 gap-2 items-center"
                >
                  <span className="sm:col-span-2 text-xs font-mono text-[#FDFDFD]">{key}</span>
                  <div className="sm:col-span-4">
                    <Input
                      dir="ltr"
                      value={row.telegram_chat_id}
                      onChange={(e) =>
                        setAdv({
                          ...adv,
                          routes: { ...adv.routes, [key]: { ...row, telegram_chat_id: e.target.value } },
                        })
                      }
                      placeholder="Chat ID"
                      className="h-8 font-mono text-[11px]"
                    />
                  </div>
                  <div className="sm:col-span-2">
                    <Input
                      dir="ltr"
                      value={row.telegram_topic_id === null ? "" : String(row.telegram_topic_id)}
                      onChange={(e) =>
                        setAdv({
                          ...adv,
                          routes: {
                            ...adv.routes,
                            [key]: { ...row, telegram_topic_id: parseOptionalTopic(e.target.value) },
                          },
                        })
                      }
                      placeholder="Topic"
                      className="h-8 font-mono text-[11px]"
                    />
                  </div>
                  <div className="sm:col-span-4">
                    <Input
                      dir="ltr"
                      value={row.discord_webhook_url}
                      onChange={(e) =>
                        setAdv({
                          ...adv,
                          routes: { ...adv.routes, [key]: { ...row, discord_webhook_url: e.target.value } },
                        })
                      }
                      placeholder="Discord URL"
                      className="h-8 font-mono text-[11px]"
                    />
                  </div>
                </div>
              );
            })}
          </div>
        </Card>
      )}
    </div>
  );
}
