import type { EventInstance } from './types';
import { parseYmd, toLocalYmd } from './locales/helpers';

export interface PackedTimedEvent {
  event: EventInstance;
  startMinutes: number; // minutes from day start [0..1440)
  endMinutes: number; // minutes from day start (0..1440]
  topPct: number;
  heightPct: number;
  col: number;
  totalCols: number;
  spanCols: number;
  leftPct: number;
  widthPct: number;
  hasConflict: boolean;
}

/**
 * Packs overlapping timed events onto a single day's 24-hour grid using
 * connected-component clustering and Google Calendar column expansion.
 */
export function packTimedEventsForDay(
  events: EventInstance[],
  dayStartLocal: Date,
  minDisplayMinutes = 22,
): PackedTimedEvent[] {
  const dayStartMs = new Date(
    dayStartLocal.getFullYear(),
    dayStartLocal.getMonth(),
    dayStartLocal.getDate(),
    0,
    0,
    0,
    0,
  ).getTime();
  const dayEndMs = dayStartMs + 86_400_000;

  interface Segment {
    event: EventInstance;
    startMin: number;
    endMin: number;
    visualEndMin: number;
  }

  const segments: Segment[] = [];
  for (const ev of events) {
    if (ev.isAllDay) continue;
    const sMs = Date.parse(ev.startAt);
    const eMs = Date.parse(ev.endAt);
    if (!Number.isFinite(sMs) || !Number.isFinite(eMs)) continue;
    if (eMs <= dayStartMs || sMs >= dayEndMs) continue;

    const clippedStart = Math.max(dayStartMs, sMs);
    const clippedEnd = Math.min(dayEndMs, eMs);
    const startMin = (clippedStart - dayStartMs) / 60_000;
    const rawEndMin = Math.max(startMin + 1, (clippedEnd - dayStartMs) / 60_000);
    const visualEndMin = Math.min(1440, Math.max(rawEndMin, startMin + minDisplayMinutes));

    segments.push({ event: ev, startMin, endMin: rawEndMin, visualEndMin });
  }

  segments.sort((a, b) => {
    if (a.startMin !== b.startMin) return a.startMin - b.startMin;
    return b.endMin - a.endMin;
  });

  // Partition into connected overlapping clusters
  const clusters: Segment[][] = [];
  let currentCluster: Segment[] = [];
  let clusterMaxEnd = -1;

  for (const seg of segments) {
    if (currentCluster.length === 0) {
      currentCluster.push(seg);
      clusterMaxEnd = seg.visualEndMin;
    } else if (seg.startMin < clusterMaxEnd) {
      currentCluster.push(seg);
      clusterMaxEnd = Math.max(clusterMaxEnd, seg.visualEndMin);
    } else {
      clusters.push(currentCluster);
      currentCluster = [seg];
      clusterMaxEnd = seg.visualEndMin;
    }
  }
  if (currentCluster.length > 0) {
    clusters.push(currentCluster);
  }

  const packed: PackedTimedEvent[] = [];

  for (const cluster of clusters) {
    // Greedy column placement
    const colEndTimes: number[] = [];
    const placed: { seg: Segment; col: number }[] = [];

    for (const seg of cluster) {
      let chosenCol = -1;
      for (let c = 0; c < colEndTimes.length; c++) {
        if (colEndTimes[c] <= seg.startMin) {
          chosenCol = c;
          colEndTimes[c] = seg.visualEndMin;
          break;
        }
      }
      if (chosenCol === -1) {
        chosenCol = colEndTimes.length;
        colEndTimes.push(seg.visualEndMin);
      }
      placed.push({ seg, col: chosenCol });
    }

    const totalCols = Math.max(1, colEndTimes.length);
    const hasConflict = totalCols > 1;

    // Expand rightward into free adjacent columns where possible
    for (const item of placed) {
      let span = 1;
      for (let nextCol = item.col + 1; nextCol < totalCols; nextCol++) {
        const blocked = placed.some(
          (other) =>
            other !== item &&
            other.col === nextCol &&
            other.seg.startMin < item.seg.visualEndMin &&
            other.seg.visualEndMin > item.seg.startMin,
        );
        if (blocked) break;
        span++;
      }

      const colWidth = 100 / totalCols;
      const topPct = (item.seg.startMin / 1440) * 100;
      const heightPct = ((item.seg.visualEndMin - item.seg.startMin) / 1440) * 100;

      packed.push({
        event: item.seg.event,
        startMinutes: item.seg.startMin,
        endMinutes: item.seg.endMin,
        topPct,
        heightPct,
        col: item.col,
        totalCols,
        spanCols: span,
        leftPct: item.col * colWidth,
        widthPct: span * colWidth,
        hasConflict,
      });
    }
  }

  return packed;
}

export interface PackedAllDaySpan {
  event: EventInstance;
  startCol: number; // 0..daysCount-1
  spanCols: number;
  row: number;
  continuesLeft: boolean;
  continuesRight: boolean;
}

/**
 * Packs All-Day and multi-day events into compact horizontal lanes for Week/Month strips.
 */
export function packAllDayEventsForSpan(
  events: EventInstance[],
  rangeStartLocal: Date,
  daysCount: number,
): PackedAllDaySpan[] {
  const dayYmds = Array.from({ length: daysCount }, (_, i) => {
    const d = new Date(
      rangeStartLocal.getFullYear(),
      rangeStartLocal.getMonth(),
      rangeStartLocal.getDate() + i,
    );
    return toLocalYmd(d);
  });

  const firstYmd = dayYmds[0];
  const lastDate = new Date(
    rangeStartLocal.getFullYear(),
    rangeStartLocal.getMonth(),
    rangeStartLocal.getDate() + daysCount,
  );
  const exclusiveEndYmd = toLocalYmd(lastDate);

  interface RawSpan {
    event: EventInstance;
    startCol: number;
    endCol: number; // inclusive
    continuesLeft: boolean;
    continuesRight: boolean;
  }

  const spans: RawSpan[] = [];

  for (const ev of events) {
    let evStartYmd: string;
    let evEndYmd: string;

    if (ev.isAllDay) {
      evStartYmd = ev.startAt.slice(0, 10);
      evEndYmd = ev.endAt.slice(0, 10);
    } else {
      const s = new Date(ev.startAt);
      const e = new Date(ev.endAt);
      // Include multi-day timed events (>24h or spanning across midnight >=24h) in all-day strip?
      // Standard Google Calendar keeps timed events <24h on grid; >=24h spans on all-day strip.
      if (e.getTime() - s.getTime() < 86_400_000) continue;
      evStartYmd = toLocalYmd(s);
      const ePlus = new Date(e.getFullYear(), e.getMonth(), e.getDate() + 1);
      evEndYmd = toLocalYmd(ePlus);
    }

    if (evEndYmd <= firstYmd || evStartYmd >= exclusiveEndYmd) continue;

    const continuesLeft = evStartYmd < firstYmd;
    const continuesRight = evEndYmd > exclusiveEndYmd;

    const clampedStart = continuesLeft ? firstYmd : evStartYmd;
    const clampedEnd = continuesRight ? exclusiveEndYmd : evEndYmd;

    const startDiff = Math.round(
      (parseYmd(clampedStart).getTime() - parseYmd(firstYmd).getTime()) / 86_400_000,
    );
    const endDiff = Math.round(
      (parseYmd(clampedEnd).getTime() - parseYmd(firstYmd).getTime()) / 86_400_000,
    );

    const startCol = Math.max(0, Math.min(daysCount - 1, startDiff));
    const endCol = Math.max(startCol, Math.min(daysCount - 1, endDiff - 1));

    spans.push({ event: ev, startCol, endCol, continuesLeft, continuesRight });
  }

  spans.sort((a, b) => {
    if (a.startCol !== b.startCol) return a.startCol - b.startCol;
    return b.endCol - b.startCol - (a.endCol - a.startCol);
  });

  const rows: boolean[][] = [];
  const out: PackedAllDaySpan[] = [];

  for (const s of spans) {
    let assignedRow = -1;
    for (let r = 0; r < rows.length; r++) {
      let free = true;
      for (let c = s.startCol; c <= s.endCol; c++) {
        if (rows[r][c]) {
          free = false;
          break;
        }
      }
      if (free) {
        assignedRow = r;
        break;
      }
    }
    if (assignedRow === -1) {
      assignedRow = rows.length;
      rows.push(Array(daysCount).fill(false));
    }
    for (let c = s.startCol; c <= s.endCol; c++) {
      rows[assignedRow][c] = true;
    }
    out.push({
      event: s.event,
      startCol: s.startCol,
      spanCols: s.endCol - s.startCol + 1,
      row: assignedRow,
      continuesLeft: s.continuesLeft,
      continuesRight: s.continuesRight,
    });
  }

  return out;
}
