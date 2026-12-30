import { useState } from "react";
import { Layers, Send, Trash2, Users } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { toast } from "sonner";
import { Badge, Button, Card, Input } from "@/components/ui/primitives";
import { AppSelect } from "@/components/ui/select";
import { rbacBulkApi, type AdminView, type PlanPresetRecord } from "@/lib/api";
import { useI18n } from "@/lib/i18n";

export function UsersBulkToolsBar({
  presets,
  onCompleted,
}: {
  presets: PlanPresetRecord[];
  onCompleted: () => void;
}) {
  const { locale } = useI18n();
  const fa = locale === "fa";
  const [open, setOpen] = useState(false);
  const [presetId, setPresetId] = useState("");
  const [prefix, setPrefix] = useState("client_");
  const [count, setCount] = useState("5");
  const [busy, setBusy] = useState(false);
  const [purging, setPurging] = useState(false);

  const selectedPreset = presetId || presets[0]?.id || "";

  const handleBulkCreate = async () => {
    if (busy || !selectedPreset || !prefix.trim()) return;
    setBusy(true);
    try {
      const created = await rbacBulkApi.bulkUsersFromTemplate({
        preset_id: selectedPreset,
        prefix: prefix.trim(),
        count: Math.max(1, Math.min(200, Number(count) || 1)),
      });
      toast.success(
        fa
          ? `${created.length} کاربر از قالب ساخته شد`
          : `Created ${created.length} users from preset`,
      );
      setOpen(false);
      onCompleted();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : "Bulk create failed");
    } finally {
      setBusy(false);
    }
  };

  const handlePurgeExpired = async () => {
    if (purging) return;
    setPurging(true);
    try {
      const res = await rbacBulkApi.deleteExpiredUsers();
      toast.success(
        fa
          ? `${res.deleted} کاربر منقضی حذف شد`
          : `Purged ${res.deleted} expired users`,
      );
      onCompleted();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : "Purge failed");
    } finally {
      setPurging(false);
    }
  };

  return (
    <Card className="p-3.5 space-y-3">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex items-center gap-2 text-xs font-semibold text-[#FDFDFD]">
          <Layers className="h-4 w-4 text-[#007BB5]" strokeWidth={1.75} />
          {fa ? "عملیات گروهی از قالب و پاکسازی منقضی‌ها" : "Batch Provisioning & Expired Cleanup"}
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <Button
            size="sm"
            variant="secondary"
            disabled={presets.length === 0}
            onClick={() => setOpen((v) => !v)}
          >
            <Users className="h-3.5 w-3.5" />
            {fa ? "ساخت گروهی از قالب" : "Bulk From Preset"}
          </Button>
          <Button
            size="sm"
            variant="danger"
            disabled={purging}
            onClick={handlePurgeExpired}
          >
            <Trash2 className="h-3.5 w-3.5" />
            {purging
              ? fa
                ? "در حال حذف..."
                : "Purging..."
              : fa
                ? "حذف منقضی‌شده‌ها"
                : "Purge Expired"}
          </Button>
        </div>
      </div>

      <AnimatePresence initial={false}>
        {open && presets.length > 0 && (
          <motion.div
            initial={{ opacity: 0, height: 0 }}
            animate={{ opacity: 1, height: "auto" }}
            exit={{ opacity: 0, height: 0 }}
            className="overflow-hidden pt-2.5 border-t border-[#6E6E6E]/25 grid gap-2.5 sm:grid-cols-4 items-end text-xs"
          >
            <label className="space-y-1">
              <span className="text-[#FDFDFD]/75">{fa ? "قالب پلن" : "Plan Preset"}</span>
              <AppSelect
                value={selectedPreset}
                onValueChange={setPresetId}
                options={presets.map((p) => ({
                  value: p.id,
                  label: `${p.name} (${p.traffic_limit_gb}GB / ${p.expire_days}d)`,
                }))}
              />
            </label>
            <label className="space-y-1">
              <span className="text-[#FDFDFD]/75">{fa ? "پیشوند نام کاربری" : "Username Prefix"}</span>
              <Input
                dir="ltr"
                className="font-mono"
                value={prefix}
                onChange={(e) => setPrefix(e.target.value)}
                placeholder="vip_"
              />
            </label>
            <label className="space-y-1">
              <span className="text-[#FDFDFD]/75">{fa ? "تعداد (1 تا 200)" : "Count (1-200)"}</span>
              <Input
                dir="ltr"
                type="number"
                min={1}
                max={200}
                className="font-mono"
                value={count}
                onChange={(e) => setCount(e.target.value)}
              />
            </label>
            <Button size="sm" variant="primary" disabled={busy} onClick={handleBulkCreate}>
              {busy
                ? fa
                  ? "در حال ساخت..."
                  : "Creating..."
                : fa
                  ? "اجرای ساخت گروهی"
                  : "Generate Users"}
            </Button>
          </motion.div>
        )}
      </AnimatePresence>
    </Card>
  );
}

export function AdminTelegramAndBulkCard({
  admins,
  canBulk,
  onUpdated,
}: {
  admins: AdminView[];
  canBulk: boolean;
  onUpdated: () => void;
}) {
  const { locale } = useI18n();
  const fa = locale === "fa";
  const [selectedAdminId, setSelectedAdminId] = useState("");
  const [telegramId, setTelegramId] = useState("");
  const [busy, setBusy] = useState(false);

  const activeId = selectedAdminId || admins[0]?.id || "";
  const activeAdmin = admins.find((a) => a.id === activeId);

  const saveTelegram = async () => {
    if (!activeId || busy) return;
    setBusy(true);
    try {
      const parsed = telegramId.trim() ? Number(telegramId.trim()) : null;
      await rbacBulkApi.updateAdminTelegram(activeId, parsed);
      toast.success(fa ? "شناسه تلگرام ادمین ذخیره شد" : "Admin Telegram ID updated");
      onUpdated();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : "Failed to save Telegram ID");
    } finally {
      setBusy(false);
    }
  };

  const runOwnerUsersAction = async (mode: "disable" | "activate") => {
    if (!activeId || busy) return;
    setBusy(true);
    try {
      const res =
        mode === "disable"
          ? await rbacBulkApi.disableAdminUsers(activeId)
          : await rbacBulkApi.activateAdminUsers(activeId);
      toast.success(
        fa
          ? `وضعیت ${res.affected} کاربر تغییر کرد`
          : `Updated ${res.affected} owned users`,
      );
      onUpdated();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : "Action failed");
    } finally {
      setBusy(false);
    }
  };

  if (admins.length === 0) return null;

  return (
    <Card className="p-5 space-y-3.5 text-xs">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex items-center gap-2 text-sm font-medium text-[#FDFDFD]">
          <Send className="h-4 w-4 text-[#007BB5]" strokeWidth={1.75} />
          {fa
            ? "اتصال شناسه تلگرام (Mini App) و عملیات کاربران ادمین"
            : "Admin Telegram ID Binding & Owned Users Control"}
        </div>
        {activeAdmin?.telegram_id && (
          <Badge tone="blue" className="font-mono">
            TG: {activeAdmin.telegram_id}
          </Badge>
        )}
      </div>

      <div className="grid gap-2.5 sm:grid-cols-3 items-end">
        <label className="space-y-1">
          <span className="text-[#FDFDFD]/75">{fa ? "ادمین هدف" : "Target Admin"}</span>
          <AppSelect
            value={activeId}
            onValueChange={(v) => {
              setSelectedAdminId(v);
              const found = admins.find((a) => a.id === v);
              setTelegramId(found?.telegram_id ? String(found.telegram_id) : "");
            }}
            options={admins.map((a) => ({
              value: a.id,
              label: `${a.username} (${a.role})`,
            }))}
          />
        </label>
        <label className="space-y-1">
          <span className="text-[#FDFDFD]/75">
            {fa ? "شناسه عددی تلگرام" : "Numeric Telegram User ID"}
          </span>
          <Input
            dir="ltr"
            type="number"
            className="font-mono"
            value={telegramId}
            onChange={(e) => setTelegramId(e.target.value)}
            placeholder="123456789"
          />
        </label>
        <div className="flex flex-wrap gap-2">
          <Button size="sm" variant="primary" disabled={busy} onClick={saveTelegram}>
            {fa ? "ذخیره تلگرام" : "Save Telegram ID"}
          </Button>
          {canBulk && (
            <>
              <Button
                size="sm"
                variant="secondary"
                disabled={busy}
                onClick={() => runOwnerUsersAction("activate")}
              >
                {fa ? "فعال‌سازی کاربرانش" : "Activate Users"}
              </Button>
              <Button
                size="sm"
                variant="danger"
                disabled={busy}
                onClick={() => runOwnerUsersAction("disable")}
              >
                {fa ? "غیرفعال‌سازی کاربرانش" : "Disable Users"}
              </Button>
            </>
          )}
        </div>
      </div>
    </Card>
  );
}
