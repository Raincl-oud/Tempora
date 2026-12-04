<script lang="ts">
  import { onMount } from 'svelte';
  import {
    ArrowLeft,
    ArrowRight,
    Calendar,
    MapPin,
    Sparkles,
    X,
  } from 'lucide-svelte';
  import { appStore, isTauriRuntime } from '../lib/stores/app.svelte';
  import { resolveEventPalette } from '../lib/colors';
  import {
    addDaysYmd,
    i18n,
    pad2,
    parseYmd,
    toLocalYmd,
    toUtcRfc3339,
  } from '../lib/i18n.svelte';
  import { ipc } from '../lib/ipc';
  import Dropdown, { type DropdownOption } from '../components/Dropdown.svelte';

  const d = $derived(i18n.dict);

  let step = $state<1 | 2>(1);
  let quickTitle = $state('');
  let isAllDay = $state(false);
  let startDate = $state('');
  let endDate = $state('');
  let startTime = $state('09:00');
  let endTime = $state('10:00');
  let selectedCalendarId = $state('');
  let location = $state('');
  let formError = $state<string | null>(null);
  let saving = $state(false);

  let inputEl: HTMLInputElement | undefined = $state();
  let step2TitleEl: HTMLInputElement | undefined = $state();

  const writableCalendars = $derived.by(() => {
    const writable = appStore.calendars.filter(
      (c) => c.accessRole === 'owner' || c.accessRole === 'writer',
    );
    return writable.length > 0 ? writable : appStore.calendars;
  });

  const defaultCalendarId = $derived(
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

  const selectedCalendarDot = $derived(
    calendarOptions.find((o) => o.value === selectedCalendarId)?.dotColor,
  );

  $effect(() => {
    if (!selectedCalendarId && defaultCalendarId) {
      selectedCalendarId = defaultCalendarId;
    }
  });

  onMount(() => {
    inputEl?.focus({ preventScroll: true });
    let cleanupStore: (() => void) | undefined;
    void appStore.init('quickadd').then((fn) => {
      cleanupStore = fn;
      if (!selectedCalendarId && defaultCalendarId) {
        selectedCalendarId = defaultCalendarId;
      }
      requestAnimationFrame(() => inputEl?.focus({ preventScroll: true }));
    });

    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        if (e.defaultPrevented) return;
        e.preventDefault();
        if (step === 2) {
          step = 1;
          formError = null;
          requestAnimationFrame(() => inputEl?.focus({ preventScroll: true }));
          return;
        }
        if (isTauriRuntime()) {
          void ipc.closeCurrentWindow();
        }
      }
    };
    window.addEventListener('keydown', onKeyDown);

    return () => {
      window.removeEventListener('keydown', onKeyDown);
      cleanupStore?.();
    };
  });

  function enterStep2() {
    formError = null;
    if (!quickTitle.trim()) {
      formError = d.editor.validationSummaryRequired;
      inputEl?.focus({ preventScroll: true });
      return;
    }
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
    isAllDay = false;
    startDate = toLocalYmd(startDt);
    endDate = startDate;
    startTime = `${pad2(startDt.getHours())}:00`;
    endTime = `${pad2(endDt.getHours())}:00`;
    if (!selectedCalendarId) {
      selectedCalendarId = defaultCalendarId;
    }
    location = '';
    step = 2;
    requestAnimationFrame(() => step2TitleEl?.focus({ preventScroll: true }));
  }

  function buildUtcRange(): { startAt: string; endAt: string } | null {
    const effEnd = endDate || startDate;
    if (isAllDay) {
      if (!startDate || effEnd < startDate) return null;
      return {
        startAt: startDate,
        endAt: addDaysYmd(effEnd, 1),
      };
    }
    const [sh, sm] = startTime.split(':').map(Number);
    const [eh, em] = endTime.split(':').map(Number);
    const s = parseYmd(startDate);
    s.setHours(sh || 0, sm || 0, 0, 0);
    const endDay =
      endTime === '00:00' && startTime !== '00:00'
        ? addDaysYmd(startDate, 1)
        : startDate;
    const e = parseYmd(endDay);
    e.setHours(eh || 0, em || 0, 0, 0);
    if (e <= s) return null;
    return {
      startAt: toUtcRfc3339(s),
      endAt: toUtcRfc3339(e),
    };
  }

  async function handleSubmit(e: SubmitEvent) {
    e.preventDefault();
    if (saving) return;

    if (step === 1) {
      enterStep2();
      return;
    }

    formError = null;
    const title = quickTitle.trim();
    if (!title) {
      formError = d.editor.validationSummaryRequired;
      step2TitleEl?.focus({ preventScroll: true });
      return;
    }

    const range = buildUtcRange();
    if (!range) {
      formError = d.editor.validationDateOrder;
      return;
    }

    const calId = selectedCalendarId || defaultCalendarId;
    if (!calId || !isTauriRuntime()) return;

    saving = true;
    try {
      await ipc.createEvent({
        calendarId: calId,
        summary: title,
        location: location.trim() || undefined,
        startAt: range.startAt,
        endAt: range.endAt,
        startTz: appStore.localTimeZone,
        endTz: appStore.localTimeZone,
        isAllDay,
        useDefaultReminders: true,
      });
      await ipc.closeCurrentWindow();
    } catch {
      formError = d.errors.saveFailed;
    } finally {
      saving = false;
    }
  }
</script>

<!-- Instant 0ms Frameless Overlay per Emil Kowalski & DESIGN.md -->
<div
  class="instant-surface flex h-full w-full flex-col justify-between overflow-hidden rounded-2xl border p-4"
  style="background-color: var(--bg-elevated); border-color: var(--border-subtle); color: var(--text-primary); box-shadow: var(--shadow-lg);"
>
  <form onsubmit={handleSubmit} class="flex h-full flex-col justify-between gap-3">
    <!-- Top Header -->
    <div class="flex shrink-0 items-center justify-between">
      <div class="flex items-center gap-2 text-[12px] font-semibold" style="color: var(--accent);">
        <Sparkles size={14} />
        <span>{d.quickadd.title}</span>
      </div>
      <button
        type="button"
        onclick={() => isTauriRuntime() && ipc.closeCurrentWindow()}
        aria-label={d.common.close}
        class="flex h-6 w-6 items-center justify-center rounded-full"
        style="color: var(--text-muted);"
      >
        <X size={15} />
      </button>
    </div>

    {#if step === 1}
      <div class="flex flex-1 flex-col justify-center gap-3">
        <input
          bind:this={inputEl}
          bind:value={quickTitle}
          type="text"
          placeholder={d.quickadd.placeholder}
          class="w-full border-b-2 bg-transparent pb-2 text-[18px] font-medium outline-none"
          style="border-color: var(--accent); color: var(--text-primary);"
        />
        {#if formError}
          <p class="text-[12px] font-medium" style="color: var(--danger);">{formError}</p>
        {/if}
      </div>

      <div
        class="flex shrink-0 items-center justify-between gap-2 border-t pt-2.5"
        style="border-color: var(--border-grid);"
      >
        <span class="text-[11px]" style="color: var(--text-muted);">
          {d.quickadd.hintEsc}
        </span>
        <button
          type="submit"
          disabled={!quickTitle.trim() || saving}
          class="inline-flex items-center gap-1.5 rounded-full px-4 py-1.5 text-[12px] font-semibold disabled:opacity-45"
          style="background-color: var(--accent); color: var(--on-accent);"
        >
          <span>{d.quickadd.stepNext}</span>
          <ArrowRight size={14} />
        </button>
      </div>
    {:else}
      <!-- Step 2: Structured Schedule, Calendar, Location -->
      <div class="flex-1 space-y-2.5 overflow-y-auto pr-0.5">
        <div class="flex items-center gap-2">
          <button
            type="button"
            onclick={() => {
              step = 1;
              formError = null;
              requestAnimationFrame(() => inputEl?.focus({ preventScroll: true }));
            }}
            aria-label={d.common.back}
            title={d.quickadd.hintBack}
            class="gm3-hover-surface flex h-7 w-7 shrink-0 items-center justify-center rounded-full"
            style="color: var(--text-secondary);"
          >
            <ArrowLeft size={16} />
          </button>
          <input
            bind:this={step2TitleEl}
            bind:value={quickTitle}
            type="text"
            placeholder={d.editor.summaryPlaceholder}
            class="min-w-0 flex-1 border-b-2 bg-transparent pb-1 text-[16px] font-medium outline-none"
            style="border-color: var(--accent); color: var(--text-primary);"
          />
        </div>

        <!-- Time Range vs All Day Segmented Toggle -->
        <div
          class="inline-flex w-full rounded-full border p-0.5 text-[12px] font-medium"
          style="background-color: var(--bg-surface); border-color: var(--border-subtle);"
          role="group"
          aria-label={d.detail.schedule}
        >
          <button
            type="button"
            aria-pressed={!isAllDay}
            onclick={() => {
              isAllDay = false;
              endDate = startDate;
              formError = null;
            }}
            class="flex-1 rounded-full py-1 text-center"
            style={!isAllDay
              ? 'background-color: var(--accent-container); color: var(--on-accent-container); font-weight: 600;'
              : 'color: var(--text-secondary);'}
          >
            {d.quickadd.timedRange}
          </button>
          <button
            type="button"
            aria-pressed={isAllDay}
            onclick={() => {
              isAllDay = true;
              if (!endDate || endDate < startDate) endDate = startDate;
              formError = null;
            }}
            class="flex-1 rounded-full py-1 text-center"
            style={isAllDay
              ? 'background-color: var(--accent-container); color: var(--on-accent-container); font-weight: 600;'
              : 'color: var(--text-secondary);'}
          >
            {d.quickadd.allDay}
          </button>
        </div>

        <!-- Date/Time Inputs -->
        <div class="flex flex-wrap items-center gap-1.5">
          <input
            type="date"
            bind:value={startDate}
            oninput={() => {
              if (!isAllDay || !endDate || startDate > endDate) {
                endDate = startDate;
              }
            }}
            aria-label={d.editor.startDate}
            class="tabular-nums h-8 min-w-[120px] flex-1 rounded-lg border px-2 text-[12px]"
            style="background-color: var(--bg-surface); border-color: var(--border-subtle); color: var(--text-primary);"
          />
          {#if !isAllDay}
            <input
              type="time"
              bind:value={startTime}
              aria-label={d.editor.startTime}
              class="tabular-nums h-8 w-24 rounded-lg border px-2 text-[12px]"
              style="background-color: var(--bg-surface); border-color: var(--border-subtle); color: var(--text-primary);"
            />
            <span class="px-0.5 text-[11px]" style="color: var(--text-muted);">
              {d.editor.untilWord}
            </span>
            <input
              type="time"
              bind:value={endTime}
              aria-label={d.editor.endTime}
              class="tabular-nums h-8 w-24 rounded-lg border px-2 text-[12px]"
              style="background-color: var(--bg-surface); border-color: var(--border-subtle); color: var(--text-primary);"
            />
          {:else}
            <span class="px-0.5 text-[11px]" style="color: var(--text-muted);">
              {d.editor.untilWord}
            </span>
            <input
              type="date"
              bind:value={endDate}
              aria-label={d.editor.endDate}
              class="tabular-nums h-8 min-w-[120px] flex-1 rounded-lg border px-2 text-[12px]"
              style="background-color: var(--bg-surface); border-color: var(--border-subtle); color: var(--text-primary);"
            />
          {/if}
        </div>

        <!-- Target Calendar & Location -->
        <div class="grid grid-cols-1 gap-2 sm:grid-cols-2">
          <div class="flex items-center gap-1.5">
            <Calendar size={14} class="shrink-0" style="color: var(--text-muted);" />
            <div class="min-w-0 flex-1">
              <Dropdown
                size="sm"
                fullWidth={true}
                ariaLabel={d.quickadd.targetCalendar}
                value={selectedCalendarId}
                leadingDotColor={selectedCalendarDot}
                options={calendarOptions}
                onChange={(v) => (selectedCalendarId = v)}
              />
            </div>
          </div>

          <div
            class="flex h-8 items-center gap-1.5 rounded-lg border px-2.5"
            style="background-color: var(--bg-surface); border-color: var(--border-subtle);"
          >
            <MapPin size={14} class="shrink-0" style="color: var(--text-muted);" />
            <input
              type="text"
              bind:value={location}
              placeholder={d.quickadd.locationPlaceholder}
              class="min-w-0 flex-1 bg-transparent text-[12px] outline-none"
              style="color: var(--text-primary);"
            />
          </div>
        </div>

        {#if formError}
          <p class="text-[11px] font-medium" style="color: var(--danger);">{formError}</p>
        {/if}
      </div>

      <!-- Footer -->
      <div
        class="flex shrink-0 items-center justify-between gap-2 border-t pt-2.5"
        style="border-color: var(--border-grid);"
      >
        <span class="text-[11px]" style="color: var(--text-muted);">
          {d.quickadd.hintBack} · {d.quickadd.hintEnter}
        </span>
        <button
          type="submit"
          disabled={!quickTitle.trim() || saving}
          class="rounded-full px-4 py-1.5 text-[12px] font-semibold disabled:opacity-45"
          style="background-color: var(--accent); color: var(--on-accent);"
        >
          {saving ? d.common.loading : d.quickadd.submit}
        </button>
      </div>
    {/if}
  </form>
</div>
