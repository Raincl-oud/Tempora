<script lang="ts">
  import { onMount } from 'svelte';
  import {
    AlarmClock,
    ArrowLeft,
    ArrowRight,
    Calendar,
    Clock,
    ExternalLink,
    MapPin,
    Video,
    X,
  } from 'lucide-svelte';
  import { appStore, isTauriRuntime } from '../lib/stores/app.svelte';
  import { resolveEventPalette } from '../lib/colors';
  import {
    addDaysYmd,
    fmt,
    formatCountdown,
    formatShortDate,
    formatTimeStr,
    i18n,
    inferPlatformLabel,
    isSameLocalDay,
    pad2,
    parseYmd,
    toLocalYmd,
    toUtcRfc3339,
  } from '../lib/i18n.svelte';
  import { events as tauriEvents, ipc } from '../lib/ipc';
  import Dropdown, { type DropdownOption } from '../components/Dropdown.svelte';
  import type { EventInstance } from '../lib/types';

  const d = $derived(i18n.dict);

  let quickStep = $state<1 | 2>(1);
  let quickTitle = $state('');
  let step2AllDay = $state(false);
  let step2StartDate = $state('');
  let step2EndDate = $state('');
  let step2StartTime = $state('09:00');
  let step2EndTime = $state('10:00');
  let step2CalendarId = $state('');
  let step2Location = $state('');
  let quickError = $state<string | null>(null);

  let quickInputEl: HTMLInputElement | undefined = $state();
  let step2TitleEl: HTMLInputElement | undefined = $state();
  let creating = $state(false);
  let focusedEventFetched = $state<EventInstance | null>(null);
  let animateEntrance = $state(true);
  let showSeq = $state(0);

  const writableCalendars = $derived.by(() => {
    const writable = appStore.calendars.filter(
      (c) => c.accessRole === 'owner' || c.accessRole === 'writer',
    );
    return writable.length > 0 ? writable : appStore.calendars;
  });

  const defaultTargetCalendarId = $derived(
    writableCalendars.find((c) => c.isPrimary)?.id ??
      writableCalendars[0]?.id ??
      appStore.primaryCalendar?.id ??
      appStore.calendars[0]?.id ??
      '',
  );

  const calendarOptions = $derived<DropdownOption[]>(
    writableCalendars.map((cal) => ({
      value: cal.id,
      label: cal.summary,
      dotColor: resolveEventPalette(cal.colorId, cal.backgroundColor, appStore.isDark).solidBg,
    })),
  );

  const step2CalDot = $derived(
    calendarOptions.find((o) => o.value === step2CalendarId)?.dotColor,
  );

  function resetQuickAdd() {
    quickStep = 1;
    quickTitle = '';
    step2Location = '';
    quickError = null;
  }

  onMount(() => {
    let cleanupStore: (() => void) | undefined;
    let unlistenPopoverShown: (() => void) | undefined;

    void appStore.init('popover').then((fn) => {
      cleanupStore = fn;
      animateEntrance = appStore.settings.animationMode !== 'off';
      requestAnimationFrame(() => quickInputEl?.focus({ preventScroll: true }));
    });

    if (isTauriRuntime()) {
      void tauriEvents
        .onPopoverShown(({ animate }) => {
          appStore.pendingFocus = null;
          resetQuickAdd();
          animateEntrance = animate && appStore.settings.animationMode !== 'off';
          showSeq += 1;
          void appStore.refreshUpNext();
          requestAnimationFrame(() => {
            quickInputEl?.focus({ preventScroll: true });
          });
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
      if (e.key === 'Escape') {
        if (e.defaultPrevented) return;
        e.preventDefault();
        if (quickStep === 2) {
          quickStep = 1;
          quickError = null;
          requestAnimationFrame(() => quickInputEl?.focus({ preventScroll: true }));
          return;
        }
        if (isTauriRuntime()) {
          appStore.pendingFocus = null;
          resetQuickAdd();
          void ipc.closeCurrentWindow();
        }
        return;
      }

      // Type-to-Quick-Add (#10): in Step 1 only, printable keys outside inputs/buttons append & focus
      if (
        quickStep === 1 &&
        e.key.length === 1 &&
        !e.ctrlKey &&
        !e.metaKey &&
        !e.altKey
      ) {
        const active = document.activeElement as HTMLElement | null;
        const inEditable =
          active?.tagName === 'INPUT' ||
          active?.tagName === 'TEXTAREA' ||
          active?.tagName === 'SELECT' ||
          active?.isContentEditable;
        const onInteractive =
          e.key === ' ' &&
          Boolean(active?.closest('button, a, select, summary, [role="button"], [role="combobox"]'));
        if (!inEditable && !onInteractive) {
          e.preventDefault();
          quickTitle += e.key;
          quickInputEl?.focus({ preventScroll: true });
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
      .slice(0, 20),
  );

  function enterStep2() {
    if (!quickTitle.trim()) return;
    const now = new Date();
    const startDt = new Date(
      now.getFullYear(),
      now.getMonth(),
      now.getDate(),
      now.getHours() + 1,
      0,
      0,
      0,
    );
    const endDt = new Date(startDt.getTime() + 3600_000);
    step2AllDay = false;
    step2StartDate = toLocalYmd(startDt);
    step2EndDate = step2StartDate;
    step2StartTime = `${pad2(startDt.getHours())}:00`;
    step2EndTime = `${pad2(endDt.getHours())}:00`;
    step2CalendarId = defaultTargetCalendarId;
    step2Location = '';
    quickError = null;
    quickStep = 2;
    requestAnimationFrame(() => step2TitleEl?.focus({ preventScroll: true }));
  }

  function buildStep2Range(): { startAt: string; endAt: string } | null {
    if (step2AllDay) {
      const effEnd = step2EndDate || step2StartDate;
      if (!step2StartDate || effEnd < step2StartDate) return null;
      return {
        startAt: step2StartDate,
        endAt: addDaysYmd(effEnd, 1),
      };
    }
    const [sh, sm] = step2StartTime.split(':').map(Number);
    const [eh, em] = step2EndTime.split(':').map(Number);
    const s = parseYmd(step2StartDate);
    s.setHours(sh || 0, sm || 0, 0, 0);
    const endDay =
      step2EndTime === '00:00' && step2StartTime !== '00:00'
        ? addDaysYmd(step2StartDate, 1)
        : step2StartDate;
    const e = parseYmd(endDay);
    e.setHours(eh || 0, em || 0, 0, 0);
    if (e <= s) return null;
    return {
      startAt: toUtcRfc3339(s),
      endAt: toUtcRfc3339(e),
    };
  }

  async function handleQuickFormSubmit(e: SubmitEvent) {
    e.preventDefault();
    if (creating) return;

    if (quickStep === 1) {
      enterStep2();
      return;
    }

    quickError = null;
    const title = quickTitle.trim();
    if (!title) {
      quickError = d.editor.validationSummaryRequired;
      step2TitleEl?.focus({ preventScroll: true });
      return;
    }

    const range = buildStep2Range();
    if (!range) {
      quickError = d.editor.validationDateOrder;
      return;
    }

    if (!isTauriRuntime()) return;
    const calId = step2CalendarId || defaultTargetCalendarId;
    if (!calId) return;

    creating = true;
    try {
      await ipc.createEvent({
        calendarId: calId,
        summary: title,
        location: step2Location.trim() || undefined,
        startAt: range.startAt,
        endAt: range.endAt,
        startTz: appStore.localTimeZone,
        endTz: appStore.localTimeZone,
        isAllDay: step2AllDay,
        useDefaultReminders: true,
      });
      resetQuickAdd();
      await appStore.refreshUpNext();
      requestAnimationFrame(() => quickInputEl?.focus({ preventScroll: true }));
    } catch {
      quickError = d.errors.saveFailed;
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

<div class="h-full w-full overflow-hidden" style="background-color: var(--bg-canvas);">
  {#key showSeq}
    <div
      class="{animateEntrance ? 'gm3-popover-surface' : 'instant-surface'} flex h-full w-full flex-col overflow-hidden border"
      style="background-color: var(--bg-canvas); border-color: var(--border-subtle); color: var(--text-primary);"
    >
      <!-- Fixed Header -->
      <header
        class="flex min-h-[48px] shrink-0 items-center justify-between border-b px-3.5 py-2"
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
              resetQuickAdd();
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

      <!-- Fixed Hero Event Section -->
      <div class="shrink-0 px-3.5 pt-3 pb-2">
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
      </div>

      <!-- Dedicated Scrollable Upcoming Schedule Section -->
      {#if secondaryEvents.length > 0}
        <section class="flex min-h-0 flex-1 flex-col px-3.5 pb-2">
          <h2
            class="mb-1 shrink-0 px-1 text-[11px] font-semibold uppercase tracking-wide"
            style="color: var(--text-muted);"
          >
            {d.popover.upcomingList}
          </h2>
          <div class="min-h-0 flex-1 space-y-1 overflow-y-auto pr-0.5">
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
          </div>
        </section>
      {:else}
        <div class="min-h-0 flex-1"></div>
      {/if}

      <!-- Fixed 2-Step Structured Inline Quick-Add Footer -->
      <form
        onsubmit={handleQuickFormSubmit}
        class="shrink-0 space-y-2 border-t px-3.5 py-2.5"
        style="background-color: var(--bg-surface); border-color: var(--border-grid);"
      >
        {#if quickStep === 1}
          <div class="flex items-center gap-1.5">
            <input
              bind:this={quickInputEl}
              type="text"
              bind:value={quickTitle}
              placeholder={d.popover.quickAddPlaceholder}
              class="h-8 flex-1 rounded-full border px-3 text-[12px]"
              style="background-color: var(--bg-elevated); border-color: var(--border-subtle); color: var(--text-primary);"
            />
            <button
              type="submit"
              disabled={!quickTitle.trim() || creating}
              aria-label={d.quickadd.stepNext}
              title={d.quickadd.stepNext}
              class="gm3-pressable flex h-8 w-8 shrink-0 items-center justify-center rounded-full disabled:opacity-45"
              style="background-color: var(--accent); color: var(--on-accent);"
            >
              <ArrowRight size={15} />
            </button>
          </div>
        {:else}
          <div class="space-y-2">
            <!-- Back + Editable Title -->
            <div class="flex items-center gap-1.5">
              <button
                type="button"
                onclick={() => {
                  quickStep = 1;
                  quickError = null;
                  requestAnimationFrame(() => quickInputEl?.focus({ preventScroll: true }));
                }}
                aria-label={d.common.back}
                title={d.quickadd.hintBack}
                class="gm3-pressable gm3-hover-surface flex h-7 w-7 shrink-0 items-center justify-center rounded-full"
                style="color: var(--text-secondary);"
              >
                <ArrowLeft size={15} />
              </button>
              <input
                bind:this={step2TitleEl}
                type="text"
                bind:value={quickTitle}
                placeholder={d.editor.summaryPlaceholder}
                class="h-7 min-w-0 flex-1 border-b bg-transparent px-1 text-[13px] font-medium outline-none"
                style="border-color: var(--accent); color: var(--text-primary);"
              />
            </div>

            <!-- Segmented Pill Toggle: Time Range vs All Day -->
            <div
              class="inline-flex w-full rounded-full border p-0.5 text-[11px] font-medium"
              style="background-color: var(--bg-elevated); border-color: var(--border-subtle);"
              role="group"
              aria-label={d.detail.schedule}
            >
              <button
                type="button"
                aria-pressed={!step2AllDay}
                onclick={() => {
                  step2AllDay = false;
                  step2EndDate = step2StartDate;
                  quickError = null;
                }}
                class="flex-1 rounded-full py-1 text-center"
                style={!step2AllDay
                  ? 'background-color: var(--accent-container); color: var(--on-accent-container); font-weight: 600;'
                  : 'color: var(--text-secondary);'}
              >
                {d.quickadd.timedRange}
              </button>
              <button
                type="button"
                aria-pressed={step2AllDay}
                onclick={() => {
                  step2AllDay = true;
                  if (!step2EndDate || step2EndDate < step2StartDate) {
                    step2EndDate = step2StartDate;
                  }
                  quickError = null;
                }}
                class="flex-1 rounded-full py-1 text-center"
                style={step2AllDay
                  ? 'background-color: var(--accent-container); color: var(--on-accent-container); font-weight: 600;'
                  : 'color: var(--text-secondary);'}
              >
                {d.quickadd.allDay}
              </button>
            </div>

            <!-- Date / Time Row -->
            <div class="flex items-center gap-1.5">
              <input
                type="date"
                bind:value={step2StartDate}
                oninput={() => {
                  if (!step2AllDay || !step2EndDate || step2EndDate < step2StartDate) {
                    step2EndDate = step2StartDate;
                  }
                }}
                aria-label={d.editor.startDate}
                class="tabular-nums h-8 min-w-0 flex-1 rounded-lg border px-2 text-[11px]"
                style="background-color: var(--bg-elevated); border-color: var(--border-subtle); color: var(--text-primary);"
              />
              {#if !step2AllDay}
                <input
                  type="time"
                  bind:value={step2StartTime}
                  aria-label={d.editor.startTime}
                  class="tabular-nums h-8 w-[84px] shrink-0 rounded-lg border px-1.5 text-[11px]"
                  style="background-color: var(--bg-elevated); border-color: var(--border-subtle); color: var(--text-primary);"
                />
                <span class="text-[11px]" style="color: var(--text-muted);">–</span>
                <input
                  type="time"
                  bind:value={step2EndTime}
                  aria-label={d.editor.endTime}
                  class="tabular-nums h-8 w-[84px] shrink-0 rounded-lg border px-1.5 text-[11px]"
                  style="background-color: var(--bg-elevated); border-color: var(--border-subtle); color: var(--text-primary);"
                />
              {:else}
                <span class="text-[11px]" style="color: var(--text-muted);">–</span>
                <input
                  type="date"
                  bind:value={step2EndDate}
                  aria-label={d.editor.endDate}
                  class="tabular-nums h-8 min-w-0 flex-1 rounded-lg border px-2 text-[11px]"
                  style="background-color: var(--bg-elevated); border-color: var(--border-subtle); color: var(--text-primary);"
                />
              {/if}
            </div>

            <!-- Target Calendar -->
            <Dropdown
              size="sm"
              fullWidth={true}
              triggerClass="bg-[var(--bg-elevated)]"
              ariaLabel={d.quickadd.targetCalendar}
              value={step2CalendarId}
              leadingDotColor={step2CalDot}
              options={calendarOptions}
              onChange={(v) => (step2CalendarId = v)}
            />

            <!-- Location + Save -->
            <div class="flex items-center gap-1.5">
              <div
                class="flex h-8 min-w-0 flex-1 items-center gap-1.5 rounded-lg border px-2"
                style="background-color: var(--bg-elevated); border-color: var(--border-subtle);"
              >
                <MapPin size={13} class="shrink-0" style="color: var(--text-muted);" />
                <input
                  type="text"
                  bind:value={step2Location}
                  placeholder={d.quickadd.locationPlaceholder}
                  class="min-w-0 flex-1 bg-transparent text-[12px] outline-none"
                  style="color: var(--text-primary);"
                />
              </div>
              <button
                type="submit"
                disabled={creating || !quickTitle.trim()}
                class="gm3-pressable shrink-0 rounded-full px-3.5 py-1.5 text-[12px] font-semibold disabled:opacity-45"
                style="background-color: var(--accent); color: var(--on-accent);"
              >
                {creating ? d.common.loading : d.common.save}
              </button>
            </div>

            {#if quickError}
              <p class="text-[11px] font-medium" style="color: var(--danger);">
                {quickError}
              </p>
            {/if}
          </div>
        {/if}
      </form>
    </div>
  {/key}
</div>
