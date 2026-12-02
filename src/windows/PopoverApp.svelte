<script lang="ts">
  import { onMount } from 'svelte';
  import {
    AlarmClock,
    Calendar,
    Clock,
    ExternalLink,
    Plus,
    Video,
    X,
  } from 'lucide-svelte';
  import { appStore, isTauriRuntime } from '../lib/stores/app.svelte';
  import { resolveEventPalette } from '../lib/colors';
  import {
    fmt,
    formatCountdown,
    formatShortDate,
    formatTimeStr,
    i18n,
    inferPlatformLabel,
    isSameLocalDay,
    toUtcRfc3339,
  } from '../lib/i18n.svelte';
  import { events as tauriEvents, ipc } from '../lib/ipc';
  import { formatParsedTimeSummary, parseQuickAddInput } from '../lib/nlp';
  import type { EventInstance } from '../lib/types';

  const d = $derived(i18n.dict);

  let quickInput = $state('');
  let quickInputEl: HTMLInputElement | undefined = $state();
  let creating = $state(false);
  let focusedEventFetched = $state<EventInstance | null>(null);
  let animateEntrance = $state(true);
  let showSeq = $state(0);

  onMount(() => {
    let cleanupStore: (() => void) | undefined;
    let unlistenPopoverShown: (() => void) | undefined;

    void appStore.init('popover').then((fn) => {
      cleanupStore = fn;
      animateEntrance = appStore.settings.animationMode !== 'off';
      requestAnimationFrame(() => quickInputEl?.focus());
    });

    if (isTauriRuntime()) {
      void tauriEvents
        .onPopoverShown(({ animate }) => {
          appStore.pendingFocus = null;
          animateEntrance = animate && appStore.settings.animationMode !== 'off';
          showSeq += 1;
          void appStore.refreshUpNext();
          requestAnimationFrame(() => quickInputEl?.focus());
        })
        .then((un) => {
          unlistenPopoverShown = un;
        });
    }

    const onBlur = () => {
      appStore.pendingFocus = null;
    };
    window.addEventListener('blur', onBlur);

    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape' && isTauriRuntime()) {
        e.preventDefault();
        appStore.pendingFocus = null;
        void ipc.closeCurrentWindow();
        return;
      }

      // Type-to-Quick-Add (#10): printable key anywhere outside inputs/focused buttons focuses & types directly into quickInput
      if (e.key.length === 1 && !e.ctrlKey && !e.metaKey && !e.altKey) {
        const active = document.activeElement as HTMLElement | null;
        const inEditable =
          active?.tagName === 'INPUT' ||
          active?.tagName === 'TEXTAREA' ||
          active?.tagName === 'SELECT' ||
          active?.isContentEditable;
        const onInteractive =
          e.key === ' ' &&
          Boolean(active?.closest('button, a, select, summary, [role="button"]'));
        if (!inEditable && !onInteractive) {
          e.preventDefault();
          quickInput += e.key;
          quickInputEl?.focus();
        }
      }
    };
    window.addEventListener('keydown', onKeyDown);

    return () => {
      window.removeEventListener('blur', onBlur);
      window.removeEventListener('keydown', onKeyDown);
      unlistenPopoverShown?.();
      cleanupStore?.();
    };
  });

  // Fetch focused event if it sits outside the default 48h window
  $effect(() => {
    const focus = appStore.pendingFocus;
    if (!focus || !isTauriRuntime()) {
      focusedEventFetched = null;
      return;
    }
    const existing = appStore.upNextEvents.find((e) => e.eventId === focus.eventId);
    if (existing) {
      focusedEventFetched = existing;
      return;
    }
    const baseMs = Date.parse(focus.instanceStart) || Date.now();
    void ipc
      .queryEventInstances({
        rangeStart: toUtcRfc3339(new Date(baseMs - 86_400_000)),
        rangeEnd: toUtcRfc3339(new Date(baseMs + 86_400_000)),
      })
      .then((list) => {
        focusedEventFetched = list.find((e) => e.eventId === focus.eventId) ?? null;
      });
  });

  const upcomingTimed = $derived.by(() => {
    const now = appStore.nowMs;
    return appStore.upNextEvents
      .filter(
        (ev) =>
          !ev.isAllDay &&
          ev.status !== 'cancelled' &&
          ev.selfRsvp !== 'declined' &&
          Date.parse(ev.endAt) > now,
      )
      .sort((a, b) => Date.parse(a.startAt) - Date.parse(b.startAt));
  });

  const heroEvent = $derived.by(() => {
    if (focusedEventFetched) return focusedEventFetched;
    const now = appStore.nowMs;
    const soon = upcomingTimed.find((ev) => {
      const s = Date.parse(ev.startAt);
      return s > now && s - now < 15 * 60_000;
    });
    if (soon) return soon;
    const live = upcomingTimed.find((ev) => {
      const s = Date.parse(ev.startAt);
      const e = Date.parse(ev.endAt);
      return s <= now && now < e;
    });
    return live ?? upcomingTimed[0] ?? null;
  });

  const secondaryEvents = $derived(
    upcomingTimed
      .filter((ev) => ev.instanceKey !== heroEvent?.instanceKey)
      .slice(0, 4),
  );

  const parsedQuick = $derived(
    quickInput.trim()
      ? parseQuickAddInput(quickInput, { calendars: appStore.calendars })
      : null,
  );

  async function submitInlineQuickAdd(e: SubmitEvent) {
    e.preventDefault();
    if (!parsedQuick || creating || !isTauriRuntime()) return;
    const targetCal =
      parsedQuick.calendarId ??
      appStore.primaryCalendar?.id ??
      appStore.calendars[0]?.id;
    if (!targetCal) return;

    creating = true;
    try {
      await ipc.createEvent({
        calendarId: targetCal,
        summary: parsedQuick.summary,
        startAt: parsedQuick.startAt,
        endAt: parsedQuick.endAt,
        startTz: appStore.localTimeZone,
        endTz: appStore.localTimeZone,
        isAllDay: parsedQuick.isAllDay,
        rrule: parsedQuick.rrule,
        useDefaultReminders: true,
      });
      quickInput = '';
      await appStore.refreshUpNext();
    } finally {
      creating = false;
    }
  }

  async function snoozeFocused(ev: EventInstance) {
    if (!isTauriRuntime()) return;
    await ipc.snoozeReminder({
      eventId: ev.eventId,
      instanceStart: ev.originalStartTime ?? ev.startAt,
      minutes: appStore.settings.snoozeMinutes,
    });
    appStore.pendingFocus = null;
    await ipc.closeCurrentWindow();
  }

  async function openInMain(ev?: EventInstance) {
    if (!isTauriRuntime()) return;
    appStore.pendingFocus = null;
    await ipc.openWindow({
      window: 'main',
      focusEventId: ev?.eventId,
      focusInstanceStart: ev ? (ev.originalStartTime ?? ev.startAt) : undefined,
    });
    await ipc.closeCurrentWindow();
  }
</script>

{#key showSeq}
  <div
    class="{animateEntrance ? 'gm3-popover-surface' : 'instant-surface'} flex h-screen w-screen flex-col overflow-hidden border"
    style="background-color: var(--bg-canvas); border-color: var(--border-subtle); color: var(--text-primary);"
  >
    <!-- Header -->
    <header
      class="flex h-11 shrink-0 items-center justify-between border-b px-3.5"
      style="background-color: var(--bg-surface); border-color: var(--border-grid);"
    >
      <div class="flex items-center gap-2">
        <Calendar size={16} style="color: var(--accent);" />
        <span class="text-[14px] font-semibold">{d.popover.title}</span>
      </div>

      <div class="flex items-center gap-1">
        <button
          type="button"
          onclick={() => openInMain()}
          class="gm3-pressable gm3-hover-surface inline-flex items-center gap-1 rounded-full border px-2.5 py-1 text-[11px] font-medium"
          style="border-color: var(--border-subtle); background-color: var(--bg-elevated); color: var(--accent);"
        >
          <span>{d.common.openInMain}</span>
          <ExternalLink size={11} />
        </button>
        <button
          type="button"
          onclick={() => {
            appStore.pendingFocus = null;
            if (isTauriRuntime()) void ipc.closeCurrentWindow();
          }}
          aria-label={d.common.close}
          class="gm3-pressable gm3-hover-surface flex h-7 w-7 items-center justify-center rounded-full"
          style="color: var(--text-secondary);"
        >
          <X size={15} />
        </button>
      </div>
    </header>

    <!-- Main Content -->
    <div class="flex-1 space-y-3 overflow-y-auto p-3.5">
      {#if heroEvent}
        {@const pal = resolveEventPalette(
          heroEvent.colorId,
          heroEvent.effectiveColorHex,
          appStore.isDark,
        )}
        {@const sMs = Date.parse(heroEvent.startAt)}
        {@const eMs = Date.parse(heroEvent.endAt)}
        {@const isLive = sMs <= appStore.nowMs && appStore.nowMs < eMs}
        {@const isFocused = appStore.pendingFocus?.eventId === heroEvent.eventId}

        <section
          class="rounded-2xl border p-3.5"
          style="background-color: var(--bg-surface); border-color: {isFocused
            ? 'var(--accent)'
            : 'var(--border-subtle)'};"
        >
          <div class="mb-1.5 flex items-center justify-between gap-2">
            <span
              class="tabular-nums inline-flex items-center gap-1.5 rounded-full px-2.5 py-0.5 text-[11px] font-semibold"
              style={isLive
                ? 'background-color: var(--danger-bg); color: var(--danger);'
                : `background-color: ${pal.bg}; color: ${pal.text};`}
            >
              <Clock size={11} />
              {isLive
                ? fmt(d.sidebar.endsIn, {
                    t: formatCountdown(eMs, appStore.nowMs, i18n.lang),
                  })
                : fmt(d.sidebar.startsIn, {
                    t: formatCountdown(sMs, appStore.nowMs, i18n.lang),
                  })}
            </span>

            {#if isFocused}
              <span
                class="rounded-full px-2 py-0.5 text-[10px] font-semibold"
                style="background-color: var(--accent-container); color: var(--on-accent-container);"
              >
                {d.popover.focusedBadge}
              </span>
            {/if}
          </div>

          <button
            type="button"
            onclick={() => openInMain(heroEvent)}
            class="block w-full text-left"
          >
            <div class="truncate text-[15px] font-semibold" style="color: var(--text-primary);">
              {heroEvent.summary || d.common.untitledEvent}
            </div>
            <div class="tabular-nums mt-0.5 text-[12px]" style="color: var(--text-muted);">
              {isSameLocalDay(new Date(sMs), new Date(appStore.nowMs))
                ? d.common.today
                : formatShortDate(new Date(sMs), i18n.lang)} ·
              {formatTimeStr(new Date(sMs), appStore.settings.timeFormat)} – {formatTimeStr(
                new Date(eMs),
                appStore.settings.timeFormat,
              )}
            </div>
          </button>

          <div class="mt-3 flex items-center gap-2">
            {#if heroEvent.meetingUrl}
              <button
                type="button"
                onclick={() =>
                  heroEvent.meetingUrl && ipc.openExternalUrl(heroEvent.meetingUrl)}
                class="gm3-pressable flex flex-1 items-center justify-center gap-1.5 rounded-full py-1.5 text-[12px] font-semibold"
                style="background-color: var(--accent); color: var(--on-accent);"
              >
                <Video size={14} />
                <span>{inferPlatformLabel(heroEvent.meetingUrl, heroEvent.meetingProvider)}</span>
              </button>
            {/if}

            {#if isFocused}
              <button
                type="button"
                onclick={() => snoozeFocused(heroEvent)}
                class="gm3-pressable gm3-hover-surface inline-flex items-center justify-center gap-1.5 rounded-full border px-3 py-1.5 text-[12px] font-medium"
                style="border-color: var(--border-subtle); background-color: var(--bg-elevated); color: var(--text-primary);"
              >
                <AlarmClock size={13} />
                <span>{fmt(d.popover.snoozeBtn, { n: appStore.settings.snoozeMinutes })}</span>
              </button>
            {/if}
          </div>
        </section>
      {:else}
        <div
          class="rounded-2xl border p-4 text-center text-[13px]"
          style="background-color: var(--bg-surface); border-color: var(--border-grid); color: var(--text-muted);"
        >
          {d.popover.noUpcoming}
        </div>
      {/if}

      <!-- Upcoming List -->
      {#if secondaryEvents.length > 0}
        <section class="space-y-1">
          <h2 class="px-1 text-[11px] font-semibold uppercase" style="color: var(--text-muted);">
            {d.popover.upcomingList}
          </h2>
          {#each secondaryEvents as ev (ev.instanceKey)}
            {@const pal = resolveEventPalette(ev.colorId, ev.effectiveColorHex, appStore.isDark)}
            {@const sDate = new Date(ev.startAt)}
            <div
              class="gm3-hover-surface flex items-center justify-between gap-2 rounded-xl px-2.5 py-2"
            >
              <button
                type="button"
                onclick={() => openInMain(ev)}
                class="flex min-w-0 flex-1 items-center gap-2.5 text-left"
              >
                <span
                  class="h-2.5 w-2.5 shrink-0 rounded-full"
                  style="background-color: {pal.solidBg};"
                ></span>
                <div class="min-w-0 flex-1">
                  <div class="truncate text-[13px] font-medium" style="color: var(--text-primary);">
                    {ev.summary || d.common.untitledEvent}
                  </div>
                  <div class="tabular-nums text-[11px]" style="color: var(--text-muted);">
                    {isSameLocalDay(sDate, new Date(appStore.nowMs))
                      ? d.common.today
                      : formatShortDate(sDate, i18n.lang)} ·
                    {formatTimeStr(sDate, appStore.settings.timeFormat)}
                  </div>
                </div>
              </button>

              {#if ev.meetingUrl}
                <button
                  type="button"
                  onclick={() => ev.meetingUrl && ipc.openExternalUrl(ev.meetingUrl)}
                  class="gm3-pressable shrink-0 rounded-full px-2.5 py-1 text-[11px] font-medium"
                  style="background-color: var(--accent-container); color: var(--on-accent-container);"
                >
                  {inferPlatformLabel(ev.meetingUrl, ev.meetingProvider)}
                </button>
              {/if}
            </div>
          {/each}
        </section>
      {/if}
    </div>

    <!-- Inline Quick-Add Footer -->
    <form
      onsubmit={submitInlineQuickAdd}
      class="shrink-0 space-y-1.5 border-t px-3.5 py-2.5"
      style="background-color: var(--bg-surface); border-color: var(--border-grid);"
    >
      {#if parsedQuick}
        <div class="tabular-nums flex items-center gap-1.5 truncate text-[11px]" style="color: var(--accent);">
          <span>{parsedQuick.summary}</span>
          <span>·</span>
          <span>{formatParsedTimeSummary(parsedQuick)}</span>
        </div>
      {/if}
      <div class="flex items-center gap-1.5">
        <input
          bind:this={quickInputEl}
          type="text"
          bind:value={quickInput}
          placeholder={d.popover.quickAddPlaceholder}
          class="h-8 flex-1 rounded-full border px-3 text-[12px]"
          style="background-color: var(--bg-elevated); border-color: var(--border-subtle); color: var(--text-primary);"
        />
        <button
          type="submit"
          disabled={!parsedQuick || creating}
          aria-label={d.quickadd.submit}
          class="gm3-pressable flex h-8 w-8 shrink-0 items-center justify-center rounded-full disabled:opacity-45"
          style="background-color: var(--accent); color: var(--on-accent);"
        >
          <Plus size={15} />
        </button>
      </div>
    </form>
  </div>
{/key}
