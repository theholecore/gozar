import { useQuery } from "@tanstack/react-query";
import {
  FileCode2,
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
  { value: "html", label: "HTML" },
  { value: "block", label: "Block (403)" },
];

const FULL_TEMPLATE_FORMATS = [
  { value: "singbox_subscription", label: "Sing-Box Subscription" },
  { value: "clash_subscription", label: "Clash Subscription" },
  { value: "xray_subscription", label: "Xray Subscription" },
  { value: "user_agent", label: "User-Agent Profile" },
  { value: "grpc_user_agent", label: "gRPC User-Agent" },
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
      setDraft(advQuery.data);
    }
  }, [advQuery.data]);

  const handleSave = async () => {
    if (saving) return;
    setSaving(true);
    setErrorMsg(null);
    try {
      const saved = await subParityApi.saveAdvancedSettings(draft);
      setDraft(saved);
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

  return (
    <Card className="p-4 space-y-3">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex items-center gap-2">
          <SlidersHorizontal className="h-4 w-4 text-[#007BB5]" strokeWidth={1.75} />
          <div>
            <div className="text-sm font-semibold text-[#FDFDFD]">
              {fa
                ? "موتور اشتراک پیشرفته، HWID، کاتالوگ اپ‌ها و قالب کامل"
                : "Subscription Engine, HWID Policy, App Catalog & Full Templates"}
            </div>
            <div className="text-[11px] text-[#FDFDFD]/60">
              {fa
                ? "قوانین User-Agent، فعال/غیرفعال‌سازی فرمت‌ها، متغیر تاریخ شمسی {JALALI_EXPIRE_DATE}، Outline و WireGuard"
                : "User-Agent rules, manual format toggles, Jalali variables, Outline & WireGuard profiles"}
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
                      {fa ? "لینک اطلاعیه (announce-url)" : "Announce URL (announce-url)"}
                    </span>
                    <Input
                      dir="ltr"
                      className="font-mono"
                      value={draft.announce_url}
                      onChange={(e) => setDraft({ ...draft, announce_url: e.target.value })}
                      placeholder="https://status.example.com"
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
                    placeholder="v2rayNG/* or BadBot*"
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
                            {r.target}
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
                  {fa ? "متغیرهای سفارشی اشتراک و تاریخ شمسی" : "Custom Variables & Jalali Tokens"}
                </div>
                <div className="text-[11px] font-mono text-[#6E6E6E]" dir="ltr">
                  {"Built-in: {USERNAME} {STATUS} {USED_TRAFFIC} {DATA_LIMIT} {EXPIRE_DATE} {JALALI_EXPIRE_DATE} {DAYS_LEFT}"}
                </div>
                <div className="flex flex-wrap gap-2">
                  <Input
                    dir="ltr"
                    className="font-mono w-36"
                    value={newVarKey}
                    onChange={(e) => setNewVarKey(e.target.value)}
                    placeholder="SUPPORT_TAG"
                  />
                  <Input
                    className="flex-1 min-w-[140px]"
                    value={newVarVal}
                    onChange={(e) => setNewVarVal(e.target.value)}
                    placeholder={fa ? "مقدار متغیر" : "Variable value"}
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
                      <span dir="ltr" className="font-mono text-[#007BB5]">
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
                        <Badge tone="blue">{tpl.template_type}</Badge>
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
