<script lang="ts">
  import { onMount } from 'svelte';
  import {
    Calendar,
    CheckSquare,
    Command,
    Globe,
    Plus,
    RefreshCw,
    Rows3,
    Search,
    Settings,
    Sparkles,
    Sun,
  } from 'lucide-svelte';
  import { appStore, isTauriRuntime } from '../lib/stores/app.svelte';
  import { resolveEventPalette } from '../lib/colors';
  import {
    fmt,
    formatFullDate,
    formatTimeStr,
    i18n,
    parseYmd,
  } from '../lib/i18n.svelte';
  import { ipc } from '../lib/ipc';
  import { parseDateJump } from '../lib/nlp';
  import type { AnimationMode, EventInstance, TaskRecord, ThemeMode } from '../lib/types';

  interface Props {
    onClose: () => void;
    onSelectEvent: (ev: EventInstance) => void;
    onCreateEvent: () => void;
    onOpenSettings: () => void;
  }

  let { onClose, onSelectEvent, onCreateEvent, onOpenSettings }: Props = $props();

  const d = $derived(i18n.dict);

  let query = $state('');
  let inputEl: HTMLInputElement | undefined = $state();
  let ftsEvents = $state<EventInstance[]>([]);
  let ftsTasks = $state<TaskRecord[]>([]);
  let activeIndex = $state(0);

  onMount(() => {
    inputEl?.focus();
  });

  $effect(() => {
    const q = query.trim();
    if (!q || !isTauriRuntime()) {
      ftsEvents = [];
      ftsTasks = [];
      return;
    }
    const timer = setTimeout(() => {
      void ipc.searchFts({ query: q, limit: 8 }).then((res) => {
        ftsEvents = res.events;
        ftsTasks = res.tasks;
      });
    }, 60);
    return () => clearTimeout(timer);
  });

  const dateJumpMatch = $derived(parseDateJump(query));

  interface PaletteItem {
    id: string;
    group: 'jump' | 'event' | 'task' | 'action';
    label: string;
    sublabel?: string;
    colorHex?: string;
    run: () => void;
  }

  const staticActions = $derived<PaletteItem[]>([
    {
      id: 'act-new',
      group: 'action',
      label: d.palette.actionNewEvent,
      sublabel: 'C',
      run: () => {
        onClose();
        onCreateEvent();
      },
    },
    {
      id: 'act-quickadd',
      group: 'action',
      label: d.palette.actionQuickAdd,
      sublabel: appStore.settings.quickAddShortcut,
      run: () => {
        onClose();
        if (isTauriRuntime()) void ipc.openWindow({ window: 'quickadd' });
      },
    },
    {
      id: 'act-today',
      group: 'action',
      label: d.palette.actionToday,
      sublabel: 'T',
      run: () => {
        appStore.jumpToday();
        onClose();
      },
    },
    {
      id: 'act-day',
      group: 'action',
      label: d.palette.actionViewDay,
      sublabel: 'D',
      run: () => {
        appStore.setView('day');
        onClose();
      },
    },
    {
      id: 'act-week',
      group: 'action',
      label: d.palette.actionViewWeek,
      sublabel: 'W',
      run: () => {
        appStore.setView('week');
        onClose();
      },
    },
    {
      id: 'act-month',
      group: 'action',
      label: d.palette.actionViewMonth,
      sublabel: 'M',
      run: () => {
        appStore.setView('month');
        onClose();
      },
    },
    {
      id: 'act-agenda',
      group: 'action',
      label: d.palette.actionViewAgenda,
      sublabel: 'A',
      run: () => {
        appStore.setView('agenda');
        onClose();
      },
    },
    {
      id: 'act-theme',
      group: 'action',
      label: d.palette.actionThemeCycle,
      sublabel: appStore.settings.theme,
      run: () => {
        const order: ThemeMode[] = ['system', 'light', 'dark'];
        const next = order[(order.indexOf(appStore.settings.theme) + 1) % order.length];
        void appStore.updateSettings({ theme: next });
        onClose();
      },
    },
    {
      id: 'act-density',
      group: 'action',
      label: d.palette.actionDensityToggle,
      sublabel: appStore.settings.density,
      run: () => {
        const next = appStore.settings.density === 'comfortable' ? 'compact' : 'comfortable';
        void appStore.updateSettings({ density: next });
        onClose();
      },
    },
    {
      id: 'act-anim',
      group: 'action',
      label: d.palette.actionAnimationCycle,
      sublabel: appStore.settings.animationMode,
      run: () => {
        const order: AnimationMode[] = ['full', 'minimal', 'off'];
        const next =
          order[(order.indexOf(appStore.settings.animationMode) + 1) % order.length];
        void appStore.updateSettings({ animationMode: next });
        onClose();
      },
    },
    {
      id: 'act-lang',
      group: 'action',
      label: d.palette.actionLanguageToggle,
      sublabel: appStore.settings.language.toUpperCase(),
      run: () => {
        const next = appStore.settings.language === 'id' ? 'en' : 'id';
        void appStore.updateSettings({ language: next });
        onClose();
      },
    },
    {
      id: 'act-sync',
      group: 'action',
      label: d.palette.actionSyncNow,
      sublabel: 'R',
      run: () => {
        void appStore.syncNow();
        onClose();
      },
    },
    {
      id: 'act-settings',
      group: 'action',
      label: d.palette.actionSettings,
      run: () => {
        onClose();
        onOpenSettings();
      },
    },
  ]);

  const items = $derived.by(() => {
    const out: PaletteItem[] = [];
    const q = query.trim().toLowerCase();

    if (dateJumpMatch) {
      out.push({
        id: 'jump-date',
        group: 'jump',
        label: fmt(d.palette.jumpToDate, { date: formatFullDate(dateJumpMatch, i18n.lang) }),
        run: () => {
          appStore.setDate(dateJumpMatch);
          onClose();
        },
      });
    }

    for (const ev of ftsEvents) {
      const pal = resolveEventPalette(ev.colorId, ev.effectiveColorHex, appStore.isDark);
      const timeDesc = ev.isAllDay
        ? `${ev.startAt.slice(0, 10)} · ${d.common.allDay}`
        : `${formatFullDate(new Date(ev.startAt), i18n.lang)} · ${formatTimeStr(
            new Date(ev.startAt),
            appStore.settings.timeFormat,
          )}`;
      out.push({
        id: `evt-${ev.instanceKey}`,
        group: 'event',
        label: ev.summary || d.common.untitledEvent,
        sublabel: timeDesc,
        colorHex: pal.solidBg,
        run: () => {
          const targetDate = ev.isAllDay ? parseYmd(ev.startAt) : new Date(ev.startAt);
          appStore.setDate(targetDate);
          onClose();
          onSelectEvent(ev);
        },
      });
    }

    for (const t of ftsTasks) {
      out.push({
        id: `task-${t.id}`,
        group: 'task',
        label: t.title,
        sublabel: t.dueDate ? t.dueDate.slice(0, 10) : d.tasks.title,
        run: () => {
          void appStore.updateSettings({ rightSidebarOpen: true });
          onClose();
        },
      });
    }

    const filteredActions = q
      ? staticActions.filter((a) => a.label.toLowerCase().includes(q))
      : staticActions;
    out.push(...filteredActions);

    return out;
  });

  $effect(() => {
    // Keep highlight index in bounds whenever items update
    if (activeIndex >= items.length) {
      activeIndex = Math.max(0, items.length - 1);
    }
  });

  function handleKeyDown(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      e.preventDefault();
      onClose();
      return;
    }
    if (e.key === 'ArrowDown') {
      e.preventDefault();
      if (items.length > 0) activeIndex = (activeIndex + 1) % items.length;
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      if (items.length > 0) activeIndex = (activeIndex - 1 + items.length) % items.length;
    } else if (e.key === 'Enter') {
      e.preventDefault();
      items[activeIndex]?.run();
    }
  }
</script>

<!-- Instant 0ms surface per Emil Kowalski & DESIGN.md rules -->
<!-- svelte-ignore a11y_click_events_have_key_events -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  onclick={(e) => {
    if (e.target === e.currentTarget) onClose();
  }}
  class="instant-surface fixed inset-0 z-50 flex items-start justify-center pt-[12vh] px-4"
  style="background-color: var(--bg-scrim);"
>
  <div
    role="dialog"
    aria-modal="true"
    aria-label="Command Palette"
    tabindex="-1"
    onkeydown={handleKeyDown}
    class="instant-surface w-full max-w-xl overflow-hidden rounded-2xl border"
    style="background-color: var(--bg-elevated); border-color: var(--border-subtle); box-shadow: var(--shadow-lg);"
  >
    <div
      class="flex items-center gap-2.5 border-b px-4 py-3"
      style="border-color: var(--border-grid);"
    >
      <Search size={17} style="color: var(--text-muted);" />
      <input
        bind:this={inputEl}
        bind:value={query}
        type="text"
        placeholder={d.palette.placeholder}
        class="flex-1 bg-transparent text-[14px] outline-none"
        style="color: var(--text-primary);"
      />
      <kbd
        class="rounded px-1.5 py-0.5 text-[11px]"
        style="background-color: var(--bg-surface); color: var(--text-muted);"
      >
        Esc
      </kbd>
    </div>

    <div class="max-h-[55vh] overflow-y-auto p-2">
      {#if items.length === 0}
        <div class="py-8 text-center text-[13px]" style="color: var(--text-muted);">
          {d.palette.noResults}
        </div>
      {:else}
        {#each items as item, idx (item.id)}
          {@const selected = idx === activeIndex}
          <button
            type="button"
            onclick={() => item.run()}
            onmouseenter={() => (activeIndex = idx)}
            class="flex w-full items-center justify-between gap-3 rounded-xl px-3 py-2 text-left"
            style={selected
              ? 'background-color: var(--accent-container); color: var(--on-accent-container);'
              : 'color: var(--text-primary);'}
          >
            <div class="flex min-w-0 items-center gap-2.5">
              {#if item.group === 'event' && item.colorHex}
                <span
                  class="h-2.5 w-2.5 shrink-0 rounded-full"
                  style="background-color: {item.colorHex};"
                ></span>
              {:else if item.group === 'jump'}
                <Calendar size={15} />
              {:else if item.group === 'task'}
                <CheckSquare size={15} />
              {:else if item.id === 'act-new'}
                <Plus size={15} />
              {:else if item.id === 'act-theme'}
                <Sun size={15} />
              {:else if item.id === 'act-density'}
                <Rows3 size={15} />
              {:else if item.id === 'act-anim'}
                <Sparkles size={15} />
              {:else if item.id === 'act-lang'}
                <Globe size={15} />
              {:else if item.id === 'act-sync'}
                <RefreshCw size={15} />
              {:else if item.id === 'act-settings'}
                <Settings size={15} />
              {:else}
                <Command size={15} />
              {/if}

              <span class="truncate text-[13px] font-medium">{item.label}</span>
            </div>

            {#if item.sublabel}
              <span
                class="tabular-nums shrink-0 text-[11px]"
                style="opacity: 0.78;"
              >
                {item.sublabel}
              </span>
            {/if}
          </button>
        {/each}
      {/if}
    </div>
  </div>
</div>
