<script lang="ts">
  import { untrack } from 'svelte';
  import {
    Bell,
    Calendar,
    Clock,
    Lock,
    Mail,
    MapPin,
    Palette,
    Plus,
    Trash2,
    Users,
    Video,
    X,
  } from 'lucide-svelte';
  import { appStore } from '../lib/stores/app.svelte';
  import { GOOGLE_EVENT_COLORS, resolveEventPalette } from '../lib/colors';
  import {
    addDaysYmd,
    i18n,
    pad2,
    parseYmd,
    toLocalYmd,
    toUtcRfc3339,
  } from '../lib/i18n.svelte';
  import { formatReminderText } from '../lib/reminders';
  import ReminderEditor from './ReminderEditor.svelte';
  import RruleBuilder from './RruleBuilder.svelte';
  import ScopeDialog from './ScopeDialog.svelte';
  import type {
    AttendeeInput,
    EditScope,
    EventInstance,
    ReminderRule,
    SendUpdates,
  } from '../lib/types';

  interface Props {
    existing?: EventInstance | null;
    initialStart?: Date | null;
    initialEnd?: Date | null;
    onClose: () => void;
    onSaved: (ev: EventInstance) => void;
    onDeleteRequest?: (ev: EventInstance) => void;
  }

  let {
    existing = null,
    initialStart = null,
    initialEnd = null,
    onClose,
    onSaved,
    onDeleteRequest,
  }: Props = $props();

  const d = $derived(i18n.dict);
  const canEditSchedule = $derived(existing ? existing.canEditSchedule : true);
  const isOffline = $derived(appStore.sync.state === 'offline');

  // Form fields
  let summary = $state('');
  let calendarId = $state('');
  let isAllDay = $state(false);
  let startDate = $state('');
  let startTime = $state('09:00');
  let endDate = $state('');
  let endTime = $state('10:00');
  let colorId = $state<string | null>(null);
  let rrule = $state<string | null>(null);
  let location = $state('');
  let description = $state('');
  interface EditorAttendee extends AttendeeInput {
    isOrganizer?: boolean;
  }

  let createMeet = $state(false);
  let attendees = $state<EditorAttendee[]>([]);
  let attendeeInput = $state('');
  let sendUpdates = $state<SendUpdates>('all');
  let useDefaultReminders = $state(true);
  let remindersOverrides = $state<ReminderRule[]>([]);

  let formError = $state<string | null>(null);
  let saving = $state(false);
  let showScopeDialog = $state(false);

  let initializedForKey: string | null = null;

  $effect(() => {
    const key = existing ? existing.instanceKey : '__new__';
    if (initializedForKey === key) return;
    initializedForKey = key;

    untrack(() => {
      if (existing) {
        summary = existing.summary;
        calendarId = existing.calendarId;
        isAllDay = existing.isAllDay;
        if (existing.isAllDay) {
          startDate = existing.startAt.slice(0, 10);
          const endEx = existing.endAt.slice(0, 10);
          endDate = addDaysYmd(endEx, -1);
          if (endDate < startDate) endDate = startDate;
          startTime = '09:00';
          endTime = '10:00';
        } else {
          const s = new Date(existing.startAt);
          const e = new Date(existing.endAt);
          startDate = toLocalYmd(s);
          startTime = `${pad2(s.getHours())}:${pad2(s.getMinutes())}`;
          endDate = toLocalYmd(e);
          endTime = `${pad2(e.getHours())}:${pad2(e.getMinutes())}`;
        }
        colorId = existing.colorId;
        rrule = existing.rrule;
        location = existing.location;
        description = existing.description;
        createMeet = existing.pendingMeet;
        attendees = existing.attendees.map((a) => ({
          email: a.email,
          displayName: a.displayName,
          optional: a.optional,
          isOrganizer: a.organizer,
        }));
        sendUpdates = existing.pendingSendUpdates ?? 'all';
        useDefaultReminders = existing.useDefaultReminders;
        remindersOverrides = [...existing.remindersOverrides];
      } else {
        const s = initialStart ?? new Date(new Date().setMinutes(0, 0, 0) + 3600_000);
        const e = initialEnd ?? new Date(s.getTime() + 3600_000);
        summary = '';
        calendarId = appStore.primaryCalendar?.id ?? appStore.calendars[0]?.id ?? '';
        isAllDay = false;
        startDate = toLocalYmd(s);
        startTime = `${pad2(s.getHours())}:${pad2(s.getMinutes())}`;
        endDate = toLocalYmd(e);
        endTime = `${pad2(e.getHours())}:${pad2(e.getMinutes())}`;
        colorId = null;
        rrule = null;
        location = '';
        description = '';
        createMeet = false;
        attendees = [];
        sendUpdates = 'all';
        useDefaultReminders = true;
        remindersOverrides = [];
      }
    });
  });

  const selectedCalendar = $derived(
    appStore.calendars.find((c) => c.id === calendarId) ?? appStore.primaryCalendar,
  );

  // Live inherited reminder rules from selected sub-calendar & all-day state
  const inheritedCalendarRules = $derived(
    selectedCalendar
      ? isAllDay
        ? selectedCalendar.allDayDefaultReminders
        : selectedCalendar.defaultReminders
      : [],
  );

  const anchorDate = $derived(startDate ? parseYmd(startDate) : new Date());

  function addAttendeeEmail() {
    const raw = attendeeInput.trim();
    if (!raw || !raw.includes('@')) return;
    if (attendees.some((a) => a.email.toLowerCase() === raw.toLowerCase())) {
      attendeeInput = '';
      return;
    }
    attendees = [...attendees, { email: raw, optional: false }];
    attendeeInput = '';
  }

  function removeAttendee(email: string) {
    attendees = attendees.filter((a) => a.email !== email);
  }

  function buildUtcRange(): { startAt: string; endAt: string } | null {
    if (isAllDay) {
      if (!startDate || !endDate || endDate < startDate) return null;
      return {
        startAt: startDate,
        endAt: addDaysYmd(endDate, 1),
      };
    }
    const [sh, sm] = startTime.split(':').map(Number);
    const [eh, em] = endTime.split(':').map(Number);
    const s = parseYmd(startDate);
    s.setHours(sh || 0, sm || 0, 0, 0);
    const e = parseYmd(endDate);
    e.setHours(eh || 0, em || 0, 0, 0);
    if (e <= s) return null;
    return {
      startAt: toUtcRfc3339(s),
      endAt: toUtcRfc3339(e),
    };
  }

  async function commitSave(scope: EditScope = 'all') {
    formError = null;
    if (canEditSchedule && !summary.trim()) {
      formError = d.editor.validationSummaryRequired;
      return;
    }

    const range = canEditSchedule ? buildUtcRange() : null;
    if (canEditSchedule && !range) {
      formError = d.editor.validationDateOrder;
      return;
    }

    saving = true;
    const attendeePayload: AttendeeInput[] = attendees.map((a) => ({
      email: a.email,
      displayName: a.displayName,
      optional: a.optional,
    }));
    try {
      if (!existing) {
        const created = await appStore.createEvent({
          calendarId,
          summary: summary.trim(),
          description: description.trim() || undefined,
          location: location.trim() || undefined,
          startAt: range!.startAt,
          endAt: range!.endAt,
          startTz: appStore.localTimeZone,
          endTz: appStore.localTimeZone,
          isAllDay,
          colorId,
          rrule,
          useDefaultReminders,
          remindersOverrides: useDefaultReminders ? [] : remindersOverrides,
          attendees: attendeePayload.length > 0 ? attendeePayload : undefined,
          createMeet,
          sendUpdates: attendeePayload.length > 0 ? sendUpdates : undefined,
        });
        if (created) onSaved(created);
      } else if (!canEditSchedule) {
        const updated = await appStore.updateEvent({
          eventId: existing.eventId,
          scope: existing.isRecurring ? scope : 'single',
          instanceStart: existing.originalStartTime ?? existing.startAt,
          colorId,
          clearColorId: colorId === null && existing.colorId !== null,
          useDefaultReminders,
          remindersOverrides: useDefaultReminders ? [] : remindersOverrides,
        });
        if (updated) onSaved(updated);
      } else {
        const updated = await appStore.updateEvent({
          eventId: existing.eventId,
          scope: existing.isRecurring ? scope : 'all',
          instanceStart: existing.originalStartTime ?? existing.startAt,
          calendarId,
          summary: summary.trim(),
          description,
          location,
          startAt: range!.startAt,
          endAt: range!.endAt,
          startTz: appStore.localTimeZone,
          endTz: appStore.localTimeZone,
          isAllDay,
          colorId,
          clearColorId: colorId === null && existing.colorId !== null,
          rrule,
          clearRrule: rrule === null && existing.rrule !== null,
          useDefaultReminders,
          remindersOverrides: useDefaultReminders ? [] : remindersOverrides,
          attendees: attendeePayload,
          createMeet,
          sendUpdates: attendeePayload.length > 0 ? sendUpdates : undefined,
        });
        if (updated) onSaved(updated);
      }
    } finally {
      saving = false;
    }
  }

  function handleSubmit(e: SubmitEvent) {
    e.preventDefault();
    formError = null;
    if (canEditSchedule && !summary.trim()) {
      formError = d.editor.validationSummaryRequired;
      return;
    }
    if (canEditSchedule && !buildUtcRange()) {
      formError = d.editor.validationDateOrder;
      return;
    }
    if (existing?.isRecurring) {
      showScopeDialog = true;
      return;
    }
    void commitSave('all');
  }
</script>

<div
  class="gm3-backdrop fixed inset-0 z-50 flex items-center justify-center p-3 sm:p-5"
  style="background-color: var(--bg-scrim);"
>
  <div
    role="dialog"
    aria-modal="true"
    aria-labelledby="event-editor-title"
    tabindex="-1"
    class="gm3-modal-surface flex max-h-[92vh] w-full max-w-2xl flex-col overflow-hidden rounded-2xl border"
    style="background-color: var(--bg-elevated); border-color: var(--border-subtle); box-shadow: var(--shadow-lg);"
  >
    <form onsubmit={handleSubmit} class="flex min-h-0 flex-1 flex-col overflow-hidden">
    <!-- Header -->
    <div
      class="flex items-center justify-between border-b px-5 py-3.5"
      style="border-color: var(--border-grid);"
    >
      <h2 id="event-editor-title" class="text-[18px] font-semibold" style="color: var(--text-primary);">
        {existing ? d.editor.editTitle : d.editor.createTitle}
      </h2>

      <div class="flex items-center gap-1">
        {#if existing && existing.canEditSchedule && onDeleteRequest}
          <button
            type="button"
            onclick={() => onDeleteRequest(existing)}
            aria-label={d.common.delete}
            class="gm3-pressable gm3-hover-surface flex h-8 w-8 items-center justify-center rounded-full"
            style="color: var(--danger);"
          >
            <Trash2 size={16} />
          </button>
        {/if}
        <button
          type="button"
          onclick={onClose}
          aria-label={d.common.close}
          class="gm3-pressable gm3-hover-surface flex h-8 w-8 items-center justify-center rounded-full"
          style="color: var(--text-secondary);"
        >
          <X size={18} />
        </button>
      </div>
    </div>

    <!-- Scrollable Form Body -->
    <div class="flex-1 space-y-4 overflow-y-auto px-5 py-4">
      {#if !canEditSchedule}
        <div
          class="flex items-start gap-2.5 rounded-xl border p-3 text-[12px]"
          style="background-color: var(--warning-bg); border-color: var(--warning-border); color: var(--warning);"
        >
          <Lock size={15} class="mt-0.5 shrink-0" />
          <span>{d.editor.readOnlyScheduleNotice}</span>
        </div>
      {/if}

      {#if formError}
        <div
          class="rounded-xl border px-3 py-2 text-[12px] font-medium"
          style="background-color: var(--danger-bg); border-color: var(--danger-border); color: var(--danger);"
        >
          {formError}
        </div>
      {/if}

      <!-- Title -->
      <div>
        <input
          type="text"
          disabled={!canEditSchedule}
          bind:value={summary}
          placeholder={d.editor.summaryPlaceholder}
          class="w-full border-b-2 bg-transparent pb-2 text-[20px] font-medium outline-none disabled:opacity-60"
          style="border-color: var(--accent); color: var(--text-primary);"
        />
      </div>

      <!-- Date, Time & All-Day -->
      <div class="space-y-2.5 rounded-xl border p-3.5" style="background-color: var(--bg-surface); border-color: var(--border-grid);">
        <div class="flex items-center justify-between gap-2">
          <div class="flex items-center gap-2 text-[13px] font-medium" style="color: var(--text-secondary);">
            <Clock size={15} />
            <span>{d.detail.schedule}</span>
          </div>
          <label class="flex items-center gap-2 text-[12px] font-medium" style="color: var(--text-primary);">
            <input
              type="checkbox"
              disabled={!canEditSchedule}
              bind:checked={isAllDay}
            />
            <span>{d.common.allDay}</span>
          </label>
        </div>

        <div class="grid grid-cols-1 gap-2 sm:grid-cols-2">
          <div class="flex items-center gap-2">
            <input
              type="date"
              disabled={!canEditSchedule}
              bind:value={startDate}
              aria-label={d.editor.startDate}
              class="tabular-nums h-9 flex-1 rounded-lg border px-2.5 text-[13px] disabled:opacity-60"
              style="background-color: var(--bg-elevated); border-color: var(--border-subtle); color: var(--text-primary);"
            />
            {#if !isAllDay}
              <input
                type="time"
                disabled={!canEditSchedule}
                bind:value={startTime}
                aria-label={d.editor.startTime}
                class="tabular-nums h-9 w-28 rounded-lg border px-2 text-[13px] disabled:opacity-60"
                style="background-color: var(--bg-elevated); border-color: var(--border-subtle); color: var(--text-primary);"
              />
            {/if}
          </div>

          <div class="flex items-center gap-2">
            <input
              type="date"
              disabled={!canEditSchedule}
              bind:value={endDate}
              aria-label={d.editor.endDate}
              class="tabular-nums h-9 flex-1 rounded-lg border px-2.5 text-[13px] disabled:opacity-60"
              style="background-color: var(--bg-elevated); border-color: var(--border-subtle); color: var(--text-primary);"
            />
            {#if !isAllDay}
              <input
                type="time"
                disabled={!canEditSchedule}
                bind:value={endTime}
                aria-label={d.editor.endTime}
                class="tabular-nums h-9 w-28 rounded-lg border px-2 text-[13px] disabled:opacity-60"
                style="background-color: var(--bg-elevated); border-color: var(--border-subtle); color: var(--text-primary);"
              />
            {/if}
          </div>
        </div>

        {#if !isAllDay}
          <div class="text-[11px]" style="color: var(--text-muted);">
            {d.editor.timezone}: {appStore.localTimeZone}
          </div>
        {/if}

        <!-- Custom RRULE Builder -->
        <div class="pt-1">
          <RruleBuilder
            value={rrule}
            {anchorDate}
            disabled={!canEditSchedule}
            onChange={(next) => (rrule = next)}
          />
        </div>
      </div>

      <!-- Sub-Calendar & Event Color -->
      <div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
        <div>
          <label class="mb-1 flex items-center gap-1.5 text-[12px] font-medium" style="color: var(--text-secondary);">
            <Calendar size={14} />
            <span>{d.editor.calendar}</span>
          </label>
          <select
            disabled={!canEditSchedule}
            bind:value={calendarId}
            class="h-9 w-full rounded-lg border px-2.5 text-[13px] disabled:opacity-60"
            style="background-color: var(--bg-surface); border-color: var(--border-subtle); color: var(--text-primary);"
          >
            {#each appStore.calendars as cal (cal.id)}
              <option value={cal.id}>{cal.summary}</option>
            {/each}
          </select>
        </div>

        <div>
          <span class="mb-1 flex items-center gap-1.5 text-[12px] font-medium" style="color: var(--text-secondary);">
            <Palette size={14} />
            <span>{d.editor.color}</span>
          </span>
          <div class="flex flex-wrap items-center gap-1.5 pt-1">
            <!-- Calendar default dot -->
            <button
              type="button"
              title={d.editor.calendarColorDefault}
              onclick={() => (colorId = null)}
              class="gm3-pressable flex h-6 w-6 items-center justify-center rounded-full border-2"
              style="background-color: {selectedCalendar?.backgroundColor ?? '#1A73E8'}; border-color: {colorId === null
                ? 'var(--text-primary)'
                : 'transparent'};"
            >
              {#if colorId === null}
                <span class="h-1.5 w-1.5 rounded-full bg-white"></span>
              {/if}
            </button>

            {#each GOOGLE_EVENT_COLORS as c (c.id)}
              {@const selected = colorId === c.id}
              <button
                type="button"
                title={i18n.lang === 'en' ? c.nameEn : c.nameId}
                onclick={() => (colorId = c.id)}
                class="gm3-pressable flex h-6 w-6 items-center justify-center rounded-full border-2"
                style="background-color: {c.hex}; border-color: {selected
                  ? 'var(--text-primary)'
                  : 'transparent'};"
              >
                {#if selected}
                  <span class="h-1.5 w-1.5 rounded-full bg-white"></span>
                {/if}
              </button>
            {/each}
          </div>
        </div>
      </div>

      <!-- Google Meet Conferencing -->
      <div
        class="flex flex-wrap items-center justify-between gap-2 rounded-xl border px-3.5 py-2.5"
        style="background-color: var(--bg-surface); border-color: var(--border-grid);"
      >
        <label class="flex items-center gap-2.5 text-[13px] font-medium" style="color: var(--text-primary);">
          <input
            type="checkbox"
            disabled={!canEditSchedule || Boolean(existing?.meetingUrl)}
            bind:checked={createMeet}
          />
          <Video size={16} style="color: var(--accent);" />
          <span>
            {existing?.meetingUrl ? d.editor.googleMeetActive : d.editor.googleMeet}
          </span>
        </label>

        {#if (createMeet && isOffline) || existing?.pendingMeet}
          <span
            class="rounded-full px-2.5 py-0.5 text-[11px] font-medium"
            style="background-color: var(--warning-bg); color: var(--warning);"
          >
            {d.common.pendingUntilOnline}
          </span>
        {/if}
      </div>

      <!-- Location & Description -->
      <div class="space-y-2.5">
        <div class="flex items-center gap-2">
          <MapPin size={15} class="shrink-0" style="color: var(--text-muted);" />
          <input
            type="text"
            disabled={!canEditSchedule}
            bind:value={location}
            placeholder={d.editor.locationPlaceholder}
            class="h-9 flex-1 rounded-lg border px-3 text-[13px] disabled:opacity-60"
            style="background-color: var(--bg-surface); border-color: var(--border-subtle); color: var(--text-primary);"
          />
        </div>
        <textarea
          rows={3}
          disabled={!canEditSchedule}
          bind:value={description}
          placeholder={d.editor.descriptionPlaceholder}
          class="w-full rounded-lg border p-3 text-[13px] disabled:opacity-60"
          style="background-color: var(--bg-surface); border-color: var(--border-subtle); color: var(--text-primary);"
        ></textarea>
      </div>

      <!-- Attendees & sendUpdates -->
      <div class="space-y-2.5 rounded-xl border p-3.5" style="background-color: var(--bg-surface); border-color: var(--border-grid);">
        <div class="flex items-center gap-2 text-[13px] font-semibold" style="color: var(--text-primary);">
          <Users size={15} />
          <span>{d.editor.attendees}</span>
        </div>

        <div class="flex items-center gap-2">
          <input
            type="email"
            disabled={!canEditSchedule}
            bind:value={attendeeInput}
            onkeydown={(e) => {
              if (e.key === 'Enter') {
                e.preventDefault();
                addAttendeeEmail();
              }
            }}
            placeholder={d.editor.attendeePlaceholder}
            class="h-8 flex-1 rounded-lg border px-2.5 text-[12px] disabled:opacity-60"
            style="background-color: var(--bg-elevated); border-color: var(--border-subtle); color: var(--text-primary);"
          />
          <button
            type="button"
            disabled={!canEditSchedule}
            onclick={addAttendeeEmail}
            class="gm3-pressable inline-flex h-8 items-center gap-1 rounded-lg border px-3 text-[12px] font-medium disabled:opacity-50"
            style="background-color: var(--bg-elevated); border-color: var(--border-subtle); color: var(--text-primary);"
          >
            <Plus size={14} />
            <span>{d.common.add}</span>
          </button>
        </div>

        {#if attendees.length > 0}
          <div class="flex flex-wrap gap-1.5">
            {#each attendees as att (att.email)}
              <span
                class="inline-flex items-center gap-1.5 rounded-full border px-2.5 py-0.5 text-[12px]"
                style="background-color: var(--bg-elevated); border-color: var(--border-subtle); color: var(--text-primary);"
              >
                <span>{att.displayName || att.email}</span>
                {#if att.isOrganizer}
                  <span class="text-[10px] font-medium" style="color: var(--text-muted);">
                    · {d.detail.organizer}
                  </span>
                {:else if canEditSchedule}
                  <button
                    type="button"
                    onclick={() => removeAttendee(att.email)}
                    class="rounded-full opacity-70 hover:opacity-100"
                    aria-label={d.common.delete}
                  >
                    <X size={12} />
                  </button>
                {/if}
              </span>
            {/each}
          </div>

          <div class="flex flex-wrap items-center justify-between gap-2 border-t pt-2" style="border-color: var(--border-grid);">
            <label class="flex items-center gap-2 text-[12px]" style="color: var(--text-secondary);">
              <Mail size={14} />
              <span>{d.editor.sendUpdates}</span>
              <select
                disabled={!canEditSchedule}
                bind:value={sendUpdates}
                class="h-7 rounded-lg border px-2 text-[12px]"
                style="background-color: var(--bg-elevated); border-color: var(--border-subtle); color: var(--text-primary);"
              >
                <option value="all">{d.editor.sendUpdatesAll}</option>
                <option value="externalOnly">{d.editor.sendUpdatesExternal}</option>
                <option value="none">{d.editor.sendUpdatesNone}</option>
              </select>
            </label>

            {#if (isOffline && sendUpdates !== 'none') || existing?.pendingSendUpdates}
              <span
                class="rounded-full px-2.5 py-0.5 text-[11px] font-medium"
                style="background-color: var(--warning-bg); color: var(--warning);"
              >
                {d.common.pendingUntilOnline}
              </span>
            {/if}
          </div>
        {/if}
      </div>

      <!-- Exact Google Calendar Multi-Reminder Editor -->
      <div class="space-y-3 rounded-xl border p-3.5" style="background-color: var(--bg-surface); border-color: var(--border-grid);">
        <div class="flex items-center gap-2 text-[13px] font-semibold" style="color: var(--text-primary);">
          <Bell size={15} />
          <span>{d.reminders.sectionTitle}</span>
        </div>

        <div class="flex flex-wrap gap-3 text-[12px]">
          <label class="flex cursor-pointer items-center gap-2">
            <input
              type="radio"
              name="reminder-mode"
              checked={useDefaultReminders}
              onchange={() => (useDefaultReminders = true)}
            />
            <span class="font-medium">{d.reminders.useCalendarDefault}</span>
          </label>
          <label class="flex cursor-pointer items-center gap-2">
            <input
              type="radio"
              name="reminder-mode"
              checked={!useDefaultReminders}
              onchange={() => (useDefaultReminders = false)}
            />
            <span class="font-medium">{d.reminders.customReminders}</span>
          </label>
        </div>

        {#if useDefaultReminders}
          {@const calPal = selectedCalendar
            ? resolveEventPalette(selectedCalendar.colorId, selectedCalendar.backgroundColor, appStore.isDark)
            : null}
          <div
            class="rounded-lg border px-3 py-2 text-[12px]"
            style="background-color: var(--bg-elevated); border-color: var(--border-grid);"
          >
            <div class="mb-1 flex items-center gap-1.5 font-medium" style="color: var(--text-secondary);">
              {#if calPal && selectedCalendar}
                <span class="h-2.5 w-2.5 rounded-full" style="background-color: {calPal.solidBg};"></span>
                <span>{selectedCalendar.summary}:</span>
              {:else}
                <span>{d.reminders.calendarDefaultsPreview}</span>
              {/if}
            </div>
            {#if inheritedCalendarRules.length === 0}
              <div style="color: var(--text-muted);">{d.reminders.calendarDefaultsEmpty}</div>
            {:else}
              <ul class="space-y-0.5" style="color: var(--text-primary);">
                {#each inheritedCalendarRules as r, idx (`inh-${idx}-${r.method}-${r.minutes}`)}
                  <li>• {formatReminderText(r, i18n.lang, { includeMethod: true })}</li>
                {/each}
              </ul>
            {/if}
          </div>
        {:else}
          <ReminderEditor
            rules={remindersOverrides}
            onChange={(next) => (remindersOverrides = next)}
            emptyHint={d.reminders.customEmptySilent}
          />
        {/if}
      </div>
    </div>

    <!-- Footer -->
    <div
      class="flex items-center justify-end gap-2 border-t px-5 py-3.5"
      style="border-color: var(--border-grid); background-color: var(--bg-surface);"
    >
      <button
        type="button"
        onclick={onClose}
        class="gm3-pressable gm3-hover-surface rounded-full px-4 py-1.5 text-[13px] font-medium"
        style="color: var(--text-secondary);"
      >
        {d.common.cancel}
      </button>
      <button
        type="submit"
        disabled={saving}
        class="gm3-pressable rounded-full px-5 py-1.5 text-[13px] font-semibold disabled:opacity-50"
        style="background-color: var(--accent); color: var(--on-accent);"
      >
        {saving ? d.common.loading : d.common.save}
      </button>
    </div>
    </form>
  </div>
</div>

{#if showScopeDialog}
  <ScopeDialog
    mode="edit"
    allowThisAndFollowing={canEditSchedule}
    onSelect={(scope) => {
      showScopeDialog = false;
      void commitSave(scope);
    }}
    onCancel={() => (showScopeDialog = false)}
  />
{/if}
