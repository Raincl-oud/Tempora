export interface GoogleColorTokens {
  bg: string;
  text: string;
  mutedText: string;
  border: string;
  solidBg: string;
  solidText: string;
}

export interface GoogleCalendarColor {
  id: string;
  key:
    | 'lavender'
    | 'sage'
    | 'grape'
    | 'flamingo'
    | 'banana'
    | 'tangerine'
    | 'peacock'
    | 'graphite'
    | 'blueberry'
    | 'basil'
    | 'tomato';
  nameId: string;
  nameEn: string;
  hex: string;
  light: GoogleColorTokens;
  dark: GoogleColorTokens;
}

/**
 * Official 11 Google Calendar event colors (IDs 1..11) with WCAG AA accessible
 * Light & Dark foreground/surface pairs.
 */
export const GOOGLE_EVENT_COLORS: readonly GoogleCalendarColor[] = [
  {
    id: '1',
    key: 'lavender',
    nameId: 'Lavender',
    nameEn: 'Lavender',
    hex: '#7986CB',
    light: {
      bg: '#E8EAF6',
      text: '#1A237E',
      mutedText: '#283593',
      border: '#9FA8DA',
      solidBg: '#5C6BC0',
      solidText: '#FFFFFF',
    },
    dark: {
      bg: '#262B47',
      text: '#DCE1FF',
      mutedText: '#BAC3FF',
      border: '#5C6BC0',
      solidBg: '#7986CB',
      solidText: '#0E122B',
    },
  },
  {
    id: '2',
    key: 'sage',
    nameId: 'Sage',
    nameEn: 'Sage',
    hex: '#33B679',
    light: {
      bg: '#E2F5EC',
      text: '#084C2E',
      mutedText: '#0D623D',
      border: '#7AD3A8',
      solidBg: '#1E8E5A',
      solidText: '#FFFFFF',
    },
    dark: {
      bg: '#163829',
      text: '#C8F7DF',
      mutedText: '#9FE6C3',
      border: '#33B679',
      solidBg: '#33B679',
      solidText: '#052416',
    },
  },
  {
    id: '3',
    key: 'grape',
    nameId: 'Anggur',
    nameEn: 'Grape',
    hex: '#8E24AA',
    light: {
      bg: '#F3E5F5',
      text: '#4A0D5C',
      mutedText: '#6A1B9A',
      border: '#CE93D8',
      solidBg: '#8E24AA',
      solidText: '#FFFFFF',
    },
    dark: {
      bg: '#3A1845',
      text: '#F5D6FF',
      mutedText: '#E2A9F5',
      border: '#AB47BC',
      solidBg: '#BA68C8',
      solidText: '#1F0726',
    },
  },
  {
    id: '4',
    key: 'flamingo',
    nameId: 'Flamingo',
    nameEn: 'Flamingo',
    hex: '#E67C73',
    light: {
      bg: '#FCEAE8',
      text: '#6E1E17',
      mutedText: '#8E2920',
      border: '#F0A8A1',
      solidBg: '#C64A3F',
      solidText: '#FFFFFF',
    },
    dark: {
      bg: '#44201D',
      text: '#FFDAD6',
      mutedText: '#F5B5AE',
      border: '#E67C73',
      solidBg: '#E67C73',
      solidText: '#2B0B08',
    },
  },
  {
    id: '5',
    key: 'banana',
    nameId: 'Pisang',
    nameEn: 'Banana',
    hex: '#F6BF26',
    light: {
      bg: '#FEF6D8',
      text: '#523B00',
      mutedText: '#6B4E00',
      border: '#E5BA39',
      solidBg: '#D39900',
      solidText: '#1F1700',
    },
    dark: {
      bg: '#3D310D',
      text: '#FFEFA8',
      mutedText: '#F8DA78',
      border: '#F6BF26',
      solidBg: '#F6BF26',
      solidText: '#211800',
    },
  },
  {
    id: '6',
    key: 'tangerine',
    nameId: 'Jeruk',
    nameEn: 'Tangerine',
    hex: '#F4511E',
    light: {
      bg: '#FDEBE5',
      text: '#6D1D06',
      mutedText: '#91290A',
      border: '#F79D80',
      solidBg: '#C83A0E',
      solidText: '#FFFFFF',
    },
    dark: {
      bg: '#471E12',
      text: '#FFDBD0',
      mutedText: '#FFB49C',
      border: '#F4511E',
      solidBg: '#FF7043',
      solidText: '#2B0B02',
    },
  },
  {
    id: '7',
    key: 'peacock',
    nameId: 'Merak',
    nameEn: 'Peacock',
    hex: '#039BE5',
    light: {
      bg: '#E1F5FE',
      text: '#004369',
      mutedText: '#01579B',
      border: '#66C7F4',
      solidBg: '#0277BD',
      solidText: '#FFFFFF',
    },
    dark: {
      bg: '#0D3349',
      text: '#C8ECFF',
      mutedText: '#90D7FC',
      border: '#29B6F6',
      solidBg: '#29B6F6',
      solidText: '#031F30',
    },
  },
  {
    id: '8',
    key: 'graphite',
    nameId: 'Grafit',
    nameEn: 'Graphite',
    hex: '#616161',
    light: {
      bg: '#EFEFEF',
      text: '#212121',
      mutedText: '#424242',
      border: '#BDBDBD',
      solidBg: '#616161',
      solidText: '#FFFFFF',
    },
    dark: {
      bg: '#313234',
      text: '#EDEDED',
      mutedText: '#C7C7C7',
      border: '#757575',
      solidBg: '#9E9E9E',
      solidText: '#141414',
    },
  },
  {
    id: '9',
    key: 'blueberry',
    nameId: 'Bluberi',
    nameEn: 'Blueberry',
    hex: '#3F51B5',
    light: {
      bg: '#E6E9FA',
      text: '#162061',
      mutedText: '#233185',
      border: '#8C9AE0',
      solidBg: '#3949AB',
      solidText: '#FFFFFF',
    },
    dark: {
      bg: '#1E254B',
      text: '#DAE0FF',
      mutedText: '#B2BFFF',
      border: '#5C6BC0',
      solidBg: '#7986CB',
      solidText: '#0B102E',
    },
  },
  {
    id: '10',
    key: 'basil',
    nameId: 'Kemangi',
    nameEn: 'Basil',
    hex: '#0B8043',
    light: {
      bg: '#E3F3EA',
      text: '#054423',
      mutedText: '#085E31',
      border: '#6AC494',
      solidBg: '#0B8043',
      solidText: '#FFFFFF',
    },
    dark: {
      bg: '#103622',
      text: '#C7F5DC',
      mutedText: '#91E2B7',
      border: '#2E9E63',
      solidBg: '#34A86B',
      solidText: '#032010',
    },
  },
  {
    id: '11',
    key: 'tomato',
    nameId: 'Tomat',
    nameEn: 'Tomato',
    hex: '#D50000',
    light: {
      bg: '#FCE4E4',
      text: '#6E0000',
      mutedText: '#960A0A',
      border: '#EC8D8D',
      solidBg: '#C62828',
      solidText: '#FFFFFF',
    },
    dark: {
      bg: '#461515',
      text: '#FFD9D9',
      mutedText: '#FFADAD',
      border: '#E53935',
      solidBg: '#EF5350',
      solidText: '#260303',
    },
  },
] as const;

const COLOR_BY_ID = new Map<string, GoogleCalendarColor>(
  GOOGLE_EVENT_COLORS.map((c) => [c.id, c]),
);

const COLOR_BY_HEX = new Map<string, GoogleCalendarColor>(
  GOOGLE_EVENT_COLORS.map((c) => [c.hex.toUpperCase(), c]),
);

function parseHexRgb(hex: string): [number, number, number] | null {
  const clean = hex.trim().replace(/^#/, '');
  if (!/^[0-9a-fA-F]{6}$/.test(clean)) return null;
  return [
    parseInt(clean.slice(0, 2), 16),
    parseInt(clean.slice(2, 4), 16),
    parseInt(clean.slice(4, 6), 16),
  ];
}

function rgbToHex(r: number, g: number, b: number): string {
  const clamp = (v: number) => Math.max(0, Math.min(255, Math.round(v)));
  return (
    '#' +
    [clamp(r), clamp(g), clamp(b)]
      .map((v) => v.toString(16).padStart(2, '0'))
      .join('')
      .toUpperCase()
  );
}

function relativeLuminance(r: number, g: number, b: number): number {
  const srgb = [r, g, b].map((v) => {
    const c = v / 255;
    return c <= 0.03928 ? c / 12.92 : Math.pow((c + 0.055) / 1.055, 2.4);
  });
  return 0.2126 * srgb[0] + 0.7152 * srgb[1] + 0.0722 * srgb[2];
}

function mixRgb(
  a: [number, number, number],
  b: [number, number, number],
  t: number,
): [number, number, number] {
  return [
    a[0] + (b[0] - a[0]) * t,
    a[1] + (b[1] - a[1]) * t,
    a[2] + (b[2] - a[2]) * t,
  ];
}

export function getGoogleColorById(colorId: string | null | undefined): GoogleCalendarColor | null {
  if (!colorId) return null;
  return COLOR_BY_ID.get(colorId) ?? null;
}

/**
 * Resolves WCAG AA color tokens for any Google colorId or arbitrary calendar hex.
 */
export function resolveEventPalette(
  colorId: string | null | undefined,
  fallbackHex: string | null | undefined,
  isDark: boolean,
): GoogleColorTokens {
  const byId = colorId ? COLOR_BY_ID.get(colorId) : undefined;
  if (byId) return isDark ? byId.dark : byId.light;

  const normalized = (fallbackHex ?? '#1A73E8').trim().toUpperCase();
  const byHex = COLOR_BY_HEX.get(normalized);
  if (byHex) return isDark ? byHex.dark : byHex.light;

  const rgb = parseHexRgb(normalized) ?? [26, 115, 232];
  const lum = relativeLuminance(rgb[0], rgb[1], rgb[2]);

  if (isDark) {
    const bgRgb = mixRgb([30, 31, 32], rgb, 0.26);
    const borderRgb = mixRgb(rgb, [255, 255, 255], 0.15);
    const textRgb = mixRgb(rgb, [255, 255, 255], 0.78);
    const mutedRgb = mixRgb(rgb, [255, 255, 255], 0.62);
    const solidRgb = lum < 0.2 ? mixRgb(rgb, [255, 255, 255], 0.25) : rgb;
    const solidLum = relativeLuminance(solidRgb[0], solidRgb[1], solidRgb[2]);
    return {
      bg: rgbToHex(...bgRgb),
      text: rgbToHex(...textRgb),
      mutedText: rgbToHex(...mutedRgb),
      border: rgbToHex(...borderRgb),
      solidBg: rgbToHex(...solidRgb),
      solidText: solidLum > 0.38 ? '#111111' : '#FFFFFF',
    };
  }

  const bgRgb = mixRgb([255, 255, 255], rgb, 0.14);
  const borderRgb = mixRgb([255, 255, 255], rgb, 0.52);
  const textRgb = mixRgb(rgb, [0, 0, 0], 0.56);
  const mutedRgb = mixRgb(rgb, [0, 0, 0], 0.42);
  const solidRgb = lum > 0.45 ? mixRgb(rgb, [0, 0, 0], 0.22) : rgb;
  const solidLum = relativeLuminance(solidRgb[0], solidRgb[1], solidRgb[2]);
  return {
    bg: rgbToHex(...bgRgb),
    text: rgbToHex(...textRgb),
    mutedText: rgbToHex(...mutedRgb),
    border: rgbToHex(...borderRgb),
    solidBg: rgbToHex(...solidRgb),
    solidText: solidLum > 0.38 ? '#1F1F1F' : '#FFFFFF',
  };
}
