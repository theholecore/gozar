import NumberFlow from "@number-flow/react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { LineChart } from "echarts/charts";
import { GridComponent, LegendComponent, TooltipComponent } from "echarts/components";
import * as echarts from "echarts/core";
import { CanvasRenderer } from "echarts/renderers";
import {
  Activity,
  BarChart3,
  Cpu,
  Database,
  Globe,
  Play,
  RefreshCw,
  RotateCcw,
  Save,
  Server,
  Users,
  X,
} from "lucide-react";
import { motion } from "motion/react";
import { useEffect, useMemo, useRef, useState } from "react";
import { toast } from "sonner";
import { Drawer } from "vaul";
import { TrafficRollupChart } from "@/components/traffic-rollup-chart";
import { Badge, Button, Card, InlineAlert, Input } from "@/components/ui/primitives";
import { AppSelect } from "@/components/ui/select";
import { Switch } from "@/components/ui/switch";
import {
  analyticsApi,
  type AdminView,
  type CleanupRunReport,
  type CleanupSettings,
  type NodeRecord,
  type NodeResourcePoint,
  type UserCountPoint,
} from "@/lib/api";
import { useI18n } from "@/lib/i18n";
import { SPRING_RAIL } from "@/lib/motion";
import { formatBytes, formatUptime } from "@/lib/utils";

echarts.use([LineChart, GridComponent, TooltipComponent, LegendComponent, CanvasRenderer]);

function formatShortTs(ts: string, period: string): string {
  const dt = new Date(ts);
  if (Number.isNaN(dt.getTime())) return ts;
  if (period === "day" || period === "month") {
    return dt.toLocaleDateString([], { month: "short", day: "numeric" });
  }
  return dt.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit", hour12: false });
}

function MultiSeriesLineChart({
  labels,
  series,
  height = 190,
  unit = "",
}: {
  labels: string[];
  series: { name: string; color: string; data: number[] }[];
  height?: number;
  unit?: string;
}) {
  const containerRef = useRef<HTMLDivElement | null>(null);
  const chartRef = useRef<echarts.ECharts | null>(null);

  useEffect(() => {
    const el = containerRef.current;
    if (!el) return;
    const instance = echarts.init(el, undefined, { renderer: "canvas" });
    chartRef.current = instance;
    const observer = new ResizeObserver(() => instance.resize());
    observer.observe(el);
    return () => {
      observer.disconnect();
      instance.dispose();
      chartRef.current = null;
    };
  }, []);

  useEffect(() => {
    const instance = chartRef.current;
    if (!instance) return;
    const reduced =
      typeof window !== "undefined" &&
      window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    instance.setOption(
      {
        animation: !reduced,
        animationDuration: 320,
        grid: { left: 44, right: 16, top: 24, bottom: 26 },
        tooltip: {
          trigger: "axis",
          backgroundColor: "#161616",
          borderColor: "rgba(110,110,110,0.4)",
          textStyle: { color: "#FDFDFD", fontSize: 11, fontFamily: "Geist Mono, monospace" },
        },
        legend:
          series.length > 1
            ? {
                top: 0,
                right: 4,
                textStyle: { color: "#6E6E6E", fontSize: 10 },
                itemWidth: 10,
                itemHeight: 6,
              }
            : undefined,
        xAxis: {
          type: "category",
          data: labels,
          axisLine: { lineStyle: { color: "rgba(110,110,110,0.3)" } },
          axisLabel: { color: "#6E6E6E", fontSize: 10, fontFamily: "Geist Mono, monospace" },
        },
        yAxis: {
          type: "value",
          splitLine: { lineStyle: { color: "rgba(110,110,110,0.16)" } },
          axisLabel: {
            color: "#6E6E6E",
            fontSize: 10,
            fontFamily: "Geist Mono, monospace",
            formatter: unit ? `{value}${unit}` : "{value}",
          },
        },
        series: series.map((item) => ({
          name: item.name,
          type: "line",
          smooth: true,
          showSymbol: false,
          lineStyle: { width: 2, color: item.color },
          itemStyle: { color: item.color },
          areaStyle: series.length === 1 ? { color: item.color, opacity: 0.14 } : undefined,
          data: item.data,
        })),
      },
      true,
    );
  }, [labels, series, unit]);

  return <div ref={containerRef} style={{ height }} className="w-full" />;
}

export function OverviewAnalyticsSection() {
  const { locale } = useI18n();
  const fa = locale === "fa";
  const [metric, setMetric] = useState<"online" | "expired" | "limited">("online");
  const [period, setPeriod] = useState<"minute" | "hour" | "day" | "month">("hour");
  const [groupByNode, setGroupByNode] = useState(false);

  const usersStatsQuery = useQuery({
    queryKey: ["system-users-stats"],
    queryFn: analyticsApi.systemUsersStats,
    refetchInterval: 15_000,
  });

  const workersQuery = useQuery({
    queryKey: ["system-workers-health"],
    queryFn: analyticsApi.workersHealth,
    refetchInterval: 15_000,
  });

  const countsQuery = useQuery({
    queryKey: ["user-count-series", metric, period, metric === "online" && groupByNode],
    queryFn: () =>
      analyticsApi.userCountSeries({
        metric,
        period,
        group_by_node: metric === "online" && groupByNode,
      }),
    refetchInterval: 30_000,
  });

  const chartModel = useMemo(() => {
    const rawSeries = countsQuery.data?.series ?? {};
    const keys = Object.keys(rawSeries);
    const tsSet = new Set<string>();
    for (const key of keys) {
      for (const pt of rawSeries[key] ?? []) {
        tsSet.add(pt.bucket_ts);
      }
    }
    const sortedTs = Array.from(tsSet).sort();
    const palette = ["#007BB5", "#F08700", "#FDFDFD", "#6E6E6E"];
    const lines = keys.map((key, idx) => {
      const lookup = new Map<string, number>();
      for (const pt of rawSeries[key] ?? ([] as UserCountPoint[])) {
        lookup.set(pt.bucket_ts, pt.count);
      }
      return {
        name: key === "all" ? (fa ? "کل ناوگان" : "All Fleet") : key.slice(0, 8),
        color:
          metric === "expired"
            ? "#F08700"
            : metric === "limited"
              ? "#6E6E6E"
              : palette[idx % palette.length],
        data: sortedTs.map((ts) => lookup.get(ts) ?? 0),
      };
    });
    return {
      labels: sortedTs.map((ts) => formatShortTs(ts, period)),
      series: lines,
    };
  }, [countsQuery.data, period, metric, fa]);

  const stats = usersStatsQuery.data;
  const workers = workersQuery.data?.workers ?? [];

  const statusItems = [
    { key: "total", label: fa ? "کل کاربران" : "Total", value: stats?.total_users ?? 0, tone: "text-[#FDFDFD]" },
    { key: "online", label: fa ? "آنلاین" : "Online", value: stats?.online_users ?? 0, tone: "text-[#007BB5]" },
    { key: "active", label: fa ? "فعال" : "Active", value: stats?.active_users ?? 0, tone: "text-[#FDFDFD]" },
    { key: "on_hold", label: fa ? "در انتظار" : "On Hold", value: stats?.on_hold_users ?? 0, tone: "text-[#6E6E6E]" },
    { key: "limited", label: fa ? "محدود" : "Limited", value: stats?.limited_users ?? 0, tone: "text-[#F08700]" },
    { key: "expired", label: fa ? "منقضی" : "Expired", value: stats?.expired_users ?? 0, tone: "text-[#F08700]" },
    { key: "disabled", label: fa ? "غیرفعال" : "Disabled", value: stats?.disabled_users ?? 0, tone: "text-[#6E6E6E]" },
  ];

  return (
    <div className="space-y-4">
      <div className="grid grid-cols-1 lg:grid-cols-12 gap-4">
        <Card className="lg:col-span-8 p-5 space-y-4">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="flex items-center gap-2 text-sm font-medium">
              <Users className="h-4 w-4 text-[#007BB5]" strokeWidth={1.75} />
              {fa ? "تفکیک وضعیت کاربران" : "User Status Breakdown"}
            </div>
            {stats && (
              <div dir="ltr" className="flex items-center gap-3 text-xs font-mono tabular-nums text-[#6E6E6E]">
                <span>↓ {formatBytes(stats.total_down_bytes)}</span>
                <span>↑ {formatBytes(stats.total_up_bytes)}</span>
              </div>
            )}
          </div>
          {usersStatsQuery.error && <InlineAlert message={usersStatsQuery.error.message} />}
          <div className="grid grid-cols-2 sm:grid-cols-4 xl:grid-cols-7 gap-2.5">
            {statusItems.map((item) => (
              <div
                key={item.key}
                className="rounded-lg bg-[#161616] border border-[#6E6E6E]/25 px-3 py-2.5 space-y-1"
              >
                <div className="text-[11px] text-[#6E6E6E] truncate">{item.label}</div>
                <div className={`text-lg font-mono font-semibold tabular-nums ${item.tone}`}>
                  <NumberFlow value={item.value} />
                </div>
              </div>
            ))}
          </div>
        </Card>

        <Card className="lg:col-span-4 p-5 space-y-3">
          <div className="flex items-center gap-2 text-sm font-medium">
            <Activity className="h-4 w-4 text-[#007BB5]" strokeWidth={1.75} />
            {fa ? "سلامت سرویس‌های پس‌زمینه" : "Background Workers Health"}
          </div>
          {workersQuery.error && <InlineAlert message={workersQuery.error.message} />}
          <div className="space-y-2">
            {workers.map((w) => (
              <div
                key={w.name}
                className="flex items-center justify-between gap-2 rounded-lg bg-[#161616] border border-[#6E6E6E]/20 px-3 py-2 text-xs"
              >
                <div className="flex items-center gap-2 min-w-0">
                  <Badge tone={w.status === "error" ? "orange" : w.status === "ok" ? "blue" : "grey"}>
                    {w.status === "ok" ? (fa ? "سالم" : "Healthy") : w.status === "error" ? (fa ? "خطا" : "Error") : (fa ? "آماده" : "Idle")}
                  </Badge>
                  <span className="font-mono text-[#FDFDFD] truncate">{w.name}</span>
                </div>
                <span dir="ltr" className="font-mono text-[11px] text-[#6E6E6E] tabular-nums">
                  {w.last_duration_ms !== null ? `${w.last_duration_ms}ms` : "--"}
                </span>
              </div>
            ))}
          </div>
        </Card>
      </div>

      <Card className="p-5 space-y-4">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex items-center gap-2 text-sm font-medium">
            <BarChart3 className="h-4 w-4 text-[#007BB5]" strokeWidth={1.75} />
            {fa ? "روند سری‌زمانی تعداد کاربران" : "User Count Time-Series"}
          </div>
          <div className="flex flex-wrap items-center gap-2.5">
            <div className="inline-flex rounded-lg bg-[#161616] p-1 border border-[#6E6E6E]/25">
              {(
                [
                  { id: "online", label: fa ? "آنلاین" : "Online" },
                  { id: "expired", label: fa ? "منقضی" : "Expired" },
                  { id: "limited", label: fa ? "محدود" : "Limited" },
                ] as const
              ).map((tab) => {
                const active = metric === tab.id;
                return (
                  <button
                    key={tab.id}
                    type="button"
                    onClick={() => {
                      setMetric(tab.id);
                      if (tab.id !== "online") setGroupByNode(false);
                    }}
                    className="relative px-2.5 py-1 text-xs rounded-md cursor-pointer"
                  >
                    {active && (
                      <motion.div
                        layoutId="user-counts-metric-rail"
                        transition={SPRING_RAIL}
                        className="absolute inset-0 rounded-md bg-[#007BB5]"
                      />
                    )}
                    <span className={`relative z-10 ${active ? "text-[#FDFDFD]" : "text-[#FDFDFD]/70"}`}>
                      {tab.label}
                    </span>
                  </button>
                );
              })}
            </div>

            <div className="w-32">
              <AppSelect
                value={period}
                onValueChange={(v) => setPeriod(v as "minute" | "hour" | "day" | "month")}
                options={[
                  { value: "minute", label: fa ? "دقیقه‌ای" : "Minute" },
                  { value: "hour", label: fa ? "ساعتی" : "Hour" },
                  { value: "day", label: fa ? "روزانه" : "Day" },
                  { value: "month", label: fa ? "ماهانه" : "Month" },
                ]}
              />
            </div>

            {metric === "online" && (
              <label className="inline-flex items-center gap-2 text-xs text-[#FDFDFD]/80">
                <Switch checked={groupByNode} onCheckedChange={setGroupByNode} />
                <span>{fa ? "تفکیک نود" : "By Node"}</span>
              </label>
            )}

            <Badge tone="blue" className="font-mono tabular-nums">
              {fa ? "اوج دوره" : "Peak"}: {countsQuery.data?.count_during_period ?? 0}
            </Badge>
          </div>
        </div>

        <InlineAlert message={countsQuery.error?.message ?? null} />
        {countsQuery.isPending ? (
          <div className="h-[190px] rounded-lg bg-[#161616] animate-pulse" />
        ) : chartModel.labels.length === 0 ? (
          <div className="flex h-40 items-center justify-center rounded-lg bg-[#161616] border border-[#6E6E6E]/20 text-xs text-[#6E6E6E]">
            {fa
              ? "نمونه‌های سری‌زمانی هر دقیقه به‌صورت خودکار ثبت می‌شوند."
              : "Time-series user count samples are recorded automatically every minute."}
          </div>
        ) : (
          <MultiSeriesLineChart labels={chartModel.labels} series={chartModel.series} height={190} />
        )}
      </Card>
    </div>
  );
}

export function NodeAnalyticsSection({ node, fa }: { node: NodeRecord; fa: boolean }) {
  const [period, setPeriod] = useState<"minute" | "hour" | "day">("hour");

  const realtimeQuery = useQuery({
    queryKey: ["nodes-realtime-stats"],
    queryFn: analyticsApi.nodesRealtimeStats,
    refetchInterval: 10_000,
  });

  const resourceQuery = useQuery({
    queryKey: ["node-resource-stats", node.id, period],
    queryFn: () => analyticsApi.nodeResourceStats(node.id, { period }),
    refetchInterval: 30_000,
  });

  const usageQuery = useQuery({
    queryKey: ["node-usage-series", node.id, period === "minute" ? "hour" : period],
    queryFn: () =>
      analyticsApi.nodesUsageSeries({
        node_id: node.id,
        period: period === "minute" ? "hour" : period,
      }),
    refetchInterval: 30_000,
  });

  const live = realtimeQuery.data?.find((item) => item.node_id === node.id);
  const resPoints = resourceQuery.data?.points ?? [];
  const usagePoints = usageQuery.data?.series[node.id] ?? [];

  const resourceChart = useMemo(() => {
    const labels = resPoints.map((p: NodeResourcePoint) => formatShortTs(p.bucket_ts, period));
    return {
      labels,
      series: [
        { name: "CPU %", color: "#007BB5", data: resPoints.map((p) => p.cpu_percent) },
        { name: "RAM %", color: "#F08700", data: resPoints.map((p) => p.mem_usage_percent) },
      ],
    };
  }, [resPoints, period]);

  return (
    <div className="space-y-3 border-t border-[#6E6E6E]/20 pt-3">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex items-center gap-1.5 text-[11px] font-medium text-[#FDFDFD]/80">
          <Cpu className="h-3.5 w-3.5 text-[#007BB5]" strokeWidth={1.75} />
          {fa ? "تله‌متری لحظه‌ای و تاریخچه منابع نود" : "Realtime & Historical Node Telemetry"}
        </div>
        <div className="w-28">
          <AppSelect
            value={period}
            onValueChange={(v) => setPeriod(v as "minute" | "hour" | "day")}
            options={[
              { value: "minute", label: fa ? "دقیقه‌ای" : "Minute" },
              { value: "hour", label: fa ? "ساعتی" : "Hour" },
              { value: "day", label: fa ? "روزانه" : "Day" },
            ]}
          />
        </div>
      </div>

      {live && (
        <div className="grid grid-cols-2 sm:grid-cols-4 gap-2 text-[11px]">
          <div className="rounded-lg bg-[#161616] border border-[#6E6E6E]/20 px-2.5 py-2">
            <div className="text-[#6E6E6E]">CPU</div>
            <div dir="ltr" className="font-mono font-medium text-[#FDFDFD] tabular-nums">
              {live.cpu_percent.toFixed(1)}% {live.cpu_cores > 0 ? `(${live.cpu_cores}c)` : ""}
            </div>
          </div>
          <div className="rounded-lg bg-[#161616] border border-[#6E6E6E]/20 px-2.5 py-2">
            <div className="text-[#6E6E6E]">RAM</div>
            <div dir="ltr" className="font-mono font-medium text-[#FDFDFD] tabular-nums">
              {formatBytes(live.mem_used_bytes)}
              {live.mem_total_bytes > 0 ? ` / ${formatBytes(live.mem_total_bytes)}` : ""}
            </div>
          </div>
          <div className="rounded-lg bg-[#161616] border border-[#6E6E6E]/20 px-2.5 py-2">
            <div className="text-[#6E6E6E]">{fa ? "پهنای باند" : "Bandwidth"}</div>
            <div dir="ltr" className="font-mono font-medium text-[#007BB5] tabular-nums">
              ↓{formatBytes(live.rx_bps)}/s ↑{formatBytes(live.tx_bps)}/s
            </div>
          </div>
          <div className="rounded-lg bg-[#161616] border border-[#6E6E6E]/20 px-2.5 py-2">
            <div className="text-[#6E6E6E]">{fa ? "آپتایم" : "Uptime"}</div>
            <div dir="ltr" className="font-mono font-medium text-[#FDFDFD] tabular-nums">
              {live.uptime_secs > 0 ? formatUptime(live.uptime_secs) : "--"}
            </div>
          </div>
        </div>
      )}

      {resPoints.length > 0 && (
        <div className="rounded-lg bg-[#161616] border border-[#6E6E6E]/20 p-3 space-y-1.5">
          <div className="text-[11px] text-[#FDFDFD]/70">
            {fa ? "تاریخچه مصرف CPU و RAM" : "CPU & RAM History"}
          </div>
          <MultiSeriesLineChart
            labels={resourceChart.labels}
            series={resourceChart.series}
            height={150}
            unit="%"
          />
        </div>
      )}

      {usagePoints.length > 0 && (
        <div className="rounded-lg bg-[#161616] border border-[#6E6E6E]/20 p-3 space-y-1.5">
          <div className="text-[11px] text-[#FDFDFD]/70">
            {fa ? "تاریخچه ترافیک نود" : "Node Traffic History"}
          </div>
          <TrafficRollupChart
            points={usagePoints}
            height={140}
            granularity={period === "day" ? "day" : "hour"}
          />
        </div>
      )}
    </div>
  );
}

export function UserOnlineIpsSection({ userId, fa }: { userId: string; fa: boolean }) {
  const query = useQuery({
    queryKey: ["user-online-ips", userId],
    queryFn: () => analyticsApi.userOnlineIps(userId),
    refetchInterval: 10_000,
  });

  return (
    <div className="rounded-xl bg-[#161616] border border-[#6E6E6E]/25 p-3.5 space-y-2.5">
      <div className="flex items-center justify-between gap-2">
        <div className="flex items-center gap-2 text-xs font-medium text-[#FDFDFD]">
          <Globe className="h-3.5 w-3.5 text-[#007BB5]" strokeWidth={1.75} />
          <span>{fa ? "IPهای آنلاین لحظه‌ای به تفکیک نود" : "Live Online IPs By Node"}</span>
          <Badge tone={query.data && query.data.total_ips > 0 ? "blue" : "grey"} className="font-mono">
            {query.data?.total_ips ?? 0}
          </Badge>
        </div>
        <Button
          size="icon"
          variant="ghost"
          type="button"
          onClick={() => void query.refetch()}
          title={fa ? "به‌روزرسانی" : "Refresh"}
        >
          <RefreshCw className={`h-3.5 w-3.5 ${query.isFetching ? "animate-spin" : ""}`} />
        </Button>
      </div>
      <InlineAlert message={query.error?.message ?? null} />
      {query.isPending ? (
        <div className="h-10 rounded-lg bg-[#242424] animate-pulse" />
      ) : !(query.data?.nodes.length) ? (
        <div className="text-xs text-[#6E6E6E]">
          {fa ? "در حال حاضر هیچ IP فعالی برای این کاربر گزارش نشده است." : "No active IP addresses reported for this user."}
        </div>
      ) : (
        <div className="space-y-2">
          {query.data.nodes.map((entry) => (
            <div
              key={entry.node_id}
              className="flex flex-wrap items-center justify-between gap-2 rounded-lg bg-[#242424] px-3 py-2 border border-[#6E6E6E]/20"
            >
              <span className="inline-flex items-center gap-1.5 text-xs text-[#FDFDFD]/85">
                <Server className="h-3 w-3 text-[#007BB5]" strokeWidth={1.75} />
                {entry.node_name}
              </span>
              <div className="flex flex-wrap gap-1.5" dir="ltr">
                {entry.ips.map((ip) => (
                  <Badge key={ip} tone="blue" className="font-mono text-[11px]">
                    {ip}
                  </Badge>
                ))}
              </div>
            </div>
          ))}
        </div>
      )}
    </div>
  );
}

export function AdminUsageDrawer({
  admin,
  canReset,
  onClose,
}: {
  admin: AdminView | null;
  canReset: boolean;
  onClose: () => void;
}) {
  const { locale } = useI18n();
  const fa = locale === "fa";
  const queryClient = useQueryClient();
  const [period, setPeriod] = useState<"hour" | "day" | "month">("day");
  const [resetting, setResetting] = useState(false);

  const usageQuery = useQuery({
    queryKey: ["admin-usage", admin?.id, period],
    queryFn: () => analyticsApi.adminUsage(admin!.id, { period }),
    enabled: Boolean(admin),
  });

  const handleReset = async () => {
    if (!admin || resetting) return;
    setResetting(true);
    try {
      await analyticsApi.resetAdminUsage(admin.id);
      await Promise.all([
        queryClient.invalidateQueries({ queryKey: ["admins"] }),
        queryClient.invalidateQueries({ queryKey: ["admin-usage", admin.id] }),
      ]);
      toast.success(fa ? "مصرف جاری ادمین صفر شد (مصرف کل حفظ شد)." : "Admin current usage reset; lifetime traffic preserved.");
    } catch (err) {
      toast.error(err instanceof Error ? err.message : "Reset failed");
    } finally {
      setResetting(false);
    }
  };

  const data = usageQuery.data;

  return (
    <Drawer.Root
      open={Boolean(admin)}
      onOpenChange={(open) => {
        if (!open) onClose();
      }}
      direction={fa ? "left" : "right"}
    >
      <Drawer.Portal>
        <Drawer.Overlay className="fixed inset-0 bg-[#161616]/80 backdrop-blur-sm z-40" />
        <Drawer.Content className="fixed top-0 bottom-0 end-0 w-full max-w-lg bg-[#242424] border-s border-[#6E6E6E]/35 p-6 z-50 flex flex-col gap-4 overflow-y-auto overflow-x-hidden text-[#FDFDFD]">
          {admin && (
            <>
              <div className="flex items-center justify-between gap-2">
                <div>
                  <Drawer.Title className="text-base font-semibold">
                    {fa ? `آمار مصرف ادمین: ${admin.username}` : `Admin Usage: ${admin.username}`}
                  </Drawer.Title>
                  <Drawer.Description className="text-xs text-[#6E6E6E]">
                    {fa
                      ? "تفکیک مصرف دوره جاری و مصرف کل تجمعی کاربران تحت مالکیت"
                      : "Current and lifetime aggregated traffic of owned users"}
                  </Drawer.Description>
                </div>
                <Button size="icon" variant="ghost" onClick={onClose}>
                  <X className="h-4 w-4" />
                </Button>
              </div>

              <div className="grid grid-cols-2 gap-3">
                <div className="rounded-xl bg-[#161616] border border-[#6E6E6E]/25 p-3.5 space-y-1">
                  <div className="text-[11px] text-[#6E6E6E]">{fa ? "مصرف جاری" : "Current Usage"}</div>
                  <div dir="ltr" className="text-lg font-mono font-semibold text-[#007BB5] tabular-nums">
                    {formatBytes(data?.used_traffic_bytes ?? admin.used_traffic_bytes ?? 0)}
                  </div>
                </div>
                <div className="rounded-xl bg-[#161616] border border-[#6E6E6E]/25 p-3.5 space-y-1">
                  <div className="text-[11px] text-[#6E6E6E]">{fa ? "مصرف کل (Lifetime)" : "Lifetime Usage"}</div>
                  <div dir="ltr" className="text-lg font-mono font-semibold text-[#FDFDFD] tabular-nums">
                    {formatBytes(data?.lifetime_used_traffic_bytes ?? admin.lifetime_used_traffic_bytes ?? 0)}
                  </div>
                </div>
              </div>

              <div className="flex flex-wrap items-center justify-between gap-2">
                <div className="w-36">
                  <AppSelect
                    value={period}
                    onValueChange={(v) => setPeriod(v as "hour" | "day" | "month")}
                    options={[
                      { value: "hour", label: fa ? "ساعتی (۲۴ ساعت)" : "Hourly (24h)" },
                      { value: "day", label: fa ? "روزانه (۳۰ روز)" : "Daily (30d)" },
                      { value: "month", label: fa ? "ماهانه (۱ سال)" : "Monthly (1y)" },
                    ]}
                  />
                </div>
                {canReset && (
                  <Button size="sm" variant="danger" disabled={resetting} onClick={() => void handleReset()}>
                    <RotateCcw className="h-3.5 w-3.5" />
                    {fa ? "ریست مصرف جاری" : "Reset Current Usage"}
                  </Button>
                )}
              </div>

              <InlineAlert message={usageQuery.error?.message ?? null} />
              {usageQuery.isPending ? (
                <div className="h-[200px] rounded-xl bg-[#161616] animate-pulse" />
              ) : !(data?.points.length) ? (
                <div className="flex h-44 items-center justify-center rounded-xl bg-[#161616] border border-[#6E6E6E]/20 text-xs text-[#6E6E6E]">
                  {fa ? "در این بازه مصرفی برای کاربران این ادمین ثبت نشده است." : "No traffic recorded for this admin's users in this range."}
                </div>
              ) : (
                <div className="rounded-xl bg-[#161616] border border-[#6E6E6E]/25 p-3">
                  <TrafficRollupChart
                    points={data.points}
                    height={200}
                    granularity={period === "hour" ? "hour" : "day"}
                  />
                </div>
              )}
            </>
          )}
        </Drawer.Content>
      </Drawer.Portal>
    </Drawer.Root>
  );
}

function parseOptionalDays(raw: string): number | null {
  const trimmed = raw.trim();
  if (!trimmed) return null;
  const num = Number(trimmed);
  if (!Number.isFinite(num) || num < 0) return null;
  return Math.floor(num);
}

export function CleanupSettingsCard() {
  const { locale } = useI18n();
  const fa = locale === "fa";
  const queryClient = useQueryClient();

  const settingsQuery = useQuery({
    queryKey: ["cleanup-settings"],
    queryFn: analyticsApi.getCleanupSettings,
  });

  const [expiredDays, setExpiredDays] = useState("");
  const [includeLimited, setIncludeLimited] = useState(false);
  const [usageDays, setUsageDays] = useState("90");
  const [nodeStatsDays, setNodeStatsDays] = useState("30");
  const [rollupHourly, setRollupHourly] = useState("7");
  const [rollupHalfDay, setRollupHalfDay] = useState("30");
  const [rollupDaily, setRollupDaily] = useState("90");
  const [cleanChartOnReset, setCleanChartOnReset] = useState(false);
  const [recordNodeStats, setRecordNodeStats] = useState(true);
  const [saving, setSaving] = useState(false);
  const [running, setRunning] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [lastReport, setLastReport] = useState<CleanupRunReport | null>(null);

  useEffect(() => {
    const s = settingsQuery.data;
    if (!s) return;
    setExpiredDays(s.expired_users_retention_days === null ? "" : String(s.expired_users_retention_days));
    setIncludeLimited(s.include_limited_users);
    setUsageDays(s.usage_history_retention_days === null ? "" : String(s.usage_history_retention_days));
    setNodeStatsDays(s.node_stats_retention_days === null ? "" : String(s.node_stats_retention_days));
    setRollupHourly(s.usage_rollup_hourly_after_days === null ? "" : String(s.usage_rollup_hourly_after_days));
    setRollupHalfDay(s.usage_rollup_half_day_after_days === null ? "" : String(s.usage_rollup_half_day_after_days));
    setRollupDaily(s.usage_rollup_daily_after_days === null ? "" : String(s.usage_rollup_daily_after_days));
    setCleanChartOnReset(s.reset_usage_clean_chart_data);
    setRecordNodeStats(s.record_node_stats);
  }, [settingsQuery.data]);

  const handleSave = async () => {
    setError(null);
    setSaving(true);
    try {
      const payload: CleanupSettings = {
        expired_users_retention_days: parseOptionalDays(expiredDays),
        include_limited_users: includeLimited,
        usage_history_retention_days: parseOptionalDays(usageDays),
        node_stats_retention_days: parseOptionalDays(nodeStatsDays),
        usage_rollup_hourly_after_days: parseOptionalDays(rollupHourly),
        usage_rollup_half_day_after_days: parseOptionalDays(rollupHalfDay),
        usage_rollup_daily_after_days: parseOptionalDays(rollupDaily),
        reset_usage_clean_chart_data: cleanChartOnReset,
        record_node_stats: recordNodeStats,
      };
      await analyticsApi.updateCleanupSettings(payload);
      await queryClient.invalidateQueries({ queryKey: ["cleanup-settings"] });
      toast.success(fa ? "تنظیمات نگهداری و Rollup ذخیره شد." : "Retention and rollup settings saved.");
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to save cleanup settings");
    } finally {
      setSaving(false);
    }
  };

  const handleRunNow = async () => {
    setError(null);
    setRunning(true);
    try {
      const report = await analyticsApi.runCleanupNow();
      setLastReport(report);
      toast.success(
        fa
          ? `پاکسازی انجام شد (کاربر: ${report.deleted_users}، Rollup: ${report.rolled_up_rows})`
          : `Cleanup complete (users: ${report.deleted_users}, rolled up: ${report.rolled_up_rows})`,
      );
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to run cleanup");
    } finally {
      setRunning(false);
    }
  };

  return (
    <Card className="p-5 space-y-4">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex items-center gap-2 text-sm font-medium">
          <Database className="h-4 w-4 text-[#007BB5]" strokeWidth={1.75} />
          {fa ? "نگهداری آمار، Rollup پلکانی و پاکسازی خودکار" : "Analytics Retention, Rollup & Auto-Cleanup"}
        </div>
        <div className="flex items-center gap-2">
          <Button type="button" size="sm" variant="secondary" disabled={running} onClick={() => void handleRunNow()}>
            <Play className="h-3.5 w-3.5" />
            {running ? (fa ? "در حال اجرا..." : "Running...") : (fa ? "اجرای دستی پاکسازی" : "Run Cleanup Now")}
          </Button>
          <Button type="button" size="sm" disabled={saving} onClick={() => void handleSave()}>
            <Save className="h-3.5 w-3.5" />
            {saving ? (fa ? "در حال ذخیره..." : "Saving...") : (fa ? "ذخیره نگهداری" : "Save Retention")}
          </Button>
        </div>
      </div>

      <InlineAlert message={error ?? settingsQuery.error?.message ?? null} />

      <div className="grid grid-cols-1 sm:grid-cols-3 gap-3">
        <div className="space-y-1.5">
          <label className="text-xs text-[#FDFDFD]/75">
            {fa ? "حذف کاربران منقضی پس از (روز)" : "Delete Expired Users After (Days)"}
          </label>
          <Input
            type="number"
            min={0}
            max={36500}
            dir="ltr"
            value={expiredDays}
            onChange={(e) => setExpiredDays(e.target.value)}
            placeholder={fa ? "خالی = نگهداری دائمی" : "Empty = Keep Forever"}
            className="font-mono"
          />
        </div>
        <div className="space-y-1.5">
          <label className="text-xs text-[#FDFDFD]/75">
            {fa ? "نگهداری تاریخچه مصرف (روز)" : "Usage History Retention (Days)"}
          </label>
          <Input
            type="number"
            min={1}
            max={36500}
            dir="ltr"
            value={usageDays}
            onChange={(e) => setUsageDays(e.target.value)}
            placeholder="90"
            className="font-mono"
          />
        </div>
        <div className="space-y-1.5">
          <label className="text-xs text-[#FDFDFD]/75">
            {fa ? "نگهداری آمار منابع نود (روز)" : "Node Resource Stats Retention (Days)"}
          </label>
          <Input
            type="number"
            min={1}
            max={36500}
            dir="ltr"
            value={nodeStatsDays}
            onChange={(e) => setNodeStatsDays(e.target.value)}
            placeholder="30"
            className="font-mono"
          />
        </div>
      </div>

      <div className="grid grid-cols-1 sm:grid-cols-3 gap-3">
        <div className="space-y-1.5">
          <label className="text-xs text-[#FDFDFD]/75">
            {fa ? "تجمیع ساعتی پس از (روز)" : "Rollup To Hourly After (Days)"}
          </label>
          <Input
            type="number"
            min={1}
            max={36500}
            dir="ltr"
            value={rollupHourly}
            onChange={(e) => setRollupHourly(e.target.value)}
            placeholder="7"
            className="font-mono"
          />
        </div>
        <div className="space-y-1.5">
          <label className="text-xs text-[#FDFDFD]/75">
            {fa ? "تجمیع ۱۲ ساعته پس از (روز)" : "Rollup To 12-Hour After (Days)"}
          </label>
          <Input
            type="number"
            min={1}
            max={36500}
            dir="ltr"
            value={rollupHalfDay}
            onChange={(e) => setRollupHalfDay(e.target.value)}
            placeholder="30"
            className="font-mono"
          />
        </div>
        <div className="space-y-1.5">
          <label className="text-xs text-[#FDFDFD]/75">
            {fa ? "تجمیع روزانه پس از (روز)" : "Rollup To Daily After (Days)"}
          </label>
          <Input
            type="number"
            min={1}
            max={36500}
            dir="ltr"
            value={rollupDaily}
            onChange={(e) => setRollupDaily(e.target.value)}
            placeholder="90"
            className="font-mono"
          />
        </div>
      </div>

      <div className="grid grid-cols-1 sm:grid-cols-3 gap-3 pt-1">
        <label className="flex items-center justify-between gap-3 rounded-lg bg-[#161616] border border-[#6E6E6E]/20 px-3 py-2.5 text-xs">
          <span className="text-[#FDFDFD]/85">{fa ? "شامل کاربران محدود (Limited)" : "Include Limited Users"}</span>
          <Switch checked={includeLimited} onCheckedChange={setIncludeLimited} />
        </label>
        <label className="flex items-center justify-between gap-3 rounded-lg bg-[#161616] border border-[#6E6E6E]/20 px-3 py-2.5 text-xs">
          <span className="text-[#FDFDFD]/85">{fa ? "پاک کردن نمودار هنگام ریست مصرف" : "Clean Chart On Usage Reset"}</span>
          <Switch checked={cleanChartOnReset} onCheckedChange={setCleanChartOnReset} />
        </label>
        <label className="flex items-center justify-between gap-3 rounded-lg bg-[#161616] border border-[#6E6E6E]/20 px-3 py-2.5 text-xs">
          <span className="text-[#FDFDFD]/85">{fa ? "ثبت سری‌زمانی منابع نودها" : "Record Node Resource Stats"}</span>
          <Switch checked={recordNodeStats} onCheckedChange={setRecordNodeStats} />
        </label>
      </div>

      {lastReport && (
        <div
          dir="ltr"
          className="rounded-lg bg-[#161616] border border-[#007BB5]/40 px-3 py-2 text-[11px] font-mono text-[#FDFDFD]/85 flex flex-wrap gap-3 tabular-nums"
        >
          <span>users_deleted={lastReport.deleted_users}</span>
          <span>rolled_up={lastReport.rolled_up_rows}</span>
          <span>history_deleted={lastReport.deleted_user_history_rows}</span>
          <span>rollups_deleted={lastReport.deleted_rollup_rows}</span>
          <span>node_stats_deleted={lastReport.deleted_node_stats_rows}</span>
        </div>
      )}
    </Card>
  );
}

export function PublicPortalUsageCard({ token }: { token: string }) {
  const { locale } = useI18n();
  const fa = locale === "fa";
  const [range, setRange] = useState<"24h" | "7d" | "30d">("24h");

  const usageQuery = useQuery({
    queryKey: ["public-sub-usage", token, range],
    queryFn: () => analyticsApi.publicSubUsage(token, range),
    enabled: Boolean(token),
  });

  const totals = useMemo(() => {
    const pts = usageQuery.data ?? [];
    let up = 0;
    let down = 0;
    for (const pt of pts) {
      up += pt.bytes_up;
      down += pt.bytes_down;
    }
    return { up, down, total: up + down };
  }, [usageQuery.data]);

  return (
    <Card className="p-5 space-y-4">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex items-center gap-2 text-sm font-medium">
          <BarChart3 className="h-4 w-4 text-[#007BB5]" strokeWidth={1.75} />
          {fa ? "تاریخچه مصرف اشتراک" : "Subscription Usage History"}
        </div>
        <div className="flex flex-wrap items-center gap-3">
          <div className="inline-flex rounded-lg bg-[#161616] p-1 border border-[#6E6E6E]/25">
            {(["24h", "7d", "30d"] as const).map((opt) => {
              const active = range === opt;
              return (
                <button
                  key={opt}
                  type="button"
                  onClick={() => setRange(opt)}
                  className="relative px-2.5 py-1 text-xs font-mono rounded-md cursor-pointer"
                >
                  {active && (
                    <motion.div
                      layoutId="public-usage-range"
                      transition={SPRING_RAIL}
                      className="absolute inset-0 rounded-md bg-[#007BB5]"
                    />
                  )}
                  <span className={`relative z-10 ${active ? "text-[#FDFDFD]" : "text-[#FDFDFD]/70"}`}>
                    {opt}
                  </span>
                </button>
              );
            })}
          </div>
          <div dir="ltr" className="text-xs font-mono tabular-nums text-[#6E6E6E] flex items-center gap-2.5">
            <span className="text-[#007BB5]">↓ {formatBytes(totals.down)}</span>
            <span>↑ {formatBytes(totals.up)}</span>
          </div>
        </div>
      </div>

      <InlineAlert message={usageQuery.error?.message ?? null} />
      {usageQuery.isPending ? (
        <div className="h-[180px] rounded-lg bg-[#161616] animate-pulse" />
      ) : totals.total === 0 ? (
        <div className="flex h-36 items-center justify-center rounded-lg bg-[#161616] border border-[#6E6E6E]/20 text-xs text-[#6E6E6E]">
          {fa ? "در این بازه مصرفی ثبت نشده است." : "No traffic recorded in this window."}
        </div>
      ) : (
        <TrafficRollupChart
          points={usageQuery.data ?? []}
          height={180}
          granularity={range === "24h" ? "hour" : "day"}
        />
      )}
    </Card>
  );
}
