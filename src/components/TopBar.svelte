<script lang="ts">
  import { onMount } from 'svelte';
  import {
    AlertTriangle,
    Calendar,
    Check,
    ChevronDown,
    ChevronLeft,
    ChevronRight,
    ListTodo,
    Menu,
    RefreshCw,
    Rows3,
    Search,
    Settings,
    WifiOff,
    X,
  } from 'lucide-svelte';
  import { appStore } from '../lib/stores/app.svelte';
  import { fmt, getWeekDates, i18n } from '../lib/i18n.svelte';
  import SearchDropdown from './SearchDropdown.svelte';
  import type { CalendarView, EventInstance } from '../lib/types';

  interface Props {
    onSelectEvent: (ev: EventInstance) => void;
    onCreateEvent: () => void;
    onOpenSettings: () => void;
    onToggleLeftSidebar: () => void;
    onToggleTasks: () => void;
  }

  let {
    onSelectEvent,
    onCreateEvent,
    onOpenSettings,
    onToggleLeftSidebar,
    onToggleTasks,
  }: Props = $props();

  const d = $derived(i18n.dict);
  const displayHeaderTitle = $derived(
    appStore.settings.headerTitle?.trim() || d.appName,
  );

  // Inline editable header title (#1)
  let editingHeader = $state(false);
  let headerDraft = $state('');
  let headerInputEl: HTMLInputElement | undefined = $state();

  function startEditHeader() {
    headerDraft = displayHeaderTitle;
    editingHeader = true;
    requestAnimationFrame(() => {
      headerInputEl?.focus();
      headerInputEl?.select();
    });
  }

  function saveHeader() {
    if (!editingHeader) return;
    editingHeader = false;
    const trimmed = headerDraft.trim().slice(0, 32);
    const nextVal = trimmed && trimmed !== d.appName ? trimmed : null;
    if (nextVal !== appStore.settings.headerTitle) {
      void appStore.updateSettings({ headerTitle: nextVal ?? '' });
    }
  }

  function cancelHeader() {
    editingHeader = false;
  }

  // Inline search bar + anchored SearchDropdown (#2)
  let searchQuery = $state('');
  let searchOpen = $state(false);
  let searchActiveIndex = $state(0);
  let searchInputEl: HTMLInputElement | undefined = $state();
  let searchWrapEl: HTMLDivElement | undefined = $state();
  let dropdownRef: SearchDropdown | undefined = $state();

  export function focusSearch() {
    searchOpen = true;
    requestAnimationFrame(() => {
      searchInputEl?.focus();
      searchInputEl?.select();
    });
  }

  export function closeMenus() {
    searchOpen = false;
    viewMenuOpen = false;
    editingHeader = false;
  }

  // Single unified View Switcher dropdown (#3)
  let viewMenuOpen = $state(false);
  let viewMenuWrapEl: HTMLDivElement | undefined = $state();

  onMount(() => {
    const onPointerDown = (e: PointerEvent) => {
      const target = e.target as Node;
      if (searchOpen && searchWrapEl && !searchWrapEl.contains(target)) {
        searchOpen = false;
      }
      if (viewMenuOpen && viewMenuWrapEl && !viewMenuWrapEl.contains(target)) {
        viewMenuOpen = false;
      }
    };
    window.addEventListener('pointerdown', onPointerDown, true);
    return () => window.removeEventListener('pointerdown', onPointerDown, true);
  });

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

  const activeViewLabel = $derived(
    viewOptions.find((v) => v.id === appStore.currentView)?.label() ?? d.topbar.viewWeek,
  );

  function toggleDensity() {
    const next = appStore.settings.density === 'comfortable' ? 'compact' : 'comfortable';
    void appStore.updateSettings({ density: next });
  }

  function handleSearchKeyDown(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      e.preventDefault();
      searchOpen = false;
      searchInputEl?.blur();
      return;
    }
    if (e.key === 'ArrowDown') {
      e.preventDefault();
      searchOpen = true;
      dropdownRef?.moveSelection(1);
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      searchOpen = true;
      dropdownRef?.moveSelection(-1);
    } else if (e.key === 'Enter') {
      e.preventDefault();
      dropdownRef?.runActive();
    }
  }
</script>

<header
  class="relative z-30 flex h-14 shrink-0 items-center justify-between gap-2 border-b px-3 select-none"
  style="background-color: var(--bg-surface); border-color: var(--border-subtle);"
>
  <!-- Left: Sidebar toggle, Editable Header Name, Today, Nav, Period Title -->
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
        class="flex h-7 w-7 shrink-0 items-center justify-center rounded-lg"
        style="background-color: var(--accent-container); color: var(--on-accent-container);"
      >
        <Calendar size={16} />
      </span>

      {#if editingHeader}
        <input
          bind:this={headerInputEl}
          bind:value={headerDraft}
          maxlength={32}
          onblur={saveHeader}
          onkeydown={(e) => {
            if (e.key === 'Enter') {
              e.preventDefault();
              saveHeader();
            } else if (e.key === 'Escape') {
              e.preventDefault();
              cancelHeader();
            }
          }}
          aria-label={d.settings.headerName}
          class="h-7 w-36 rounded-md border px-2 text-[15px] font-semibold outline-none"
          style="background-color: var(--bg-elevated); border-color: var(--accent); color: var(--text-primary);"
        />
      {:else}
        <button
          type="button"
          onclick={startEditHeader}
          title={d.topbar.editHeaderTitle}
          class="gm3-hover-surface max-w-[160px] truncate rounded-md px-1.5 py-0.5 text-[17px] font-semibold tracking-tight"
          style="color: var(--text-primary);"
        >
          {displayHeaderTitle}
        </button>
      {/if}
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

  <!-- Right: Anchored Search Input, Conflict/Sync, View Dropdown, Density, Tasks, Settings -->
  <div class="flex shrink-0 items-center gap-1.5">
    <!-- Anchored Inline Search Bar + SearchDropdown -->
    <div bind:this={searchWrapEl} class="relative">
      <div
        class="flex h-8 w-40 items-center gap-1.5 rounded-full border px-2.5 sm:w-56 md:w-64"
        style="border-color: {searchOpen
          ? 'var(--accent)'
          : 'var(--border-subtle)'}; background-color: var(--bg-elevated);"
      >
        <Search size={14} class="shrink-0" style="color: var(--text-muted);" />
        <input
          bind:this={searchInputEl}
          bind:value={searchQuery}
          type="text"
          onfocus={() => (searchOpen = true)}
          oninput={() => {
            searchOpen = true;
            searchActiveIndex = 0;
          }}
          onkeydown={handleSearchKeyDown}
          placeholder={d.common.search}
          aria-label={d.topbar.searchShortcut}
          class="min-w-0 flex-1 bg-transparent text-[12px] outline-none"
          style="color: var(--text-primary);"
        />
        {#if searchQuery}
          <button
            type="button"
            onclick={() => {
              searchQuery = '';
              searchInputEl?.focus();
            }}
            aria-label={d.common.close}
            class="flex h-4 w-4 shrink-0 items-center justify-center rounded-full"
            style="color: var(--text-muted);"
          >
            <X size={12} />
          </button>
        {:else}
          <kbd
            class="hidden rounded px-1.5 py-0.5 text-[10px] font-medium lg:inline"
            style="background-color: var(--bg-surface); color: var(--text-muted);"
          >
            Ctrl+K
          </kbd>
        {/if}
      </div>

      {#if searchOpen}
        <SearchDropdown
          bind:this={dropdownRef}
          query={searchQuery}
          activeIndex={searchActiveIndex}
          onChangeActiveIndex={(idx) => (searchActiveIndex = idx)}
          onClose={() => {
            searchOpen = false;
            searchInputEl?.blur();
          }}
          {onSelectEvent}
          {onCreateEvent}
          {onOpenSettings}
        />
      {/if}
    </div>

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
      class="gm3-pressable gm3-hover-surface flex h-8 items-center gap-1.5 rounded-full px-2 text-[12px]"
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
      {#if appStore.sync.pendingQueueCount > 0}
        <span
          class="tabular-nums rounded-full px-1.5 py-0.2 text-[11px] font-medium"
          style="background-color: var(--accent-container); color: var(--on-accent-container);"
        >
          {appStore.sync.pendingQueueCount}
        </span>
      {/if}
    </button>

    <!-- Single Unified View Switcher Dropdown (#3) -->
    <div bind:this={viewMenuWrapEl} class="relative">
      <button
        type="button"
        aria-haspopup="menu"
        aria-expanded={viewMenuOpen}
        aria-label={d.topbar.viewMenuLabel}
        onclick={() => (viewMenuOpen = !viewMenuOpen)}
        onkeydown={(e) => {
          if (e.key === 'Escape') viewMenuOpen = false;
        }}
        class="gm3-pressable gm3-hover-surface flex h-8 items-center gap-1.5 rounded-full border px-3 text-[12px] font-medium"
        style="border-color: var(--border-subtle); background-color: var(--bg-elevated); color: var(--text-primary);"
      >
        <span>{activeViewLabel}</span>
        <ChevronDown
          size={14}
          style="transform: rotate({viewMenuOpen ? 180 : 0}deg); transition: transform var(--dur-press) var(--ease-out);"
        />
      </button>

      {#if viewMenuOpen}
        <div
          role="menu"
          class="gm3-popover-surface absolute top-full right-0 z-50 mt-1.5 w-44 rounded-xl border p-1"
          style="--transform-origin: top right; background-color: var(--bg-elevated); border-color: var(--border-subtle); box-shadow: var(--shadow-lg);"
        >
          {#each viewOptions as opt (opt.id)}
            {@const active = appStore.currentView === opt.id}
            <button
              type="button"
              role="menuitemradio"
              aria-checked={active}
              onclick={() => {
                appStore.setView(opt.id);
                viewMenuOpen = false;
              }}
              class="gm3-hover-surface flex w-full items-center justify-between gap-2 rounded-lg px-2.5 py-1.5 text-left text-[13px]"
              style={active
                ? 'background-color: var(--accent-container); color: var(--on-accent-container); font-weight: 600;'
                : 'color: var(--text-primary);'}
            >
              <span class="flex items-center gap-2">
                <span class="flex h-4 w-4 items-center justify-center">
                  {#if active}
                    <Check size={13} />
                  {/if}
                </span>
                <span>{opt.label()}</span>
              </span>
              <kbd class="text-[11px] opacity-70">{opt.keyHint}</kbd>
            </button>
          {/each}
        </div>
      {/if}
    </div>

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
