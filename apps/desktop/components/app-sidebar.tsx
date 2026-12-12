"use client"

import Link from "next/link"
import { usePathname } from "next/navigation"
import { useMemo } from "react"
import {
  ArrowDownToLineIcon,
  CircleCheckIcon,
  CircleDashedIcon,
  ClockIcon,
  ListIcon,
  ListOrderedIcon,
  PlayIcon,
  SettingsIcon,
  SquareIcon,
  type LucideIcon,
} from "lucide-react"

import {
  Sidebar,
  SidebarContent,
  SidebarFooter,
  SidebarGroup,
  SidebarGroupAction,
  SidebarGroupContent,
  SidebarGroupLabel,
  SidebarHeader,
  SidebarMenu,
  SidebarMenuAction,
  SidebarMenuBadge,
  SidebarMenuButton,
  SidebarMenuItem,
} from "@mydm/ui/components/sidebar"
import { actions } from "@/lib/actions"
import { t, type I18nKey } from "@/lib/i18n"
import { matchesFilter, useDownloads, type Filter } from "@/stores/downloads"
import { CATEGORIES, CATEGORY_ICONS } from "./category-icon"

const VIEWS: { key: I18nKey; filter: Filter; icon: LucideIcon }[] = [
  { key: "nav.all", filter: { kind: "all" }, icon: ListIcon },
  {
    key: "nav.downloading",
    filter: { kind: "downloading" },
    icon: ArrowDownToLineIcon,
  },
  {
    key: "nav.completed",
    filter: { kind: "completed" },
    icon: CircleCheckIcon,
  },
  {
    key: "nav.unfinished",
    filter: { kind: "unfinished" },
    icon: CircleDashedIcon,
  },
  { key: "nav.queued", filter: { kind: "queued" }, icon: ClockIcon },
]

function same(a: Filter, b: Filter) {
  return JSON.stringify(a) === JSON.stringify(b)
}

export function AppSidebar() {
  const { downloads, queues, filter, setFilter, setQueuesOpen } = useDownloads()
  const pathname = usePathname()
  const onHome = pathname === "/" || pathname === ""
  const list = useMemo(() => Object.values(downloads), [downloads])
  const count = (f: Filter) =>
    list.filter((d) => matchesFilter(d, f, queues)).length

  const item = (label: string, f: Filter, Icon: LucideIcon) => (
    <SidebarMenuItem key={label}>
      <SidebarMenuButton
        asChild
        isActive={onHome && same(filter, f)}
        tooltip={label}
      >
        <Link href="/" onClick={() => setFilter(f)}>
          <Icon />
          <span>{label}</span>
        </Link>
      </SidebarMenuButton>
      <SidebarMenuBadge>{count(f) || ""}</SidebarMenuBadge>
    </SidebarMenuItem>
  )

  return (
    <Sidebar collapsible="icon">
      <SidebarHeader
        data-tauri-drag-region
        className="h-10 justify-center border-b"
      >
        <div
          data-tauri-drag-region
          className="flex items-center gap-2 px-1 font-heading font-semibold macos:pl-20 macos:group-data-[collapsible=icon]:hidden"
        >
          <span className="flex size-6 shrink-0 items-center justify-center rounded-md bg-primary text-primary-foreground">
            <ArrowDownToLineIcon className="size-4" />
          </span>
          <span className="truncate group-data-[collapsible=icon]:hidden">
            {t("appName")}
          </span>
        </div>
      </SidebarHeader>
      <SidebarContent>
        <SidebarGroup>
          <SidebarGroupContent>
            <SidebarMenu>
              {VIEWS.map((v) => item(t(v.key), v.filter, v.icon))}
            </SidebarMenu>
          </SidebarGroupContent>
        </SidebarGroup>
        <SidebarGroup>
          <SidebarGroupLabel>{t("nav.categories")}</SidebarGroupLabel>
          <SidebarGroupContent>
            <SidebarMenu>
              {CATEGORIES.map((c) =>
                item(
                  t(`cat.${c}` as I18nKey),
                  { kind: "category", category: c },
                  CATEGORY_ICONS[c]
                )
              )}
            </SidebarMenu>
          </SidebarGroupContent>
        </SidebarGroup>
        <SidebarGroup>
          <SidebarGroupLabel>{t("nav.queues")}</SidebarGroupLabel>
          <SidebarGroupAction
            title="Manage queues"
            onClick={() => setQueuesOpen(true)}
          >
            <ListOrderedIcon />
            <span className="sr-only">Manage queues</span>
          </SidebarGroupAction>
          <SidebarGroupContent>
            <SidebarMenu>
              {queues.map((q) => (
                <SidebarMenuItem key={q.id}>
                  <SidebarMenuButton
                    asChild
                    isActive={
                      onHome && same(filter, { kind: "queue", id: q.id })
                    }
                    tooltip={q.name}
                  >
                    <Link
                      href="/"
                      onClick={() => setFilter({ kind: "queue", id: q.id })}
                    >
                      <ListOrderedIcon />
                      <span>{q.name}</span>
                    </Link>
                  </SidebarMenuButton>
                  <SidebarMenuAction
                    showOnHover={!q.running}
                    title={q.running ? "Stop queue" : "Start queue"}
                    onClick={() =>
                      q.running
                        ? actions.stopQueue(q.id)
                        : actions.startQueue(q.id)
                    }
                  >
                    {q.running ? <SquareIcon /> : <PlayIcon />}
                  </SidebarMenuAction>
                </SidebarMenuItem>
              ))}
            </SidebarMenu>
          </SidebarGroupContent>
        </SidebarGroup>
      </SidebarContent>
      <SidebarFooter>
        <SidebarMenu>
          <SidebarMenuItem>
            <SidebarMenuButton
              asChild
              isActive={pathname.startsWith("/settings")}
              tooltip={t("tb.settings")}
            >
              <Link href="/settings">
                <SettingsIcon />
                <span>{t("tb.settings")}</span>
              </Link>
            </SidebarMenuButton>
          </SidebarMenuItem>
        </SidebarMenu>
      </SidebarFooter>
    </Sidebar>
  )
}
