<script lang="ts">
  import {
    AlertTriangle,
    Calendar,
    ChevronLeft,
    ChevronRight,
    ListTodo,
    Menu,
    RefreshCw,
    Rows3,
    Search,
    Settings,
    WifiOff,
  } from 'lucide-svelte';
  import { appStore } from '../lib/stores/app.svelte';
  import { fmt, getWeekDates, i18n } from '../lib/i18n.svelte';
  import type { CalendarView } from '../lib/types';

  interface Props {
    onOpenPalette: () => void;
    onOpenSettings: () => void;
    onToggleLeftSidebar: () => void;
    onToggleTasks: () => void;
  }

  let { onOpenPalette, onOpenSettings, onToggleLeftSidebar, onToggleTasks }: Props = $props();

  const d = $derived(i18n.dict);

  const periodTitle = $derived.by(() => {
    const anchor = appStore.selectedDate;
    const months = d.months.long;
    const shortMonths = d.months.short;
    if (appStore.currentView === 'day') {
      return `${anchor.getDate()} ${months[anchor.getMonth()]} ${anchor.getFullYear()}`;
    }
    if (appStore.currentView === 'week') {
      const days = getWeekDates(anchor, appStore.settings.weekStartsOn);
      const first = days[0];
      const last = days[6];
      if (first.getMonth() === last.getMonth()) {
        return `${months[first.getMonth()]} ${first.getFullYear()}`;
      }
      if (first.getFullYear() === last.getFullYear()) {
        return `${shortMonths[first.getMonth()]} – ${shortMonths[last.getMonth()]} ${first.getFullYear()}`;
      }
      return `${shortMonths[first.getMonth()]} ${first.getFullYear()} – ${shortMonths[last.getMonth()]} ${last.getFullYear()}`;
    }
    return `${months[anchor.getMonth()]} ${anchor.getFullYear()}`;
  });

  const viewOptions: { id: CalendarView; label: () => string; keyHint: string }[] = [
    { id: 'day', label: () => d.topbar.viewDay, keyHint: 'D' },
    { id: 'week', label: () => d.topbar.viewWeek, keyHint: 'W' },
    { id: 'month', label: () => d.topbar.viewMonth, keyHint: 'M' },
    { id: 'agenda', label: () => d.topbar.viewAgenda, keyHint: 'A' },
  ];

  function toggleDensity() {
    const next = appStore.settings.density === 'comfortable' ? 'compact' : 'comfortable';
    void appStore.updateSettings({ density: next });
  }
</script>

<header
  class="flex h-14 shrink-0 items-center justify-between gap-2 border-b px-3 select-none"
  style="background-color: var(--bg-surface); border-color: var(--border-subtle);"
>
  <!-- Left: Sidebar toggle, Brand, Today, Nav, Period Title -->
  <div class="flex min-w-0 items-center gap-1.5 sm:gap-2">
    <button
      type="button"
      onclick={onToggleLeftSidebar}
      title={d.topbar.toggleSidebar}
      aria-label={d.topbar.toggleSidebar}
      class="gm3-pressable gm3-hover-surface flex h-9 w-9 shrink-0 items-center justify-center rounded-full"
      style="color: var(--text-secondary);"
    >
      <Menu size={19} />
    </button>

    <div class="mr-1 hidden items-center gap-2 sm:flex">
      <span
        class="flex h-7 w-7 items-center justify-center rounded-lg"
        style="background-color: var(--accent-container); color: var(--on-accent-container);"
      >
        <Calendar size={16} />
      </span>
      <span
        class="text-[17px] font-semibold tracking-tight"
        style="color: var(--text-primary);"
      >
        {d.appName}
      </span>
    </div>

    <button
      type="button"
      onclick={() => appStore.jumpToday()}
      title="T"
      class="gm3-pressable gm3-hover-surface instant-surface h-8 shrink-0 rounded-full border px-3.5 text-[13px] font-medium"
      style="border-color: var(--border-subtle); color: var(--text-primary); background-color: var(--bg-elevated);"
    >
      {d.common.today}
    </button>

    <div class="flex items-center">
      <button
        type="button"
        onclick={() => appStore.stepPeriod(-1)}
        title={d.topbar.prevPeriod}
        aria-label={d.topbar.prevPeriod}
        class="gm3-pressable gm3-hover-surface instant-surface flex h-8 w-8 items-center justify-center rounded-full"
        style="color: var(--text-secondary);"
      >
        <ChevronLeft size={18} />
      </button>
      <button
        type="button"
        onclick={() => appStore.stepPeriod(1)}
        title={d.topbar.nextPeriod}
        aria-label={d.topbar.nextPeriod}
        class="gm3-pressable gm3-hover-surface instant-surface flex h-8 w-8 items-center justify-center rounded-full"
        style="color: var(--text-secondary);"
      >
        <ChevronRight size={18} />
      </button>
    </div>

    <h1
      class="tabular-nums truncate text-[17px] font-medium sm:text-[19px]"
      style="color: var(--text-primary);"
    >
      {periodTitle}
    </h1>
  </div>

  <!-- Right: Ctrl+K, Sync & Conflict Badge, View Switcher, Density, Tasks, Settings -->
  <div class="flex shrink-0 items-center gap-1.5">
    <button
      type="button"
      onclick={onOpenPalette}
      title={d.topbar.searchShortcut}
      class="gm3-pressable gm3-hover-surface instant-surface flex h-8 items-center gap-2 rounded-full border px-2.5 text-[12px]"
      style="border-color: var(--border-subtle); background-color: var(--bg-elevated); color: var(--text-muted);"
    >
      <Search size={14} />
      <span class="hidden md:inline">{d.common.search}</span>
      <kbd
        class="hidden rounded px-1.5 py-0.5 text-[11px] font-medium lg:inline"
        style="background-color: var(--bg-surface); color: var(--text-secondary);"
      >
        Ctrl+K
      </kbd>
    </button>

    <!-- Open Conflicts Badge -->
    {#if appStore.openConflicts.length > 0}
      <button
        type="button"
        onclick={onOpenSettings}
        class="gm3-pressable tabular-nums flex h-8 items-center gap-1.5 rounded-full border px-2.5 text-[12px] font-medium"
        style="background-color: var(--warning-bg); border-color: var(--warning-border); color: var(--warning);"
      >
        <AlertTriangle size={14} />
        <span>{fmt(d.topbar.openConflicts, { n: appStore.openConflicts.length })}</span>
      </button>
    {/if}

    <!-- Sync Status Button -->
    <button
      type="button"
      onclick={() => appStore.syncNow()}
      title={d.topbar.syncNow}
      aria-label={d.topbar.syncNow}
      class="gm3-pressable gm3-hover-surface flex h-8 items-center gap-1.5 rounded-full px-2.5 text-[12px]"
      style="color: {appStore.sync.state === 'error'
        ? 'var(--danger)'
        : appStore.sync.state === 'offline'
          ? 'var(--warning)'
          : 'var(--text-secondary)'};"
    >
      {#if appStore.sync.state === 'offline'}
        <WifiOff size={15} />
      {:else if appStore.sync.state === 'error'}
        <AlertTriangle size={15} />
      {:else}
        <RefreshCw
          size={15}
          class={appStore.sync.state === 'syncing' && appStore.settings.animationMode !== 'off'
            ? 'gm3-sync-spin'
            : ''}
        />
      {/if}
      <span class="hidden xl:inline">
        {appStore.sync.state === 'syncing'
          ? d.topbar.syncSyncing
          : appStore.sync.state === 'offline'
            ? d.topbar.syncOffline
            : appStore.sync.state === 'error'
              ? d.topbar.syncError
              : d.topbar.syncIdle}
      </span>
      {#if appStore.sync.pendingQueueCount > 0}
        <span
          class="tabular-nums rounded-full px-1.5 py-0.2 text-[11px] font-medium"
          style="background-color: var(--accent-container); color: var(--on-accent-container);"
        >
          {appStore.sync.pendingQueueCount}
        </span>
      {/if}
    </button>

    <!-- View Selector Segmented Control -->
    <div
      role="tablist"
      aria-label="Calendar view"
      class="hidden items-center rounded-full border p-0.5 sm:flex"
      style="border-color: var(--border-subtle); background-color: var(--bg-elevated);"
    >
      {#each viewOptions as opt (opt.id)}
        {@const active = appStore.currentView === opt.id}
        <button
          type="button"
          role="tab"
          aria-selected={active}
          title={`${opt.label()} (${opt.keyHint})`}
          onclick={() => appStore.setView(opt.id)}
          class="gm3-pressable instant-surface h-7 rounded-full px-2.5 text-[12px] font-medium"
          style={active
            ? 'background-color: var(--accent-container); color: var(--on-accent-container);'
            : 'color: var(--text-secondary);'}
        >
          {opt.label()}
        </button>
      {/each}
    </div>

    <!-- Compact select on very narrow windows -->
    <select
      aria-label="Calendar view"
      value={appStore.currentView}
      onchange={(e) => appStore.setView(e.currentTarget.value as CalendarView)}
      class="h-8 rounded-full border px-2 text-[12px] font-medium sm:hidden"
      style="border-color: var(--border-subtle); background-color: var(--bg-elevated); color: var(--text-primary);"
    >
      {#each viewOptions as opt (opt.id)}
        <option value={opt.id}>{opt.label()}</option>
      {/each}
    </select>

    <!-- Density Toggle -->
    <button
      type="button"
      onclick={toggleDensity}
      title={`${d.topbar.densityLabel}: ${appStore.settings.density === 'compact' ? d.topbar.densityCompact : d.topbar.densityComfortable}`}
      class="gm3-pressable gm3-hover-surface hidden h-8 items-center gap-1 rounded-full border px-2.5 text-[12px] md:flex"
      style="border-color: var(--border-subtle); color: var(--text-secondary); background-color: var(--bg-elevated);"
    >
      <Rows3 size={14} />
      <span class="hidden lg:inline">
        {appStore.settings.density === 'compact'
          ? d.topbar.densityCompact
          : d.topbar.densityComfortable}
      </span>
    </button>

    <!-- Tasks Rail Toggle -->
    <button
      type="button"
      onclick={onToggleTasks}
      title={d.topbar.tasksToggle}
      aria-label={d.topbar.tasksToggle}
      aria-pressed={appStore.settings.rightSidebarOpen}
      class="gm3-pressable flex h-9 w-9 items-center justify-center rounded-full"
      style={appStore.settings.rightSidebarOpen
        ? 'background-color: var(--accent-container); color: var(--on-accent-container);'
        : 'color: var(--text-secondary);'}
    >
      <ListTodo size={18} />
    </button>

    <!-- Settings Gear -->
    <button
      type="button"
      onclick={onOpenSettings}
      title={d.topbar.settings}
      aria-label={d.topbar.settings}
      class="gm3-pressable gm3-hover-surface flex h-9 w-9 items-center justify-center rounded-full"
      style="color: var(--text-secondary);"
    >
      <Settings size={18} />
    </button>
  </div>
</header>
