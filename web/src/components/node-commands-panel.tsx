import { useQuery } from "@tanstack/react-query";
import { Activity, Send, Terminal } from "lucide-react";
import { useEffect, useState } from "react";
import { toast } from "sonner";
import { Badge, Button, Card, Input } from "@/components/ui/primitives";
import { AppSelect } from "@/components/ui/select";
import { Switch } from "@/components/ui/switch";
import { opsParityApi, type NodeHealthSettings, type NodeRecord } from "@/lib/api";
import { useI18n } from "@/lib/i18n";

export function NodeCommandsAndHealthPanel({ nodes }: { nodes: NodeRecord[] }) {
  const { locale } = useI18n();
  const fa = locale === "fa";
  const remoteNodes = nodes.filter((n) => !n.is_local);
  const [selectedNodeId, setSelectedNodeId] = useState("");
  const [action, setAction] = useState("ping");
  const [sending, setSending] = useState(false);

  const activeNodeId = selectedNodeId || remoteNodes[0]?.id || "";
  const commandsQuery = useQuery({
    queryKey: ["node-commands", activeNodeId],
    queryFn: () => opsParityApi.listNodeCommands(activeNodeId),
    enabled: Boolean(activeNodeId),
    refetchInterval: 8_000,
  });

  const healthQuery = useQuery({
    queryKey: ["node-health-settings"],
    queryFn: opsParityApi.getNodeHealthSettings,
  });
  const [healthDraft, setHealthDraft] = useState<NodeHealthSettings>({
    check_interval_secs: 15,
    max_retries: 3,
    timeout_secs: 5,
    auto_reconnect: true,
  });
  const [savingHealth, setSavingHealth] = useState(false);

  useEffect(() => {
    if (healthQuery.data) {
      setHealthDraft(healthQuery.data);
    }
  }, [healthQuery.data]);

  const dispatchCommand = async () => {
    if (!activeNodeId || sending) return;
    setSending(true);
    try {
      await opsParityApi.queueNodeCommand(activeNodeId, action);
      toast.success(
        fa ? "دستور از راه دور در صف نود ثبت شد" : "Remote node command queued",
      );
      void commandsQuery.refetch();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : "Failed to queue command");
    } finally {
      setSending(false);
    }
  };

  const saveHealth = async () => {
    if (savingHealth) return;
    setSavingHealth(true);
    try {
      const saved = await opsParityApi.saveNodeHealthSettings(healthDraft);
      setHealthDraft(saved);
      toast.success(fa ? "تنظیمات سلامت نودها ذخیره شد" : "Node health settings saved");
    } catch (err) {
      toast.error(err instanceof Error ? err.message : "Failed to save health settings");
    } finally {
      setSavingHealth(false);
    }
  };

  return (
    <div className="grid grid-cols-1 lg:grid-cols-12 gap-4 text-xs">
      <Card className="lg:col-span-7 p-4 space-y-3">
        <div className="flex items-center justify-between gap-2">
          <div className="flex items-center gap-2 text-sm font-medium text-[#FDFDFD]">
            <Terminal className="h-4 w-4 text-[#007BB5]" strokeWidth={1.75} />
            {fa ? "صف دستورات از راه دور نودها" : "Remote Edge Node Command Queue"}
          </div>
          <Badge tone="grey">{remoteNodes.length} Remote</Badge>
        </div>

        {remoteNodes.length === 0 ? (
          <div className="rounded-lg bg-[#161616] px-3 py-4 text-[#6E6E6E]">
            {fa
              ? "برای ارسال دستور از راه دور ابتدا یک نود Edge اضافه کنید."
              : "Add a remote edge node to dispatch remote agent commands."}
          </div>
        ) : (
          <>
            <div className="grid gap-2 sm:grid-cols-3 items-end">
              <AppSelect
                value={activeNodeId}
                onValueChange={setSelectedNodeId}
                options={remoteNodes.map((n) => ({ value: n.id, label: n.name }))}
              />
              <AppSelect
                value={action}
                onValueChange={setAction}
                options={[
                  { value: "ping", label: "Ping Agent" },
                  { value: "reload_core", label: "Hot Reload Zurvan" },
                  { value: "restart_core", label: "Restart thehole Service" },
                  { value: "collect_logs", label: "Collect Health Snapshot" },
                ]}
              />
              <Button size="sm" variant="primary" disabled={sending} onClick={dispatchCommand}>
                <Send className="h-3.5 w-3.5" />
                {sending
                  ? fa
                    ? "در حال ارسال..."
                    : "Queueing..."
                  : fa
                    ? "ارسال دستور"
                    : "Queue Command"}
              </Button>
            </div>
            <div className="space-y-1.5 max-h-44 overflow-y-auto">
              {(commandsQuery.data ?? []).slice(0, 8).map((c) => (
                <div
                  key={c.id}
                  className="flex items-center justify-between gap-2 rounded-md bg-[#161616] px-3 py-2 border border-[#6E6E6E]/20"
                >
                  <div className="min-w-0">
                    <div className="flex items-center gap-2">
                      <span className="font-mono text-[#FDFDFD]">{c.action}</span>
                      <Badge
                        tone={
                          c.status === "completed"
                            ? "blue"
                            : c.status === "failed"
                              ? "orange"
                              : "grey"
                        }
                      >
                        {c.status}
                      </Badge>
                    </div>
                    {c.output && (
                      <div dir="ltr" className="font-mono text-[11px] text-[#6E6E6E] truncate mt-0.5">
                        {c.output}
                      </div>
                    )}
                  </div>
                  <span className="font-mono text-[10px] text-[#6E6E6E] shrink-0">
                    {new Date(c.updated_at).toLocaleTimeString()}
                  </span>
                </div>
              ))}
            </div>
          </>
        )}
      </Card>

      <Card className="lg:col-span-5 p-4 space-y-3">
        <div className="flex items-center gap-2 text-sm font-medium text-[#FDFDFD]">
          <Activity className="h-4 w-4 text-[#007BB5]" strokeWidth={1.75} />
          {fa ? "تنظیمات بررسی سلامت نودها" : "Node Health Check Policy"}
        </div>
        <div className="grid grid-cols-3 gap-2">
          <label className="space-y-1">
            <span className="text-[#FDFDFD]/75">{fa ? "بازه (ثانیه)" : "Interval (s)"}</span>
            <Input
              dir="ltr"
              type="number"
              min={5}
              className="font-mono"
              value={healthDraft.check_interval_secs}
              onChange={(e) =>
                setHealthDraft({
                  ...healthDraft,
                  check_interval_secs: Number(e.target.value) || 15,
                })
              }
            />
          </label>
          <label className="space-y-1">
            <span className="text-[#FDFDFD]/75">{fa ? "تلاش مجدد" : "Max Retries"}</span>
            <Input
              dir="ltr"
              type="number"
              min={1}
              className="font-mono"
              value={healthDraft.max_retries}
              onChange={(e) =>
                setHealthDraft({
                  ...healthDraft,
                  max_retries: Number(e.target.value) || 3,
                })
              }
            />
          </label>
          <label className="space-y-1">
            <span className="text-[#FDFDFD]/75">{fa ? "تایم‌اوت (ثانیه)" : "Timeout (s)"}</span>
            <Input
              dir="ltr"
              type="number"
              min={1}
              className="font-mono"
              value={healthDraft.timeout_secs}
              onChange={(e) =>
                setHealthDraft({
                  ...healthDraft,
                  timeout_secs: Number(e.target.value) || 5,
                })
              }
            />
          </label>
        </div>
        <label className="flex items-center justify-between rounded-md bg-[#161616] px-3 py-2 border border-[#6E6E6E]/20">
          <span>{fa ? "اتصال مجدد خودکار" : "Auto-Reconnect Edge Nodes"}</span>
          <Switch
            checked={healthDraft.auto_reconnect}
            onCheckedChange={(checked) =>
              setHealthDraft({ ...healthDraft, auto_reconnect: checked })
            }
          />
        </label>
        <div className="flex justify-end">
          <Button size="sm" variant="secondary" disabled={savingHealth} onClick={saveHealth}>
            {savingHealth
              ? fa
                ? "در حال ذخیره..."
                : "Saving..."
              : fa
                ? "ذخیره سیاست سلامت"
                : "Save Policy"}
          </Button>
        </div>
      </Card>
    </div>
  );
}
