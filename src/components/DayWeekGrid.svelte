<script lang="ts">
  import { onMount } from 'svelte';
  import { AlertTriangle, Check, Repeat, Video } from 'lucide-svelte';
  import { appStore } from '../lib/stores/app.svelte';
  import { resolveEventPalette } from '../lib/colors';
  import {
    formatTimeStr,
    getWeekDates,
    i18n,
    isSameLocalDay,
    pad2,
    toLocalYmd,
    toUtcRfc3339,
  } from '../lib/i18n.svelte';
  import { packAllDayEventsForSpan, packTimedEventsForDay } from '../lib/layout';
  import type { EventInstance, TaskRecord } from '../lib/types';

  interface Props {
    daysCount: 1 | 7;
    selectedEventKey?: string | null;
    onSelectEvent: (ev: EventInstance, anchorRect?: DOMRect) => void;
    onContextEvent: (ev: EventInstance, x: number, y: number) => void;
    onSlotCreate: (start: Date, end: Date) => void;
    onRescheduleEvent: (
      ev: EventInstance,
      newStartAt: string,
      newEndAt: string,
      kind: 'move' | 'resize',
    ) => void;
  }

  let {
    daysCount,
    selectedEventKey = null,
    onSelectEvent,
    onContextEvent,
    onSlotCreate,
    onRescheduleEvent,
  }: Props = $props();

  const d = $derived(i18n.dict);
  const hourHeight = $derived(appStore.settings.density === 'compact' ? 44 : 60);
  const totalGridHeight = $derived(hourHeight * 24);
  const today = $derived(new Date(appStore.nowMs));

  const days = $derived.by(() => {
    if (daysCount === 1) {
      const a = appStore.selectedDate;
      return [new Date(a.getFullYear(), a.getMonth(), a.getDate(), 0, 0, 0, 0)];
    }
    return getWeekDates(appStore.selectedDate, appStore.settings.weekStartsOn);
  });

  const allDaySpans = $derived(
    packAllDayEventsForSpan(appStore.events, days[0], days.length),
  );

  const allDayMaxRows = $derived(
    allDaySpans.reduce((max, s) => Math.max(max, s.row + 1), 0),
  );

  const tasksByDay = $derived.by(() => {
    const map = new Map<string, TaskRecord[]>();
    if (!appStore.settings.showTasksInAllDay) return map;
    for (const t of appStore.tasks) {
      if (!t.dueDate) continue;
      const ymd = t.dueDate.slice(0, 10);
      const list = map.get(ymd) ?? [];
      list.push(t);
      map.set(ymd, list);
    }
    return map;
  });

  const hasAllDayTasks = $derived(
    days.some((day) => (tasksByDay.get(toLocalYmd(day))?.length ?? 0) > 0),
  );

  const packedByDay = $derived(
    days.map((day) => packTimedEventsForDay(appStore.events, day)),
  );

  const nowMinutesOfDay = $derived(
    today.getHours() * 60 + today.getMinutes() + today.getSeconds() / 60,
  );
  const nowTopPx = $derived((nowMinutesOfDay / 1440) * totalGridHeight);

  const hours = Array.from({ length: 24 }, (_, i) => i);

  let scrollEl: HTMLDivElement | undefined = $state();
  let gridColumnsEl: HTMLDivElement | undefined = $state();

  onMount(() => {
    if (scrollEl) {
      const targetHour = Math.max(0, Math.min(16, new Date().getHours() - 2));
      scrollEl.scrollTop =
        appStore.gridScrollTop !== null ? appStore.gridScrollTop : targetHour * hourHeight;
    }
  });

  function formatHourLabel(hour: number): string {
    if (hour === 0) return '';
    if (appStore.settings.timeFormat === '24h') {
      return `${pad2(hour)}:00`;
    }
    const h12 = hour % 12 === 0 ? 12 : hour % 12;
    return `${h12} ${hour < 12 ? 'AM' : 'PM'}`;
  }

  function handleEmptySlotClick(day: Date, e: MouseEvent) {
    if ((e.target as HTMLElement).closest('[data-event-card]')) return;
    const rect = (e.currentTarget as HTMLElement).getBoundingClientRect();
    const y = Math.max(0, e.clientY - rect.top);
    const rawMins = (y / totalGridHeight) * 1440;
    const snappedStartMin = Math.floor(rawMins / 30) * 30;
    const start = new Date(
      day.getFullYear(),
      day.getMonth(),
      day.getDate(),
      Math.floor(snappedStartMin / 60),
      snappedStartMin % 60,
      0,
      0,
    );
    const end = new Date(start.getTime() + 60 * 60_000);
    onSlotCreate(start, end);
  }

  // Discrete drag preview badge state (only updated when snapped 15-min slot changes)
  let activeDragPreview = $state<{ key: string; label: string } | null>(null);

  function startEventPointerInteraction(
    e: PointerEvent,
    ev: EventInstance,
    colIdx: number,
    packedStartMin: number,
  ) {
    if (e.button !== 0) return;
    const target = e.target as HTMLElement;
    const isResize = Boolean(target.closest('[data-resize-handle]'));
    const cardEl = e.currentTarget as HTMLElement;
    const origHeightPx = cardEl.offsetHeight;
    const startX = e.clientX;
    const startY = e.clientY;
    const origStartMs = Date.parse(ev.startAt);
    const origEndMs = Date.parse(ev.endAt);
    const origDurMin = Math.max(15, Math.round((origEndMs - origStartMs) / 60_000));
    const colWidth = gridColumnsEl ? gridColumnsEl.clientWidth / days.length : 120;

    let activated = false;
    let lastSnappedMinDelta = 0;
    let lastDayDelta = 0;

    function updatePreview(dayDelta: number, minDelta: number) {
      const shiftedStart = new Date(
        origStartMs + dayDelta * 86_400_000 + minDelta * 60_000,
      );
      const shiftedEnd = isResize
        ? new Date(origStartMs + Math.max(15, origDurMin + minDelta) * 60_000)
        : new Date(origEndMs + dayDelta * 86_400_000 + minDelta * 60_000);
      const label = `${formatTimeStr(shiftedStart, appStore.settings.timeFormat)} – ${formatTimeStr(
        shiftedEnd,
        appStore.settings.timeFormat,
      )}`;
      activeDragPreview = { key: ev.instanceKey, label };
    }

    function onMove(moveEv: PointerEvent) {
      const dx = moveEv.clientX - startX;
      const dy = moveEv.clientY - startY;

      if (!activated) {
        if (Math.hypot(dx, dy) < 5) return;
        if (!ev.canEditSchedule) return;
        activated = true;
        cardEl.classList.add('event-dragging');
        try {
          cardEl.setPointerCapture(moveEv.pointerId);
        } catch {
          // ignore if capture unavailable
        }
      }

      const rawMinDelta = (dy / hourHeight) * 60;
      const snapStep = moveEv.shiftKey ? 30 : 15;
      let snappedMinDelta = Math.round(rawMinDelta / snapStep) * snapStep;

      if (isResize) {
        const minDeltaAllowed = 15 - origDurMin;
        snappedMinDelta = Math.max(minDeltaAllowed, snappedMinDelta);
        const clampedMaxMin = 1440 - packedStartMin;
        const nextDur = Math.min(clampedMaxMin, Math.max(15, origDurMin + snappedMinDelta));
        const nextHeight = (nextDur / 60) * hourHeight;
        cardEl.style.height = `${nextHeight}px`;

        if (snappedMinDelta !== lastSnappedMinDelta) {
          lastSnappedMinDelta = snappedMinDelta;
          updatePreview(0, snappedMinDelta);
        }
      } else {
        let dayDelta = days.length > 1 ? Math.round(dx / colWidth) : 0;
        dayDelta = Math.max(-colIdx, Math.min(days.length - 1 - colIdx, dayDelta));

        // Clamp within 00:00..23:45 on target day
        const minAllowed = -packedStartMin;
        const maxAllowed = 1425 - packedStartMin;
        snappedMinDelta = Math.max(minAllowed, Math.min(maxAllowed, snappedMinDelta));

        const tx = dayDelta * colWidth;
        const ty = (snappedMinDelta / 60) * hourHeight;
        cardEl.style.transform = `translate3d(${tx}px, ${ty}px, 0)`;

        if (snappedMinDelta !== lastSnappedMinDelta || dayDelta !== lastDayDelta) {
          lastSnappedMinDelta = snappedMinDelta;
          lastDayDelta = dayDelta;
          updatePreview(dayDelta, snappedMinDelta);
        }
      }
    }

    function cleanup() {
      cardEl.classList.remove('event-dragging');
      cardEl.style.transform = '';
      if (isResize) {
        cardEl.style.height = `${origHeightPx}px`;
        requestAnimationFrame(() => {
          cardEl.style.height = '';
        });
      }
      activeDragPreview = null;
      window.removeEventListener('pointermove', onMove);
      window.removeEventListener('pointerup', onUp);
      window.removeEventListener('pointercancel', onCancel);
    }

    function onUp() {
      const wasActivated = activated;
      const finalDayDelta = lastDayDelta;
      const finalMinDelta = lastSnappedMinDelta;
      cleanup();

      if (!wasActivated) {
        onSelectEvent(ev, cardEl.getBoundingClientRect());
        return;
      }

      if (isResize) {
        if (finalMinDelta === 0) return;
        const newEndMs = origStartMs + Math.max(15, origDurMin + finalMinDelta) * 60_000;
        onRescheduleEvent(
          ev,
          toUtcRfc3339(new Date(origStartMs)),
          toUtcRfc3339(new Date(newEndMs)),
          'resize',
        );
      } else {
        if (finalDayDelta === 0 && finalMinDelta === 0) return;
        const shiftMs = finalDayDelta * 86_400_000 + finalMinDelta * 60_000;
        onRescheduleEvent(
          ev,
          toUtcRfc3339(new Date(origStartMs + shiftMs)),
          toUtcRfc3339(new Date(origEndMs + shiftMs)),
          'move',
        );
      }
    }

    function onCancel() {
      cleanup();
    }

    window.addEventListener('pointermove', onMove);
    window.addEventListener('pointerup', onUp);
    window.addEventListener('pointercancel', onCancel);
  }
</script>

<div class="flex h-full flex-col overflow-hidden select-none">
  <!-- Sticky Day Headers + All-Day Strip -->
  <div
    class="shrink-0 border-b"
    style="border-color: var(--border-subtle); background-color: var(--bg-canvas);"
  >
    <!-- Weekday + Date Row -->
    <div class="flex">
      <div
        class="w-14 shrink-0 border-r py-2 text-right pr-2 text-[11px]"
        style="border-color: var(--border-grid); color: var(--text-muted);"
      >
        {appStore.localTimeZone.split('/').pop()?.replace('_', ' ') ?? ''}
      </div>
      <div
        class="grid flex-1"
        style="grid-template-columns: repeat({days.length}, minmax(0, 1fr));"
      >
        {#each days as day (day.getTime())}
          {@const isTodayDay = isSameLocalDay(day, today)}
          <div
            class="flex flex-col items-center justify-center border-r py-2 last:border-r-0"
            style="border-color: var(--border-grid);"
          >
            <span
              class="text-[11px] font-semibold uppercase tracking-wide"
              style="color: {isTodayDay ? 'var(--accent)' : 'var(--text-muted)'};"
            >
              {d.weekdays.short[day.getDay()]}
            </span>
            <span
              class="tabular-nums mt-0.5 flex h-8 w-8 items-center justify-center rounded-full text-[16px] font-medium"
              style={isTodayDay
                ? 'background-color: var(--accent); color: var(--on-accent); font-weight: 600;'
                : 'color: var(--text-primary);'}
            >
              {day.getDate()}
            </span>
          </div>
        {/each}
      </div>
    </div>

    <!-- All-Day & Multi-Day Strip + Dated Tasks -->
    {#if allDaySpans.length > 0 || hasAllDayTasks}
      <div
        class="flex border-t"
        style="border-color: var(--border-grid);"
      >
        <div
          class="flex w-14 shrink-0 items-center justify-end border-r pr-2 text-[10px] font-medium"
          style="border-color: var(--border-grid); color: var(--text-muted);"
        >
          {d.common.allDay}
        </div>
        <div class="relative flex-1 py-1">
          {#if allDaySpans.length > 0}
            <div
              class="relative w-full"
              style="height: {allDayMaxRows * 24}px;"
            >
              {#each allDaySpans as span (span.event.instanceKey)}
                {@const pal = resolveEventPalette(
                  span.event.colorId,
                  span.event.effectiveColorHex,
                  appStore.isDark,
                )}
                {@const leftPct = (span.startCol / days.length) * 100}
                {@const widthPct = (span.spanCols / days.length) * 100}
                {@const isActive = selectedEventKey === span.event.instanceKey}
                <button
                  type="button"
                  data-event-card
                  data-event-key={span.event.instanceKey}
                  onclick={(e) =>
                    onSelectEvent(
                      span.event,
                      (e.currentTarget as HTMLElement).getBoundingClientRect(),
                    )}
                  oncontextmenu={(e) => {
                    e.preventDefault();
                    e.stopPropagation();
                    onContextEvent(span.event, e.clientX, e.clientY);
                  }}
                  class="gm3-pressable absolute flex h-[21px] items-center gap-1.5 overflow-hidden rounded-md px-2 text-left text-[11px] font-medium {isActive
                    ? 'gm3-event-active'
                    : ''}"
                  style="top: {span.row * 24}px; left: calc({leftPct}% + 2px); width: calc({widthPct}% - 4px); background-color: {pal.solidBg}; color: {pal.solidText};"
                >
                  <span
                    class="truncate {span.event.selfRsvp === 'declined' ? 'line-through opacity-75' : ''}"
                  >
                    {span.event.summary || d.common.untitledEvent}
                  </span>
                </button>
              {/each}
            </div>
          {/if}

          {#if hasAllDayTasks}
            <div
              class="grid gap-1 px-0.5 pt-0.5"
              style="grid-template-columns: repeat({days.length}, minmax(0, 1fr));"
            >
              {#each days as day (day.getTime())}
                {@const dayTasks = tasksByDay.get(toLocalYmd(day)) ?? []}
                <div class="flex flex-col gap-0.5">
                  {#each dayTasks as task (task.id)}
                    {@const done = task.status === 'completed'}
                    <button
                      type="button"
                      onclick={() => appStore.toggleTask(task.id, !done)}
                      class="gm3-pressable flex items-center gap-1 rounded-md border px-1.5 py-0.5 text-left text-[11px]"
                      style="background-color: var(--bg-surface); border-color: var(--border-subtle); color: var(--text-primary);"
                    >
                      <span
                        class="flex h-3.5 w-3.5 shrink-0 items-center justify-center rounded-sm border"
                        style={done
                          ? 'background-color: var(--accent); border-color: var(--accent); color: var(--on-accent);'
                          : 'border-color: var(--text-muted);'}
                      >
                        {#if done}
                          <Check size={10} strokeWidth={3} />
                        {/if}
                      </span>
                      <span class="truncate {done ? 'line-through opacity-60' : ''}">
                        {task.title}
                      </span>
                    </button>
                  {/each}
                </div>
              {/each}
            </div>
          {/if}
        </div>
      </div>
    {/if}
  </div>

  <!-- Scrollable 24h Time Grid -->
  <div
    bind:this={scrollEl}
    onscroll={() => {
      if (scrollEl) appStore.gridScrollTop = scrollEl.scrollTop;
    }}
    class="flex-1 overflow-y-auto overflow-x-hidden"
  >
    <div class="relative flex" style="height: {totalGridHeight}px;">
      <!-- Hour Gutter -->
      <div
        class="relative w-14 shrink-0 border-r"
        style="border-color: var(--border-grid);"
      >
        {#each hours as hr (hr)}
          <div
            class="tabular-nums absolute right-2 -translate-y-1/2 text-[11px]"
            style="top: {hr * hourHeight}px; color: var(--text-muted);"
          >
            {formatHourLabel(hr)}
          </div>
        {/each}
      </div>

      <!-- Day Columns -->
      <div
        bind:this={gridColumnsEl}
        class="relative grid flex-1"
        style="grid-template-columns: repeat({days.length}, minmax(0, 1fr));"
      >
        <!-- Horizontal Hour & Half-Hour Lines -->
        <div class="pointer-events-none absolute inset-0">
          {#each hours as hr (hr)}
            <div
              class="absolute inset-x-0 border-t"
              style="top: {hr * hourHeight}px; border-color: var(--border-grid);"
            ></div>
            <div
              class="absolute inset-x-0 border-t border-dashed opacity-50"
              style="top: {hr * hourHeight + hourHeight / 2}px; border-color: var(--border-grid);"
            ></div>
          {/each}
        </div>

        {#each days as day, colIdx (day.getTime())}
          {@const isTodayDay = isSameLocalDay(day, today)}
          {@const packed = packedByDay[colIdx] ?? []}
          <!-- svelte-ignore a11y_click_events_have_key_events -->
          <!-- svelte-ignore a11y_no_static_element_interactions -->
          <div
            onclick={(e) => handleEmptySlotClick(day, e)}
            class="relative h-full border-r last:border-r-0"
            style="border-color: var(--border-grid);"
          >
            <!-- Real-time Now Indicator -->
            {#if isTodayDay}
              <div
                class="pointer-events-none absolute inset-x-0 z-30 flex items-center"
                style="top: {nowTopPx}px;"
              >
                <span
                  class="-ml-1.5 h-3 w-3 shrink-0 rounded-full"
                  style="background-color: var(--now-line);"
                ></span>
                <div
                  class="h-[2px] flex-1"
                  style="background-color: var(--now-line);"
                ></div>
              </div>
            {/if}

            <!-- Packed Timed Event Cards -->
            {#each packed as item (item.event.instanceKey)}
              {@const ev = item.event}
              {@const pal = resolveEventPalette(ev.colorId, ev.effectiveColorHex, appStore.isDark)}
              {@const sMs = Date.parse(ev.startAt)}
              {@const eMs = Date.parse(ev.endAt)}
              {@const isLive = sMs <= appStore.nowMs && appStore.nowMs < eMs}
              {@const isSoon = sMs > appStore.nowMs && sMs - appStore.nowMs < 15 * 60_000}
              {@const isDeclined = ev.selfRsvp === 'declined'}
              {@const isTentative = ev.selfRsvp === 'tentative' || ev.selfRsvp === 'needsAction'}
              {@const preview =
                activeDragPreview?.key === ev.instanceKey ? activeDragPreview.label : null}

              {@const isActive = selectedEventKey === ev.instanceKey}

              <div
                data-event-card
                data-event-key={ev.instanceKey}
                role="button"
                tabindex="0"
                onpointerdown={(e) =>
                  startEventPointerInteraction(e, ev, colIdx, item.startMinutes)}
                oncontextmenu={(e) => {
                  e.preventDefault();
                  e.stopPropagation();
                  onContextEvent(ev, e.clientX, e.clientY);
                }}
                onkeydown={(e) => {
                  if (e.key === 'Enter' || e.key === ' ') {
                    e.preventDefault();
                    onSelectEvent(ev, (e.currentTarget as HTMLElement).getBoundingClientRect());
                  }
                }}
                class="gm3-event-interactive group absolute flex flex-col justify-between overflow-hidden rounded-[6px] border px-2 py-1 text-left cursor-pointer {isActive
                  ? 'gm3-event-active'
                  : ''}"
                style="
                  top: {item.topPct}%;
                  height: calc({item.heightPct}% - 2px);
                  left: calc({item.leftPct}% + 2px);
                  width: calc({item.widthPct}% - 5px);
                  background-color: {isLive ? pal.solidBg : pal.bg};
                  color: {isLive ? pal.solidText : pal.text};
                  border-color: {isTentative ? pal.solidBg : pal.border};
                  border-style: {isTentative ? 'dashed' : 'solid'};
                  opacity: {isDeclined ? 0.56 : 1};
                  touch-action: none;
                "
              >
                <div class="min-w-0">
                  <div class="flex items-center gap-1">
                    <span
                      class="h-2 w-2 shrink-0 rounded-full"
                      style="background-color: {isLive ? pal.solidText : pal.solidBg};"
                    ></span>
                    <span
                      class="truncate text-[12px] font-semibold leading-tight {isDeclined ? 'line-through' : ''}"
                    >
                      {ev.summary || d.common.untitledEvent}
                    </span>
                    {#if isLive}
                      <span
                        class="ml-auto shrink-0 rounded px-1 py-0 text-[9px] font-bold uppercase"
                        style="background-color: rgba(0,0,0,0.22); color: inherit;"
                      >
                        {d.common.live}
                      </span>
                    {:else if isSoon}
                      <span
                        class="ml-auto shrink-0 rounded px-1 py-0 text-[9px] font-semibold"
                        style="background-color: {pal.solidBg}; color: {pal.solidText};"
                      >
                        {d.common.soon}
                      </span>
                    {:else if item.hasConflict}
                      <AlertTriangle size={11} class="ml-auto shrink-0 opacity-80" />
                    {/if}
                  </div>

                  {#if item.endMinutes - item.startMinutes >= 35 || preview}
                    <div
                      class="tabular-nums mt-0.5 flex items-center gap-1 truncate text-[11px] opacity-90"
                    >
                      <span>
                        {preview ??
                          `${formatTimeStr(new Date(sMs), appStore.settings.timeFormat)} – ${formatTimeStr(
                            new Date(eMs),
                            appStore.settings.timeFormat,
                          )}`}
                      </span>
                      {#if ev.meetingUrl}
                        <Video size={11} class="shrink-0" />
                      {/if}
                      {#if ev.isRecurring}
                        <Repeat size={10} class="shrink-0" />
                      {/if}
                    </div>
                  {/if}
                </div>

                {#if ev.canEditSchedule}
                  <div
                    data-resize-handle
                    class="absolute inset-x-0 bottom-0 h-2 cursor-ns-resize opacity-0 transition-opacity group-hover:opacity-100"
                    style="background: linear-gradient(transparent, rgba(0,0,0,0.14));"
                  ></div>
                {/if}
              </div>
            {/each}
          </div>
        {/each}
      </div>
    </div>
  </div>
</div>
