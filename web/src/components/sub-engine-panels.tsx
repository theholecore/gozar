import { useQuery } from "@tanstack/react-query";
import {
  Activity,
  FileCode2,
  ListFilter,
  Plus,
  ShieldCheck,
  SlidersHorizontal,
  Smartphone,
  Trash2,
} from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { useEffect, useState } from "react";
import { toast } from "sonner";
import { AppSelect } from "@/components/ui/select";
import { Switch } from "@/components/ui/switch";
import { Badge, Button, Card, InlineAlert, Input } from "@/components/ui/primitives";
import {
  subParityApi,
  type AdvancedSubSettings,
  type SubApplicationConfig,
  type SubFormatEnable,
} from "@/lib/api";
import { useI18n } from "@/lib/i18n";

const DEFAULT_ADV: AdvancedSubSettings = {
  url_prefix: "",
  announce_url: "",
  header_placement: "header",
  response_headers: {},
  rules: [],
  manual_sub_request: {
    raw: true,
    base64: true,
    xray: true,
    wireguard: true,
    singbox: true,
    clash: true,
    clash_meta: true,
    outline: true,
    zurvan: true,
  },
  applications: [],
  allow_browser_config: true,
  disable_sub_template: false,
  clients_limit: 10,
  custom_variables: [],
  hwid: {
    enabled: true,
    forced: false,
    require_hwid_for_manual_sub: false,
    fallback_limit: null,
    min_limit: null,
    max_limit: null,
  },
  auto_append_load: false,
  sort_by_load: false,
  node_load_capacity: 0,
};

const FORMAT_LABELS: Array<{ key: keyof SubFormatEnable; label: string }> = [
  { key: "xray", label: "Xray" },
  { key: "singbox", label: "Sing-Box" },
  { key: "clash", label: "Clash" },
  { key: "clash_meta", label: "Clash Meta" },
  { key: "base64", label: "Base64" },
  { key: "raw", label: "Raw" },
  { key: "zurvan", label: "Zurvan" },
  { key: "outline", label: "Outline" },
  { key: "wireguard", label: "WireGuard" },
];

const RULE_RESULTS = [
  { value: "base64", label: "Base64" },
  { value: "raw", label: "Raw" },
  { value: "clash", label: "Clash" },
  { value: "clash_meta", label: "Clash Meta" },
  { value: "singbox", label: "Sing-Box" },
  { value: "xray", label: "Xray" },
  { value: "zurvan", label: "Zurvan" },
  { value: "outline", label: "Outline" },
  { value: "wireguard", label: "WireGuard" },
  { value: "block", label: "Block (403)" },
];

const FULL_TEMPLATE_FORMATS = [
  { value: "singbox_subscription", label: "Sing-Box Subscription" },
  { value: "clash_subscription", label: "Clash Subscription" },
  { value: "xray_subscription", label: "Xray Subscription" },
  { value: "user_agent", label: "User-Agent Profile" },
  { value: "grpc_user_agent", label: "gRPC User-Agent" },
];

const CLIENT_HEADER_PRESETS: Array<{ label: string; key: string; value: string }> = [
  { label: "Happ: Hide Settings", key: "hide-settings", value: "1" },
  { label: "Happ: Always HWID", key: "subscription-always-hwid-enable", value: "1" },
  { label: "Happ: Expire Notice", key: "notification-subs-expire", value: "1" },
  { label: "Happ: Auto Update Open", key: "subscription-auto-update-open-enable", value: "1" },
  { label: "Happ: TCP Ping", key: "ping-type", value: "tcp" },
  { label: "Happ: Routing Enable", key: "routing-enable", value: "1" },
  {
    label: "Happ: Fallback URL",
    key: "fallback-url",
    value: "https://backup.example.com/sub/{SUB_TOKEN}",
  },
  { label: "Happ: New Domain", key: "new-domain", value: "sub2.example.com" },
  { label: "Hiddify: DNS", key: "dns", value: "1.1.1.1" },
  {
    label: "Filename Header",
    key: "content-disposition",
    value: 'attachment; filename="{USERNAME}.txt"',
  },
];

const BUILTIN_TOKEN_GROUPS: Array<{ titleEn: string; titleFa: string; tokens: string[] }> = [
  {
    titleEn: "Node Load & Telemetry",
    titleFa: "بار نود و منابع زنده",
    tokens: [
      "{LOAD}",
      "{LOAD_EMOJI}",
      "{LOAD_PERCENT}",
      "{LOAD_LEVEL}",
      "{NODE_FLAG}",
      "{NODE_NAME}",
      "{NODE_COUNTRY}",
      "{NODE_CPU}",
      "{NODE_RAM}",
      "{NODE_CONNS}",
      "{NODE_ONLINE}",
      "{NODE_BW}",
      "{NODE_UPTIME}",
    ],
  },
  {
    titleEn: "User, Quota & Jalali",
    titleFa: "کاربر، حجم و تاریخ شمسی",
    tokens: [
      "{USERNAME}",
      "{STATUS_TEXT}",
      "{STATUS_EMOJI}",
      "{DATA_USAGE}",
      "{DATA_LIMIT}",
      "{DATA_LEFT}",
      "{USAGE_PERCENTAGE}",
      "{USAGE_BAR}",
      "{JALALI_EXPIRE_DATE}",
      "{EXPIRE_DATE}",
      "{DAYS_LEFT}",
      "{TIME_LEFT}",
      "{ONLINE_IPS}",
      "{DEVICE_LIMIT}",
    ],
  },
  {
    titleEn: "Config, Routing & Brand",
    titleFa: "کانفیگ، لینک و برندینگ",
    tokens: [
      "{SUB_URL}",
      "{SUB_TOKEN}",
      "{ADMIN_USERNAME}",
      "{PROFILE_TITLE}",
      "{SUPPORT_URL}",
      "{PROTOCOL}",
      "{TRANSPORT}",
      "{SECURITY}",
      "{SNI}",
      "{PORT}",
      "{NOTE}",
    ],
  },
];

export function SubEnginePanels({ enabled }: { enabled: boolean }) {
  const { locale } = useI18n();
  const fa = locale === "fa";
  const [open, setOpen] = useState(false);
  const [saving, setSaving] = useState(false);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [draft, setDraft] = useState<AdvancedSubSettings>(DEFAULT_ADV);
  const [newRulePattern, setNewRulePattern] = useState("");
  const [newRuleResult, setNewRuleResult] = useState("block");
  const [newVarKey, setNewVarKey] = useState("");
  const [newVarVal, setNewVarVal] = useState("");
  const [newHeaderKey, setNewHeaderKey] = useState("");
  const [newHeaderVal, setNewHeaderVal] = useState("");
  const [newAppName, setNewAppName] = useState("");
  const [newAppImport, setNewAppImport] = useState("");
  const [newAppPlatform, setNewAppPlatform] = useState("ios");
  const [newAppHwid, setNewAppHwid] = useState(true);
  const [tplName, setTplName] = useState("");
  const [tplFormat, setTplFormat] = useState("singbox_subscription");
  const [tplBody, setTplBody] = useState("");
  const [tplDefault, setTplDefault] = useState(false);
  const [tplSaving, setTplSaving] = useState(false);

  const advQuery = useQuery({
    queryKey: ["advanced-sub-settings"],
    queryFn: subParityApi.getAdvancedSettings,
    enabled,
  });
  const fullTplQuery = useQuery({
    queryKey: ["full-client-templates"],
    queryFn: subParityApi.listFullTemplates,
    enabled,
  });

  useEffect(() => {
    if (advQuery.data) {
      setDraft({ ...DEFAULT_ADV, ...advQuery.data });
    }
  }, [advQuery.data]);

  const handleSave = async () => {
    if (saving) return;
    setSaving(true);
    setErrorMsg(null);
    try {
      const saved = await subParityApi.saveAdvancedSettings(draft);
      setDraft({ ...DEFAULT_ADV, ...saved });
      void advQuery.refetch();
      toast.success(
        fa
          ? "تنظیمات موتور پیشرفته اشتراک ذخیره شد"
          : "Advanced subscription engine settings saved",
      );
    } catch (err) {
      const msg = err instanceof Error ? err.message : "Failed to save settings";
      setErrorMsg(msg);
      toast.error(msg);
    } finally {
      setSaving(false);
    }
  };

  const addRule = () => {
    const pattern = newRulePattern.trim();
    if (!pattern) return;
    setDraft({
      ...draft,
      rules: [
        ...draft.rules,
        { pattern, target: newRuleResult, response_headers: {} },
      ],
    });
    setNewRulePattern("");
  };

  const addVar = () => {
    const key = newVarKey.trim().toUpperCase().replace(/[^A-Z0-9_]/g, "");
    if (!key) return;
    setDraft({
      ...draft,
      custom_variables: [
        ...draft.custom_variables.filter((v) => v.key !== key),
        { key, value: newVarVal },
      ],
    });
    setNewVarKey("");
    setNewVarVal("");
  };

  const addHeader = (rawKey?: string, rawVal?: string) => {
    const key = (rawKey ?? newHeaderKey)
      .trim()
      .toLowerCase()
      .replace(/[^a-z0-9_-]/g, "");
    const val = (rawVal ?? newHeaderVal).trim();
    if (!key || !val) return;
    setDraft({
      ...draft,
      response_headers: {
        ...draft.response_headers,
        [key]: val,
      },
    });
    if (!rawKey) {
      setNewHeaderKey("");
      setNewHeaderVal("");
    }
  };

  const removeHeader = (key: string) => {
    const next = { ...draft.response_headers };
    delete next[key];
    setDraft({ ...draft, response_headers: next });
  };

  const copyToken = (token: string) => {
    void navigator.clipboard?.writeText(token);
    toast.success(fa ? `کپی شد: ${token}` : `Copied ${token}`);
  };

  const addApp = () => {
    const name = newAppName.trim();
    const importUrl = newAppImport.trim();
    if (!name || !importUrl) return;
    const item: SubApplicationConfig = {
      name,
      icon_url: "",
      import_url: importUrl,
      description: {},
      recommended: true,
      show_when_hwid_enabled: newAppHwid,
      platform: newAppPlatform,
      download_links: [],
    };
    setDraft({
      ...draft,
      applications: [...draft.applications, item],
    });
    setNewAppName("");
    setNewAppImport("");
  };

  const saveFullTemplate = async () => {
    if (tplSaving || !tplName.trim() || !tplBody.trim()) return;
    setTplSaving(true);
    setErrorMsg(null);
    try {
      await subParityApi.upsertFullTemplate({
        name: tplName.trim(),
        template_type: tplFormat,
        content: tplBody,
        is_default: tplDefault,
      });
      setTplName("");
      setTplBody("");
      setTplDefault(false);
      void fullTplQuery.refetch();
      toast.success(
        fa ? "قالب کامل کلاینت ذخیره شد" : "Full client template saved",
      );
    } catch (err) {
      const msg = err instanceof Error ? err.message : "Failed to save template";
      setErrorMsg(msg);
      toast.error(msg);
    } finally {
      setTplSaving(false);
    }
  };

  if (!enabled) return null;

  const headerEntries = Object.entries(draft.response_headers);

  return (
    <Card className="p-4 space-y-3">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex items-center gap-2">
          <SlidersHorizontal className="h-4 w-4 text-[#007BB5]" strokeWidth={1.75} />
          <div>
            <div className="text-sm font-semibold text-[#FDFDFD]">
              {fa
                ? "موتور اشتراک پیشرفته، بار زنده نود، هدرهای Happ و قالب کامل"
                : "Subscription Engine, Live Node Load, Happ Headers & Full Templates"}
            </div>
            <div className="text-[11px] text-[#FDFDFD]/60">
              {fa
                ? "متغیرهای زنده منابع نود ({LOAD})، هدرهای مدیریتی کلاینت‌ها، قوانین User-Agent، HWID و متغیرهای تو‌در‌تو"
                : "Live node load remarks ({LOAD}), Happ/Hiddify management headers, User-Agent rules, HWID & nested custom variables"}
            </div>
          </div>
        </div>
        <Button size="sm" variant="secondary" onClick={() => setOpen((v) => !v)}>
          {open
            ? fa
              ? "بستن پنل"
              : "Hide Engine"
            : fa
              ? "پیکربندی موتور اشتراک"
              : "Configure Engine"}
        </Button>
      </div>

      <InlineAlert message={errorMsg} onDismiss={() => setErrorMsg(null)} />

      <AnimatePresence initial={false}>
        {open && (
          <motion.div
            initial={{ opacity: 0, height: 0 }}
            animate={{ opacity: 1, height: "auto" }}
            exit={{ opacity: 0, height: 0 }}
            className="overflow-hidden pt-3 border-t border-[#6E6E6E]/25 space-y-5 text-xs"
          >
            <div className="grid gap-4 lg:grid-cols-2">
              <div className="rounded-lg bg-[#161616] border border-[#6E6E6E]/25 p-3.5 space-y-3">
                <div className="flex items-center justify-between">
                  <span className="font-semibold text-[#FDFDFD]">
                    {fa ? "فرمت‌های مجاز درخواست دستی" : "Enabled Manual Subscription Formats"}
                  </span>
                  <Badge tone="grey">{FORMAT_LABELS.length}</Badge>
                </div>
                <div className="grid grid-cols-2 gap-2.5">
                  {FORMAT_LABELS.map((item) => (
                    <label
                      key={item.key}
                      className="flex items-center justify-between gap-2 rounded-md bg-[#1D1D1D] px-2.5 py-2 border border-[#6E6E6E]/20"
                    >
                      <span className="text-[#FDFDFD]/85">{item.label}</span>
                      <Switch
                        checked={draft.manual_sub_request[item.key]}
                        onCheckedChange={(checked) =>
                          setDraft({
                            ...draft,
                            manual_sub_request: {
                              ...draft.manual_sub_request,
                              [item.key]: checked,
                            },
                          })
                        }
                      />
                    </label>
                  ))}
                </div>
                <div className="grid gap-2.5 sm:grid-cols-2 pt-1">
                  <label className="space-y-1">
                    <span className="text-[#FDFDFD]/75">
                      {fa ? "محل قرارگیری هدر/بنر" : "Header / Notice Placement"}
                    </span>
                    <AppSelect
                      value={draft.header_placement}
                      onValueChange={(v) => setDraft({ ...draft, header_placement: v })}
                      options={[
                        { value: "header", label: fa ? "فقط هدر HTTP" : "HTTP Headers Only" },
                        { value: "body_start", label: fa ? "ابتدای متن کانفیگ" : "Config Body Start" },
                        { value: "body_end", label: fa ? "انتهای متن کانفیگ" : "Config Body End" },
                      ]}
                    />
                  </label>
                  <label className="space-y-1">
                    <span className="text-[#FDFDFD]/75">
                      {fa ? "لینک اطلاعیه (Announce URL)" : "Announce URL"}
                    </span>
                    <Input
                      dir="ltr"
                      className="font-mono"
                      value={draft.announce_url}
                      onChange={(e) => setDraft({ ...draft, announce_url: e.target.value })}
                      placeholder="https://status.example.com/{USERNAME}"
                    />
                  </label>
                </div>
              </div>

              <div className="space-y-4">
                <div className="rounded-lg bg-[#161616] border border-[#6E6E6E]/25 p-3.5 space-y-3">
                  <div className="flex items-center gap-2 font-semibold text-[#FDFDFD]">
                    <Activity className="h-4 w-4 text-[#007BB5]" strokeWidth={1.75} />
                    {fa ? "سطح منابع زنده نود و مرتب‌سازی هوشمند" : "Live Node Load & Smart Ordering"}
                  </div>
                  <div className="space-y-2.5">
                    <label className="flex items-center justify-between rounded-md bg-[#1D1D1D] px-3 py-2 border border-[#6E6E6E]/20">
                      <span>
                        {fa
                          ? "افزودن خودکار {LOAD} به انتهای اسم کانفیگ‌ها"
                          : "Auto-Append {LOAD} To Config Remarks"}
                      </span>
                      <Switch
                        checked={draft.auto_append_load}
                        onCheckedChange={(checked) =>
                          setDraft({ ...draft, auto_append_load: checked })
                        }
                      />
                    </label>
                    <label className="flex items-center justify-between rounded-md bg-[#1D1D1D] px-3 py-2 border border-[#6E6E6E]/20">
                      <span>
                        {fa
                          ? "مرتب‌سازی کانفیگ‌ها از کمترین به بیشترین بار نود"
                          : "Sort Configs By Lowest Node Load"}
                      </span>
                      <Switch
                        checked={draft.sort_by_load}
                        onCheckedChange={(checked) =>
                          setDraft({ ...draft, sort_by_load: checked })
                        }
                      />
                    </label>
                    <label className="space-y-1 block">
                      <span className="text-[#FDFDFD]/75">
                        {fa
                          ? "ظرفیت مرجع اتصال هر نود (۰ = پیش‌فرض محیطی 1000)"
                          : "Node Load Connection Capacity (0 = Env Default 1000)"}
                      </span>
                      <Input
                        dir="ltr"
                        type="number"
                        min={0}
                        max={1000000}
                        className="font-mono"
                        value={draft.node_load_capacity || ""}
                        onChange={(e) => {
                          const raw = e.target.value.trim();
                          setDraft({
                            ...draft,
                            node_load_capacity: raw ? Math.max(0, Number(raw)) : 0,
                          });
                        }}
                        placeholder="1000"
                      />
                    </label>
                  </div>
                </div>

                <div className="rounded-lg bg-[#161616] border border-[#6E6E6E]/25 p-3.5 space-y-3">
                  <div className="flex items-center gap-2 font-semibold text-[#FDFDFD]">
                    <ShieldCheck className="h-4 w-4 text-[#007BB5]" strokeWidth={1.75} />
                    {fa ? "سیاست سراسری HWID و دستگاه‌ها" : "Global HWID Device Policy"}
                  </div>
                  <div className="space-y-2.5">
                    <label className="flex items-center justify-between rounded-md bg-[#1D1D1D] px-3 py-2 border border-[#6E6E6E]/20">
                      <span>{fa ? "فعال‌سازی بررسی HWID" : "Enable HWID Enforcement"}</span>
                      <Switch
                        checked={draft.hwid.enabled}
                        onCheckedChange={(checked) =>
                          setDraft({ ...draft, hwid: { ...draft.hwid, enabled: checked } })
                        }
                      />
                    </label>
                    <label className="flex items-center justify-between rounded-md bg-[#1D1D1D] px-3 py-2 border border-[#6E6E6E]/20">
                      <span>{fa ? "اجباری کردن هدر X-HWID" : "Require X-HWID Header (Forced)"}</span>
                      <Switch
                        checked={draft.hwid.forced}
                        onCheckedChange={(checked) =>
                          setDraft({ ...draft, hwid: { ...draft.hwid, forced: checked } })
                        }
                      />
                    </label>
                    <div className="grid gap-2.5 sm:grid-cols-2">
                      <label className="space-y-1">
                        <span className="text-[#FDFDFD]/75">
                          {fa ? "سقف پیش‌فرض دستگاه" : "Fallback Device Limit"}
                        </span>
                        <Input
                          dir="ltr"
                          type="number"
                          min={0}
                          className="font-mono"
                          value={draft.hwid.fallback_limit ?? ""}
                          onChange={(e) => {
                            const raw = e.target.value.trim();
                            setDraft({
                              ...draft,
                              hwid: {
                                ...draft.hwid,
                                fallback_limit: raw ? Number(raw) : null,
                              },
                            });
                          }}
                          placeholder="0"
                        />
                      </label>
                      <label className="flex items-center justify-between rounded-md bg-[#1D1D1D] px-3 py-2 border border-[#6E6E6E]/20">
                        <span>{fa ? "الزام HWID در درخواست دستی" : "Require HWID For Manual Sub"}</span>
                        <Switch
                          checked={draft.hwid.require_hwid_for_manual_sub}
                          onCheckedChange={(checked) =>
                            setDraft({
                              ...draft,
                              hwid: { ...draft.hwid, require_hwid_for_manual_sub: checked },
                            })
                          }
                        />
                      </label>
                    </div>
                  </div>
                </div>
              </div>
            </div>

            <div className="rounded-lg bg-[#161616] border border-[#6E6E6E]/25 p-3.5 space-y-3">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div className="flex items-center gap-2 font-semibold text-[#FDFDFD]">
                  <ListFilter className="h-4 w-4 text-[#007BB5]" strokeWidth={1.75} />
                  {fa
                    ? "هدرهای پاسخ اشتراک و پیش‌فرض‌های کلاینت (Happ / Hiddify / v2RayTun / Clash)"
                    : "Subscription Response Headers & Client Presets (Happ / Hiddify / v2RayTun / Clash)"}
                </div>
                <Badge tone="grey">{headerEntries.length}</Badge>
              </div>
              <div className="text-[11px] text-[#FDFDFD]/60">
                {fa
                  ? "این هدرها در هدر HTTP ارسال می‌شوند و هنگام تنظیم محل قرارگیری روی ابتدا/انتهای متن، به‌صورت خطوط #header: value درون خروجی Raw، Base64 و Clash نیز درج می‌شوند. همه متغیرها ({USERNAME}، {SUB_TOKEN}، متغیرهای سفارشی) در مقدار هدرها پشتیبانی می‌شوند."
                  : "Emitted as HTTP headers and also injected as #header: value lines into Raw, Base64, and Clash bodies when placement is Body Start/End. All built-in and custom variables expand inside header values."}
              </div>
              <div className="flex flex-wrap gap-1.5">
                {CLIENT_HEADER_PRESETS.map((preset) => (
                  <button
                    key={preset.key}
                    type="button"
                    onClick={() => addHeader(preset.key, preset.value)}
                    className="rounded-md border border-[#6E6E6E]/35 bg-[#1D1D1D] px-2.5 py-1 text-[11px] text-[#FDFDFD]/90 transition-[background-color,border-color,color] duration-150 hover:border-[#007BB5] hover:bg-[#007BB5] hover:text-[#FDFDFD] active:scale-[0.97]"
                  >
                    + {preset.label}
                  </button>
                ))}
              </div>
              <div className="flex flex-wrap gap-2">
                <Input
                  dir="ltr"
                  className="font-mono w-56"
                  value={newHeaderKey}
                  onChange={(e) => setNewHeaderKey(e.target.value)}
                  placeholder="hide-settings"
                />
                <Input
                  dir="ltr"
                  className="font-mono flex-1 min-w-[180px]"
                  value={newHeaderVal}
                  onChange={(e) => setNewHeaderVal(e.target.value)}
                  placeholder="1 or https://backup.example.com/sub/{SUB_TOKEN}"
                />
                <Button size="sm" variant="secondary" type="button" onClick={() => addHeader()}>
                  <Plus className="h-3.5 w-3.5" />
                  {fa ? "افزودن هدر" : "Add Header"}
                </Button>
              </div>
              {headerEntries.length === 0 ? (
                <div className="text-[#6E6E6E]">
                  {fa
                    ? "هدر سفارشی ثبت نشده است. برای افزودن سریع روی یکی از دکمه‌های بالا کلیک کنید."
                    : "No custom response headers configured. Click any client preset above to add one."}
                </div>
              ) : (
                <div className="grid gap-1.5 sm:grid-cols-2">
                  {headerEntries.map(([k, v]) => (
                    <div
                      key={k}
                      className="flex items-center justify-between gap-2 rounded-md bg-[#1D1D1D] px-2.5 py-1.5 border border-[#6E6E6E]/20"
                    >
                      <span dir="ltr" className="font-mono text-[#007BB5] truncate">
                        {k}: <span className="text-[#FDFDFD]">{v}</span>
                      </span>
                      <Button
                        size="sm"
                        variant="ghost"
                        type="button"
                        onClick={() => removeHeader(k)}
                      >
                        <Trash2 className="h-3.5 w-3.5 text-[#F08700]" />
                      </Button>
                    </div>
                  ))}
                </div>
              )}
            </div>

            <div className="grid gap-4 lg:grid-cols-2">
              <div className="rounded-lg bg-[#161616] border border-[#6E6E6E]/25 p-3.5 space-y-3">
                <div className="font-semibold text-[#FDFDFD]">
                  {fa ? "قوانین تطبیق User-Agent (ترتیبی)" : "Ordered User-Agent Routing Rules"}
                </div>
                <div className="flex flex-wrap gap-2">
                  <Input
                    dir="ltr"
                    className="font-mono flex-1 min-w-[160px]"
                    value={newRulePattern}
                    onChange={(e) => setNewRulePattern(e.target.value)}
                    placeholder="Happ/* or BadBot*"
                  />
                  <div className="w-36">
                    <AppSelect
                      value={newRuleResult}
                      onValueChange={setNewRuleResult}
                      options={RULE_RESULTS}
                    />
                  </div>
                  <Button size="sm" variant="secondary" type="button" onClick={addRule}>
                    <Plus className="h-3.5 w-3.5" />
                    {fa ? "افزودن" : "Add"}
                  </Button>
                </div>
                <div className="space-y-1.5">
                  {draft.rules.length === 0 ? (
                    <div className="text-[#6E6E6E]">
                      {fa ? "قانونی ثبت نشده است." : "No custom User-Agent rules configured."}
                    </div>
                  ) : (
                    draft.rules.map((r, idx) => (
                      <div
                        key={`${r.pattern}-${idx}`}
                        className="flex items-center justify-between gap-2 rounded-md bg-[#1D1D1D] px-2.5 py-1.5 border border-[#6E6E6E]/20"
                      >
                        <div className="flex items-center gap-2 min-w-0">
                          <span dir="ltr" className="font-mono text-[#FDFDFD] truncate">
                            {r.pattern}
                          </span>
                          <Badge tone={r.target === "block" ? "orange" : "blue"}>
                            {r.target.replace(/_/g, " ")}
                          </Badge>
                        </div>
                        <Button
                          size="sm"
                          variant="ghost"
                          type="button"
                          onClick={() =>
                            setDraft({
                              ...draft,
                              rules: draft.rules.filter((_, i) => i !== idx),
                            })
                          }
                        >
                          <Trash2 className="h-3.5 w-3.5 text-[#F08700]" />
                        </Button>
                      </div>
                    ))
                  )}
                </div>
              </div>

              <div className="rounded-lg bg-[#161616] border border-[#6E6E6E]/25 p-3.5 space-y-3">
                <div className="font-semibold text-[#FDFDFD]">
                  {fa
                    ? "متغیرهای سفارشی تو‌در‌تو و توکن‌های آماده"
                    : "Nested Custom Variables & Built-In Tokens"}
                </div>
                <div className="text-[11px] text-[#FDFDFD]/60">
                  {fa
                    ? "متغیرهای سفارشی پیش از متغیرهای داخلی جایگزین می‌شوند (ادمین روی سراسری اولویت دارد)؛ بنابراین می‌توانید درون یک متغیر سفارشی از {LOAD} یا {JALALI_EXPIRE_DATE} استفاده کنید و در ریمارک، تیتر، اطلاعیه و هدرها به کار ببرید."
                    : "Custom variables expand before built-in tokens (admin overrides global), so a custom variable can embed {LOAD}, {ADMIN_USERNAME}, or {JALALI_EXPIRE_DATE} and work in remarks, title, announce, portal, and headers."}
                </div>
                <div className="space-y-2">
                  {BUILTIN_TOKEN_GROUPS.map((group) => (
                    <div key={group.titleEn} className="space-y-1">
                      <div className="text-[10px] font-medium text-[#6E6E6E]">
                        {fa ? group.titleFa : group.titleEn}
                      </div>
                      <div className="flex flex-wrap gap-1" dir="ltr">
                        {group.tokens.map((token) => (
                          <button
                            key={token}
                            type="button"
                            onClick={() => copyToken(token)}
                            className="rounded border border-[#6E6E6E]/30 bg-[#1D1D1D] px-1.5 py-0.5 font-mono text-[10px] text-[#FDFDFD]/85 transition-[background-color,border-color,color] duration-150 hover:border-[#007BB5] hover:bg-[#007BB5] hover:text-[#FDFDFD]"
                          >
                            {token}
                          </button>
                        ))}
                      </div>
                    </div>
                  ))}
                </div>
                <div className="flex flex-wrap gap-2 pt-1">
                  <Input
                    dir="ltr"
                    className="font-mono w-36"
                    value={newVarKey}
                    onChange={(e) => setNewVarKey(e.target.value)}
                    placeholder="BRAND_BANNER"
                  />
                  <Input
                    className="flex-1 min-w-[140px]"
                    value={newVarVal}
                    onChange={(e) => setNewVarVal(e.target.value)}
                    placeholder={
                      fa
                        ? "مثلاً: VIP {ADMIN_USERNAME} | {JALALI_EXPIRE_DATE}"
                        : "e.g. VIP {ADMIN_USERNAME} | {JALALI_EXPIRE_DATE}"
                    }
                  />
                  <Button size="sm" variant="secondary" type="button" onClick={addVar}>
                    <Plus className="h-3.5 w-3.5" />
                    {fa ? "افزودن" : "Add"}
                  </Button>
                </div>
                <div className="space-y-1.5">
                  {draft.custom_variables.map((v) => (
                    <div
                      key={v.key}
                      className="flex items-center justify-between gap-2 rounded-md bg-[#1D1D1D] px-2.5 py-1.5 border border-[#6E6E6E]/20"
                    >
                      <span dir="ltr" className="font-mono text-[#007BB5] truncate">
                        {`{${v.key}}`} = <span className="text-[#FDFDFD]">{v.value}</span>
                      </span>
                      <Button
                        size="sm"
                        variant="ghost"
                        type="button"
                        onClick={() =>
                          setDraft({
                            ...draft,
                            custom_variables: draft.custom_variables.filter(
                              (item) => item.key !== v.key,
                            ),
                          })
                        }
                      >
                        <Trash2 className="h-3.5 w-3.5 text-[#F08700]" />
                      </Button>
                    </div>
                  ))}
                </div>
              </div>
            </div>

            <div className="rounded-lg bg-[#161616] border border-[#6E6E6E]/25 p-3.5 space-y-3">
              <div className="flex items-center gap-2 font-semibold text-[#FDFDFD]">
                <Smartphone className="h-4 w-4 text-[#007BB5]" strokeWidth={1.75} />
                {fa ? "کاتالوگ اپ‌های پرتال عمومی (سازگار با HWID)" : "Public Portal App Catalog (HWID-Aware)"}
              </div>
              <div className="grid gap-2 sm:grid-cols-4">
                <Input
                  value={newAppName}
                  onChange={(e) => setNewAppName(e.target.value)}
                  placeholder={fa ? "نام اپ (مثلاً Happ)" : "App Name (e.g. Happ)"}
                />
                <Input
                  dir="ltr"
                  className="font-mono sm:col-span-2"
                  value={newAppImport}
                  onChange={(e) => setNewAppImport(e.target.value)}
                  placeholder="happ://add/{url}"
                />
                <AppSelect
                  value={newAppPlatform}
                  onValueChange={setNewAppPlatform}
                  options={[
                    { value: "ios", label: "iOS" },
                    { value: "android", label: "Android" },
                    { value: "windows", label: "Windows" },
                    { value: "macos", label: "macOS" },
                    { value: "linux", label: "Linux" },
                  ]}
                />
              </div>
              <div className="flex flex-wrap items-center justify-between gap-2">
                <label className="flex items-center gap-2 text-[#FDFDFD]/80">
                  <Switch checked={newAppHwid} onCheckedChange={setNewAppHwid} />
                  <span>
                    {fa ? "نمایش هنگام فعال بودن HWID" : "Show When HWID Is Enabled"}
                  </span>
                </label>
                <Button size="sm" variant="secondary" type="button" onClick={addApp}>
                  <Plus className="h-3.5 w-3.5" />
                  {fa ? "افزودن اپ" : "Add App"}
                </Button>
              </div>
              {draft.applications.length > 0 && (
                <div className="grid gap-2 sm:grid-cols-2">
                  {draft.applications.map((app, idx) => (
                    <div
                      key={`${app.name}-${idx}`}
                      className="flex items-center justify-between gap-2 rounded-md bg-[#1D1D1D] px-3 py-2 border border-[#6E6E6E]/20"
                    >
                      <div className="min-w-0">
                        <div className="font-medium text-[#FDFDFD] truncate">{app.name}</div>
                        <div dir="ltr" className="text-[11px] font-mono text-[#6E6E6E] truncate">
                          {app.platform} · {app.import_url}
                        </div>
                      </div>
                      <Button
                        size="sm"
                        variant="ghost"
                        type="button"
                        onClick={() =>
                          setDraft({
                            ...draft,
                            applications: draft.applications.filter((_, i) => i !== idx),
                          })
                        }
                      >
                        <Trash2 className="h-3.5 w-3.5 text-[#F08700]" />
                      </Button>
                    </div>
                  ))}
                </div>
              )}
            </div>

            <div className="flex justify-end">
              <Button size="sm" variant="primary" disabled={saving} onClick={handleSave}>
                {saving
                  ? fa
                    ? "در حال ذخیره..."
                    : "Saving..."
                  : fa
                    ? "ذخیره تنظیمات موتور اشتراک"
                    : "Save Subscription Engine Settings"}
              </Button>
            </div>

            <div className="rounded-lg bg-[#161616] border border-[#6E6E6E]/25 p-3.5 space-y-3">
              <div className="flex items-center gap-2 font-semibold text-[#FDFDFD]">
                <FileCode2 className="h-4 w-4 text-[#007BB5]" strokeWidth={1.75} />
                {fa ? "قالب‌های کامل کلاینت (JSON / YAML / TOML)" : "Full Client Config Templates"}
              </div>
              <div className="grid gap-2 sm:grid-cols-3">
                <Input
                  value={tplName}
                  onChange={(e) => setTplName(e.target.value)}
                  placeholder={fa ? "نام قالب" : "Template Name"}
                />
                <AppSelect
                  value={tplFormat}
                  onValueChange={setTplFormat}
                  options={FULL_TEMPLATE_FORMATS}
                />
                <label className="flex items-center justify-between rounded-md bg-[#1D1D1D] px-3 py-1.5 border border-[#6E6E6E]/20">
                  <span>{fa ? "پیش‌فرض این فرمت" : "Default For Format"}</span>
                  <Switch checked={tplDefault} onCheckedChange={setTplDefault} />
                </label>
              </div>
              <textarea
                dir="ltr"
                rows={4}
                value={tplBody}
                onChange={(e) => setTplBody(e.target.value)}
                placeholder='{"outbounds": []}'
                className="w-full rounded-lg border border-[#6E6E6E]/35 bg-[#1D1D1D] p-2.5 font-mono text-xs text-[#FDFDFD] focus:border-[#007BB5] focus:outline-none"
              />
              <div className="flex justify-end">
                <Button
                  size="sm"
                  variant="secondary"
                  disabled={tplSaving || !tplName.trim() || !tplBody.trim()}
                  onClick={saveFullTemplate}
                >
                  <Plus className="h-3.5 w-3.5" />
                  {fa ? "ذخیره قالب کامل" : "Save Full Template"}
                </Button>
              </div>
              {(fullTplQuery.data ?? []).length > 0 && (
                <div className="space-y-1.5">
                  {(fullTplQuery.data ?? []).map((tpl) => (
                    <div
                      key={tpl.id}
                      className="flex items-center justify-between gap-2 rounded-md bg-[#1D1D1D] px-3 py-2 border border-[#6E6E6E]/20"
                    >
                      <div className="flex items-center gap-2 min-w-0">
                        <span className="font-medium text-[#FDFDFD] truncate">{tpl.name}</span>
                        <Badge tone="blue">{tpl.template_type.replace(/_/g, " ")}</Badge>
                        {tpl.is_default && <Badge tone="grey">Default</Badge>}
                      </div>
                      <Button
                        size="sm"
                        variant="ghost"
                        type="button"
                        onClick={async () => {
                          await subParityApi.deleteFullTemplate(tpl.id);
                          void fullTplQuery.refetch();
                          toast.success(fa ? "قالب حذف شد" : "Template deleted");
                        }}
                      >
                        <Trash2 className="h-3.5 w-3.5 text-[#F08700]" />
                      </Button>
                    </div>
                  ))}
                </div>
              )}
            </div>
          </motion.div>
        )}
      </AnimatePresence>
    </Card>
  );
}
