<script lang="ts">
  import { onMount } from 'svelte';
  import { Calendar, Clock, Repeat, Sparkles, X } from 'lucide-svelte';
  import { appStore, isTauriRuntime } from '../lib/stores/app.svelte';
  import { resolveEventPalette } from '../lib/colors';
  import { i18n } from '../lib/i18n.svelte';
  import { ipc } from '../lib/ipc';
  import { formatParsedTimeSummary, parseQuickAddInput } from '../lib/nlp';
  import { formatRruleDescription } from '../lib/rrule';
  import Dropdown from '../components/Dropdown.svelte';

  const d = $derived(i18n.dict);

  let rawText = $state('');
  let selectedCalendarId = $state('');
  let manualCalOverride = $state(false);
  let saving = $state(false);
  let inputEl: HTMLInputElement | undefined = $state();

  onMount(() => {
    inputEl?.focus();
    let cleanupStore: (() => void) | undefined;
    void appStore.init('quickadd').then((fn) => {
      cleanupStore = fn;
      if (!selectedCalendarId) {
        selectedCalendarId =
          appStore.primaryCalendar?.id ?? appStore.calendars[0]?.id ?? '';
      }
      requestAnimationFrame(() => inputEl?.focus());
    });

    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape' && isTauriRuntime()) {
        e.preventDefault();
        void ipc.closeCurrentWindow();
      }
    };
    window.addEventListener('keydown', onKeyDown);

    return () => {
      window.removeEventListener('keydown', onKeyDown);
      cleanupStore?.();
    };
  });

  const parsed = $derived(
    rawText.trim()
      ? parseQuickAddInput(rawText, { calendars: appStore.calendars })
      : null,
  );

  const calendarOptions = $derived(
    appStore.calendars.map((cal) => ({
      value: cal.id,
      label: cal.summary,
      dotColor: resolveEventPalette(cal.colorId, cal.backgroundColor, appStore.isDark).solidBg,
    })),
  );

  const selectedCalendarDot = $derived(
    calendarOptions.find((o) => o.value === selectedCalendarId)?.dotColor,
  );

  $effect(() => {
    if (!manualCalOverride && parsed?.calendarId) {
      selectedCalendarId = parsed.calendarId;
    } else if (!selectedCalendarId && appStore.primaryCalendar) {
      selectedCalendarId = appStore.primaryCalendar.id;
    }
  });

  async function handleSubmit(e: SubmitEvent) {
    e.preventDefault();
    if (!parsed || saving) return;
    const calId =
      selectedCalendarId ||
      parsed.calendarId ||
      appStore.primaryCalendar?.id ||
      appStore.calendars[0]?.id;
    if (!calId || !isTauriRuntime()) return;

    saving = true;
    try {
      await ipc.createEvent({
        calendarId: calId,
        summary: parsed.summary,
        startAt: parsed.startAt,
        endAt: parsed.endAt,
        startTz: appStore.localTimeZone,
        endTz: appStore.localTimeZone,
        isAllDay: parsed.isAllDay,
        rrule: parsed.rrule,
        useDefaultReminders: true,
      });
      await ipc.closeCurrentWindow();
    } finally {
      saving = false;
    }
  }
</script>

<!-- Instant 0ms Frameless Overlay per Emil Kowalski & DESIGN.md -->
<div
  class="instant-surface flex h-screen w-screen flex-col justify-between overflow-hidden rounded-2xl border p-4"
  style="background-color: var(--bg-elevated); border-color: var(--border-subtle); color: var(--text-primary); box-shadow: var(--shadow-lg);"
>
  <form onsubmit={handleSubmit} class="flex h-full flex-col justify-between gap-3">
    <!-- Top Header & Input -->
    <div>
      <div class="mb-2 flex items-center justify-between">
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

      <input
        bind:this={inputEl}
        bind:value={rawText}
        type="text"
        placeholder={d.quickadd.placeholder}
        class="w-full border-b-2 bg-transparent pb-2 text-[17px] font-medium outline-none"
        style="border-color: var(--accent); color: var(--text-primary);"
      />
    </div>

    <!-- Live Parsed Preview Pills -->
    <div class="flex min-h-[38px] flex-wrap items-center gap-1.5">
      {#if parsed}
        <span
          class="inline-flex items-center gap-1.5 rounded-full px-2.5 py-1 text-[12px] font-medium"
          style="background-color: var(--accent-container); color: var(--on-accent-container);"
        >
          {parsed.summary}
        </span>

        <span
          class="tabular-nums inline-flex items-center gap-1 rounded-full border px-2.5 py-1 text-[11px]"
          style="background-color: var(--bg-surface); border-color: var(--border-subtle); color: var(--text-primary);"
        >
          <Clock size={11} />
          <span>
            {formatParsedTimeSummary(parsed)}
            {#if parsed.isAllDay}
              · {d.quickadd.previewAllDay}
            {/if}
          </span>
        </span>

        {#if parsed.rrule}
          <span
            class="inline-flex items-center gap-1 rounded-full border px-2.5 py-1 text-[11px]"
            style="background-color: var(--bg-surface); border-color: var(--border-subtle); color: var(--text-secondary);"
          >
            <Repeat size={11} />
            <span>{formatRruleDescription(parsed.rrule, i18n.lang)}</span>
          </span>
        {/if}
      {:else}
        <span class="text-[12px]" style="color: var(--text-muted);">
          {d.quickadd.hintEnter} · {d.quickadd.hintEsc}
        </span>
      {/if}
    </div>

    <!-- Bottom Controls: Sub-Calendar Selector + Save -->
    <div
      class="flex items-center justify-between gap-2 border-t pt-2.5"
      style="border-color: var(--border-grid);"
    >
      <div class="flex items-center gap-2 text-[12px]" style="color: var(--text-secondary);">
        <Calendar size={14} />
        <Dropdown
          size="sm"
          ariaLabel={d.editor.calendar}
          value={selectedCalendarId}
          leadingDotColor={selectedCalendarDot}
          options={calendarOptions}
          onChange={(v) => {
            manualCalOverride = true;
            selectedCalendarId = v;
          }}
        />
      </div>

      <div class="flex items-center gap-2">
        <span class="hidden text-[11px] sm:inline" style="color: var(--text-muted);">
          {d.quickadd.hintEnter}
        </span>
        <button
          type="submit"
          disabled={!parsed || saving}
          class="rounded-full px-4 py-1.5 text-[12px] font-semibold disabled:opacity-45"
          style="background-color: var(--accent); color: var(--on-accent);"
        >
          {saving ? d.common.loading : d.quickadd.submit}
        </button>
      </div>
    </div>
  </form>
</div>
