import { describe, expect, it } from 'vitest';
import { packAllDayEventsForSpan, packTimedEventsForDay } from './layout';
import type { EventInstance } from './types';

function makeEvent(partial: Partial<EventInstance> & Pick<EventInstance, 'eventId' | 'startAt' | 'endAt'>): EventInstance {
  return {
    instanceKey: `${partial.eventId}::${partial.startAt}`,
    eventId: partial.eventId,
    masterEventId: null,
    calendarId: 'cal_1',
    summary: partial.summary ?? partial.eventId,
    description: '',
    location: '',
    startAt: partial.startAt,
    endAt: partial.endAt,
    startTz: 'Asia/Jakarta',
    endTz: 'Asia/Jakarta',
    isAllDay: partial.isAllDay ?? false,
    colorId: null,
    effectiveColorHex: '#1A73E8',
    status: 'confirmed',
    rrule: null,
    isRecurring: false,
    isException: false,
    originalStartTime: null,
    useDefaultReminders: true,
    remindersOverrides: [],
    effectiveReminders: [],
    organizerEmail: null,
    organizerDisplayName: null,
    isOrganizer: true,
    guestsCanModify: false,
    canEditSchedule: true,
    selfRsvp: 'accepted',
    attendees: [],
    meetingUrl: null,
    meetingProvider: null,
    pendingMeet: false,
    pendingSendUpdates: null,
    provenance: 'local',
    updatedAt: '2026-12-02T00:00:00Z',
  };
}

function localIso(year: number, monthIdx: number, day: number, hour: number, minute = 0): string {
  return new Date(year, monthIdx, day, hour, minute, 0, 0).toISOString();
}

describe('layout overlapping column packing', () => {
  const day = new Date(2026, 11, 2);

  it('gives non-overlapping events full 100% width in separate clusters', () => {
    const events = [
      makeEvent({ eventId: 'e1', startAt: localIso(2026, 11, 2, 9, 0), endAt: localIso(2026, 11, 2, 10, 0) }),
      makeEvent({ eventId: 'e2', startAt: localIso(2026, 11, 2, 14, 0), endAt: localIso(2026, 11, 2, 15, 0) }),
    ];
    const packed = packTimedEventsForDay(events, day);
    expect(packed).toHaveLength(2);
    expect(packed[0].widthPct).toBeCloseTo(100);
    expect(packed[0].hasConflict).toBe(false);
    expect(packed[1].widthPct).toBeCloseTo(100);
    expect(packed[1].hasConflict).toBe(false);
  });

  it('packs overlapping clusters into columns and expands into free adjacent columns', () => {
    // e1: 09:00-12:00 (col 0)
    // e2: 09:30-10:30 (col 1)
    // e3: 11:00-12:00 (reuses col 1; both e2 and e3 only touch e1, so totalCols = 2)
    // e4: 09:45-10:15 (forces col 2, so totalCols = 3; e3 can expand across cols 1..2!)
    const events = [
      makeEvent({ eventId: 'e1', startAt: localIso(2026, 11, 2, 9, 0), endAt: localIso(2026, 11, 2, 12, 0) }),
      makeEvent({ eventId: 'e2', startAt: localIso(2026, 11, 2, 9, 30), endAt: localIso(2026, 11, 2, 10, 30) }),
      makeEvent({ eventId: 'e3', startAt: localIso(2026, 11, 2, 11, 0), endAt: localIso(2026, 11, 2, 12, 0) }),
      makeEvent({ eventId: 'e4', startAt: localIso(2026, 11, 2, 9, 45), endAt: localIso(2026, 11, 2, 10, 15) }),
    ];

    const packed = packTimedEventsForDay(events, day);
    const byId = new Map(packed.map((p) => [p.event.eventId, p]));

    expect(byId.get('e1')?.totalCols).toBe(3);
    expect(byId.get('e1')?.col).toBe(0);
    expect(byId.get('e1')?.hasConflict).toBe(true);

    expect(byId.get('e2')?.col).toBe(1);
    expect(byId.get('e4')?.col).toBe(2);

    // e3 starts at 11:00 after e2 and e4 finished, so it lands in col 1 and spans col 1..2 (2/3 width)
    expect(byId.get('e3')?.col).toBe(1);
    expect(byId.get('e3')?.spanCols).toBe(2);
    expect(byId.get('e3')?.widthPct).toBeCloseTo(66.666, 2);
  });

  it('packs multi-day all-day events across week strip without row collisions', () => {
    const weekStart = new Date(2026, 11, 1); // Tue Dec 1
    const events = [
      makeEvent({ eventId: 'a1', startAt: '2026-11-30', endAt: '2026-12-03', isAllDay: true }),
      makeEvent({ eventId: 'a2', startAt: '2026-12-02', endAt: '2026-12-05', isAllDay: true }),
      makeEvent({ eventId: 'a3', startAt: '2026-12-03', endAt: '2026-12-04', isAllDay: true }),
    ];
    const spans = packAllDayEventsForSpan(events, weekStart, 7);
    const byId = new Map(spans.map((s) => [s.event.eventId, s]));

    expect(byId.get('a1')?.continuesLeft).toBe(true);
    expect(byId.get('a1')?.startCol).toBe(0);
    expect(byId.get('a1')?.spanCols).toBe(2);
    expect(byId.get('a1')?.row).toBe(0);

    expect(byId.get('a2')?.row).toBe(1); // overlaps a1 on Dec 2
    expect(byId.get('a3')?.row).toBe(0); // Dec 3 can reuse row 0 since a1 ended before Dec 3
  });
});
