<script lang="ts">
  import { onMount } from 'svelte';
  import { AlertTriangle, Sparkles, X } from 'lucide-svelte';
  import { appStore } from '../lib/stores/app.svelte';
  import { i18n } from '../lib/i18n.svelte';
  import TopBar from '../components/TopBar.svelte';
  import LeftSidebar from '../components/LeftSidebar.svelte';
  import DayWeekGrid from '../components/DayWeekGrid.svelte';
  import MonthView from '../components/MonthView.svelte';
  import AgendaView from '../components/AgendaView.svelte';
  import EventDetailDrawer from '../components/EventDetailDrawer.svelte';
  import EventEditorModal from '../components/EventEditorModal.svelte';
  import CalendarReminderModal from '../components/CalendarReminderModal.svelte';
  import TasksSidebar from '../components/TasksSidebar.svelte';
  import CommandPalette from '../components/CommandPalette.svelte';
  import SettingsDrawer from '../components/SettingsDrawer.svelte';
  import OAuthWizardModal from '../components/OAuthWizardModal.svelte';
  import MigrationModal from '../components/MigrationModal.svelte';
  import ScopeDialog from '../components/ScopeDialog.svelte';
  import UndoToast from '../components/UndoToast.svelte';
  import type {
    CalendarRecord,
    EditScope,
    EventInstance,
    RsvpStatus,
  } from '../lib/types';

  const d = $derived(i18n.dict);

  let viewportWidth = $state(
    typeof window !== 'undefined' ? window.innerWidth : 1200,
  );
  let narrowAutoCollapsed = $derived(viewportWidth < 720);
  let showLeftSidebar = $derived(
    appStore.settings.leftSidebarOpen && !narrowAutoCollapsed,
  );

  // Active overlays
  let selectedEvent = $state<EventInstance | null>(null);
  let detailClosing = $state(false);
  let editorOpen = $state(false);
  let editorExisting = $state<EventInstance | null>(null);
  let editorInitialStart = $state<Date | null>(null);
  let editorInitialEnd = $state<Date | null>(null);

  let calendarRemModal = $state<CalendarRecord | null>(null);
  let paletteOpen = $state(false);
  let settingsOpen = $state(false);
  let oauthWizardOpen = $state(false);

  let pendingDeleteEvent = $state<EventInstance | null>(null);
  let pendingReschedule = $state<{
    ev: EventInstance;
    newStartAt: string;
    newEndAt: string;
    kind: 'move' | 'resize';
  } | null>(null);

  // Keep selectedEvent fresh after background updates
  $effect(() => {
    if (!selectedEvent) return;
    const key = selectedEvent.instanceKey;
    const fresh = appStore.events.find((e) => e.instanceKey === key);
    if (fresh) {
      selectedEvent = fresh;
    }
  });

  // Auto-focus an event passed via open_window / pendingFocus
  $effect(() => {
    const focus = appStore.pendingFocus;
    if (!focus || appStore.loading) return;
    const parsedDate = Date.parse(focus.instanceStart);
    if (Number.isFinite(parsedDate)) {
      const target = new Date(parsedDate);
      if (
        target.toDateString() !== appStore.selectedDate.toDateString()
      ) {
        appStore.setDate(target);
        return;
      }
    }
    const found =
      appStore.events.find((e) => e.eventId === focus.eventId) ??
      appStore.upNextEvents.find((e) => e.eventId === focus.eventId);
    if (found) {
      appStore.pendingFocus = null;
      openDetail(found);
    }
  });

  onMount(() => {
    let cleanupStore: (() => void) | undefined;
    void appStore.init('main').then((fn) => {
      cleanupStore = fn;
    });

    const onResize = () => {
      viewportWidth = window.innerWidth;
    };
    window.addEventListener('resize', onResize);

    const onKeyDown = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') {
        e.preventDefault();
        paletteOpen = !paletteOpen;
        return;
      }

      if (e.key === 'Escape') {
        if (pendingDeleteEvent) {
          pendingDeleteEvent = null;
          return;
        }
        if (pendingReschedule) {
          pendingReschedule = null;
          return;
        }
        if (oauthWizardOpen) {
          oauthWizardOpen = false;
          return;
        }
        if (calendarRemModal) {
          calendarRemModal = null;
          return;
        }
        if (editorOpen) {
          editorOpen = false;
          return;
        }
        if (paletteOpen) {
          paletteOpen = false;
          return;
        }
        if (settingsOpen) {
          settingsOpen = false;
          return;
        }
        if (selectedEvent) {
          closeDetail();
          return;
        }
        return;
      }

      const target = e.target as HTMLElement | null;
      const inEditable =
        target?.tagName === 'INPUT' ||
        target?.tagName === 'TEXTAREA' ||
        target?.tagName === 'SELECT' ||
        target?.isContentEditable;
      if (inEditable || e.ctrlKey || e.metaKey || e.altKey) return;
      if (editorOpen || paletteOpen || oauthWizardOpen || calendarRemModal) return;

      const key = e.key.toLowerCase();
      if (key === 'c') {
        e.preventDefault();
        openCreateModal();
      } else if (key === 'd') {
        e.preventDefault();
        appStore.setView('day');
      } else if (key === 'w') {
        e.preventDefault();
        appStore.setView('week');
      } else if (key === 'm') {
        e.preventDefault();
        appStore.setView('month');
      } else if (key === 'a') {
        e.preventDefault();
        appStore.setView('agenda');
      } else if (key === 't') {
        e.preventDefault();
        appStore.jumpToday();
      } else if (key === 's') {
        e.preventDefault();
        toggleLeftSidebar();
      } else if (key === 'r') {
        e.preventDefault();
        void appStore.syncNow();
      } else if (e.key === 'ArrowLeft') {
        e.preventDefault();
        appStore.stepPeriod(-1);
      } else if (e.key === 'ArrowRight') {
        e.preventDefault();
        appStore.stepPeriod(1);
      }
    };

    window.addEventListener('keydown', onKeyDown);

    return () => {
      window.removeEventListener('resize', onResize);
      window.removeEventListener('keydown', onKeyDown);
      cleanupStore?.();
    };
  });

  function toggleLeftSidebar() {
    void appStore.updateSettings({
      leftSidebarOpen: !appStore.settings.leftSidebarOpen,
    });
  }

  function toggleTasksSidebar() {
    void appStore.updateSettings({
      rightSidebarOpen: !appStore.settings.rightSidebarOpen,
    });
  }

  function openDetail(ev: EventInstance) {
    detailClosing = false;
    selectedEvent = ev;
  }

  function closeDetail() {
    if (!selectedEvent) return;
    if (appStore.settings.animationMode === 'off') {
      selectedEvent = null;
      return;
    }
    detailClosing = true;
    setTimeout(() => {
      selectedEvent = null;
      detailClosing = false;
    }, 220);
  }

  function openCreateModal(start?: Date, end?: Date) {
    editorExisting = null;
    if (start && end) {
      editorInitialStart = start;
      editorInitialEnd = end;
    } else {
      const base = new Date(appStore.selectedDate);
      const now = new Date();
      base.setHours(now.getHours() + 1, 0, 0, 0);
      editorInitialStart = base;
      editorInitialEnd = new Date(base.getTime() + 3600_000);
    }
    editorOpen = true;
  }

  function openEditModal(ev: EventInstance) {
    selectedEvent = null;
    editorExisting = ev;
    editorInitialStart = null;
    editorInitialEnd = null;
    editorOpen = true;
  }

  async function executeReschedule(
    ev: EventInstance,
    newStartAt: string,
    newEndAt: string,
    scope: EditScope,
    kind: 'move' | 'resize',
  ) {
    const oldStartAt = ev.startAt;
    const oldEndAt = ev.endAt;
    const updated = await appStore.updateEvent({
      eventId: ev.eventId,
      scope,
      instanceStart: ev.originalStartTime ?? ev.startAt,
      startAt: newStartAt,
      endAt: newEndAt,
      startTz: ev.startTz,
      endTz: ev.endTz,
    });

    if (updated && scope !== 'this_and_following') {
      const msg = kind === 'resize' ? d.detail.eventResized : d.detail.eventMoved;
      appStore.showToast(msg, async () => {
        await appStore.updateEvent({
          eventId: updated.eventId,
          scope: scope === 'all' ? 'all' : 'single',
          instanceStart: updated.originalStartTime ?? updated.startAt,
          startAt: oldStartAt,
          endAt: oldEndAt,
          startTz: ev.startTz,
          endTz: ev.endTz,
        });
      });
    }
  }

  function handleRescheduleRequest(
    ev: EventInstance,
    newStartAt: string,
    newEndAt: string,
    kind: 'move' | 'resize',
  ) {
    if (ev.isRecurring) {
      pendingReschedule = { ev, newStartAt, newEndAt, kind };
      return;
    }
    void executeReschedule(ev, newStartAt, newEndAt, 'all', kind);
  }

  async function executeDelete(ev: EventInstance, scope: EditScope) {
    const ok = await appStore.deleteEvent({
      eventId: ev.eventId,
      scope,
      instanceStart: ev.originalStartTime ?? ev.startAt,
    });
    if (ok) {
      if (selectedEvent?.eventId === ev.eventId) selectedEvent = null;
      if (editorOpen && editorExisting?.eventId === ev.eventId) editorOpen = false;
      appStore.showToast(
        d.detail.eventDeleted,
        !ev.isRecurring
          ? async () => {
              await appStore.createEvent({
                calendarId: ev.calendarId,
                summary: ev.summary,
                description: ev.description || undefined,
                location: ev.location || undefined,
                startAt: ev.startAt,
                endAt: ev.endAt,
                startTz: ev.startTz,
                endTz: ev.endTz,
                isAllDay: ev.isAllDay,
                colorId: ev.colorId,
                rrule: ev.rrule,
                useDefaultReminders: ev.useDefaultReminders,
                remindersOverrides: ev.useDefaultReminders
                  ? undefined
                  : ev.remindersOverrides,
              });
            }
          : undefined,
      );
    }
  }

  function handleDeleteRequest(ev: EventInstance) {
    if (ev.isRecurring) {
      pendingDeleteEvent = ev;
      return;
    }
    void executeDelete(ev, 'all');
  }

  async function handleRsvp(ev: EventInstance, response: RsvpStatus) {
    const updated = await appStore.rsvpEvent({
      eventId: ev.eventId,
      instanceStart: ev.originalStartTime ?? ev.startAt,
      response,
      scope: ev.isRecurring ? 'single' : 'all',
    });
    if (updated && selectedEvent?.instanceKey === ev.instanceKey) {
      selectedEvent = updated;
    }
  }
</script>

<div
  class="flex h-screen w-screen flex-col overflow-hidden"
  style="background-color: var(--bg-canvas); color: var(--text-primary);"
>
  <TopBar
    onOpenPalette={() => (paletteOpen = true)}
    onOpenSettings={() => (settingsOpen = !settingsOpen)}
    onToggleLeftSidebar={toggleLeftSidebar}
    onToggleTasks={toggleTasksSidebar}
  />

  <!-- Status Banners (Demo / Auth Expired / Error) -->
  {#if appStore.oauth.state === 'expired'}
    <div
      class="flex shrink-0 items-center justify-between gap-3 border-b px-4 py-1.5 text-[12px]"
      style="background-color: var(--warning-bg); border-color: var(--warning-border); color: var(--warning);"
    >
      <div class="flex items-center gap-2">
        <AlertTriangle size={14} />
        <span>{d.common.authExpiredBanner}</span>
      </div>
      <button
        type="button"
        onclick={() => (oauthWizardOpen = true)}
        class="gm3-pressable rounded-full px-3 py-0.5 font-semibold"
        style="background-color: var(--accent); color: var(--on-accent);"
      >
        {d.common.reconnectGoogle}
      </button>
    </div>
  {:else if appStore.isDemoMode}
    <div
      class="flex shrink-0 items-center justify-between gap-3 border-b px-4 py-1.5 text-[12px]"
      style="background-color: var(--bg-surface); border-color: var(--border-grid); color: var(--text-secondary);"
    >
      <div class="flex items-center gap-2">
        <Sparkles size={14} style="color: var(--accent);" />
        <span>{d.common.demoModeBanner}</span>
      </div>
      <button
        type="button"
        onclick={() => (oauthWizardOpen = true)}
        class="gm3-pressable shrink-0 rounded-full px-3 py-0.5 text-[12px] font-semibold"
        style="background-color: var(--accent-container); color: var(--on-accent-container);"
      >
        {d.common.connectGoogle}
      </button>
    </div>
  {/if}

  {#if appStore.errorBanner}
    <div
      role="alert"
      class="flex shrink-0 items-center justify-between gap-3 border-b px-4 py-1.5 text-[12px]"
      style="background-color: var(--danger-bg); border-color: var(--danger-border); color: var(--danger);"
    >
      <span>{appStore.errorBanner}</span>
      <button
        type="button"
        onclick={() => (appStore.errorBanner = null)}
        aria-label={d.common.close}
        class="rounded-full p-0.5"
      >
        <X size={14} />
      </button>
    </div>
  {/if}

  <!-- Workspace Body -->
  <div class="flex min-h-0 flex-1 overflow-hidden">
    {#if showLeftSidebar}
      <LeftSidebar
        onCreateEvent={() => openCreateModal()}
        onSelectEvent={openDetail}
        onOpenCalendarReminders={(cal) => (calendarRemModal = cal)}
      />
    {/if}

    <main class="min-w-0 flex-1 overflow-hidden">
      {#if appStore.currentView === 'day'}
        <DayWeekGrid
          daysCount={1}
          onSelectEvent={openDetail}
          onSlotCreate={(s, e) => openCreateModal(s, e)}
          onRescheduleEvent={handleRescheduleRequest}
        />
      {:else if appStore.currentView === 'week'}
        <DayWeekGrid
          daysCount={7}
          onSelectEvent={openDetail}
          onSlotCreate={(s, e) => openCreateModal(s, e)}
          onRescheduleEvent={handleRescheduleRequest}
        />
      {:else if appStore.currentView === 'month'}
        <MonthView
          onSelectEvent={openDetail}
          onDayCreate={(day) => {
            const s = new Date(day.getFullYear(), day.getMonth(), day.getDate(), 9, 0, 0, 0);
            const e = new Date(s.getTime() + 3600_000);
            openCreateModal(s, e);
          }}
          onJumpToDay={(day) => {
            appStore.setDate(day);
            appStore.setView('day');
          }}
        />
      {:else}
        <AgendaView
          onSelectEvent={openDetail}
          onCreateEvent={() => openCreateModal()}
        />
      {/if}
    </main>

    {#if appStore.settings.rightSidebarOpen}
      <TasksSidebar
        onClose={() => void appStore.updateSettings({ rightSidebarOpen: false })}
      />
    {/if}
  </div>

  <!-- Overlays -->
  {#if selectedEvent}
    <EventDetailDrawer
      event={selectedEvent}
      closing={detailClosing}
      onClose={closeDetail}
      onEdit={openEditModal}
      onDelete={handleDeleteRequest}
      onRsvp={handleRsvp}
    />
  {/if}

  {#if editorOpen}
    <EventEditorModal
      existing={editorExisting}
      initialStart={editorInitialStart}
      initialEnd={editorInitialEnd}
      onClose={() => (editorOpen = false)}
      onSaved={(saved) => {
        editorOpen = false;
        selectedEvent = saved;
      }}
      onDeleteRequest={handleDeleteRequest}
    />
  {/if}

  {#if calendarRemModal}
    <CalendarReminderModal
      calendar={calendarRemModal}
      onClose={() => (calendarRemModal = null)}
    />
  {/if}

  {#if paletteOpen}
    <CommandPalette
      onClose={() => (paletteOpen = false)}
      onSelectEvent={openDetail}
      onCreateEvent={() => openCreateModal()}
      onOpenSettings={() => (settingsOpen = true)}
    />
  {/if}

  {#if settingsOpen}
    <SettingsDrawer
      onClose={() => (settingsOpen = false)}
      onOpenOAuth={() => (oauthWizardOpen = true)}
    />
  {/if}

  {#if oauthWizardOpen}
    <OAuthWizardModal onClose={() => (oauthWizardOpen = false)} />
  {/if}

  {#if appStore.pendingMigration}
    <MigrationModal
      prompt={appStore.pendingMigration}
      onDone={() => {
        appStore.pendingMigration = null;
      }}
    />
  {/if}

  {#if pendingDeleteEvent}
    {@const ev = pendingDeleteEvent}
    <ScopeDialog
      mode="delete"
      allowThisAndFollowing={ev.canEditSchedule}
      onSelect={(scope) => {
        pendingDeleteEvent = null;
        void executeDelete(ev, scope);
      }}
      onCancel={() => (pendingDeleteEvent = null)}
    />
  {/if}

  {#if pendingReschedule}
    {@const req = pendingReschedule}
    <ScopeDialog
      mode="edit"
      allowThisAndFollowing={req.ev.canEditSchedule}
      onSelect={(scope) => {
        pendingReschedule = null;
        void executeReschedule(req.ev, req.newStartAt, req.newEndAt, scope, req.kind);
      }}
      onCancel={() => (pendingReschedule = null)}
    />
  {/if}

  <UndoToast />
</div>
