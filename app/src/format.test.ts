import { describe, expect, test } from "vitest";
import { bytes, duration, exposure, listingDateKey, photoSize, valueLabel, videoSize } from "./format";
import { DICTIONARIES, translate, type Key, type Params } from "./i18n";

const tIt = (key: Key, params?: Params) => translate("it", key, params);
const tEn = (key: Key, params?: Params) => translate("en", key, params);

describe("format", () => {
  test("video and photo sizes", () => {
    expect(videoSize("3840x2160 60")).toBe("4K · 60 fps");
    expect(videoSize("1280x720 240")).toBe("720p · 240 fps");
    expect(photoSize("5664x4248")).toBe("24 MP · 5664×4248");
  });

  test("iCatch exposure encoding", () => {
    expect(exposure(2147483650)).toBe("−2 EV");
    expect(exposure(2147483649)).toBe("−1 EV");
    expect(exposure(0)).toBe("0 EV");
    expect(exposure(2)).toBe("+2 EV");
    expect(exposure(0x40000005)).toBe("+0.5 EV");
  });

  test("setting values", () => {
    expect(valueLabel(tEn, 0x5018, 1)).toBe("Off");
    expect(valueLabel(tEn, 0x5018, 6)).toBe("15 shots");
    expect(valueLabel(tIt, 0x5005, 1)).toBe("Automatico");
    expect(valueLabel(tIt, 0xd725, 180)).toBe("3 min");
    expect(valueLabel(tEn, 0x501a, 65535)).toBe("Unlimited");
    expect(valueLabel(tEn, 0xd606, 0)).toBe("50 Hz");
    expect(valueLabel(tEn, 0x500f, 0)).toBe("Auto");
    expect(valueLabel(tEn, 0x5012, 5000)).toBe("5 s");
  });

  test("bytes and timer", () => {
    expect(bytes(10_787_225_600)).toBe("10.8 GB");
    expect(duration(65)).toBe("01:05");
    expect(duration(3723)).toBe("1:02:03");
  });

  test("Italian has every English key", () => {
    expect(Object.keys(DICTIONARIES.it).sort()).toEqual(Object.keys(DICTIONARIES.en).sort());
  });
});

describe("listingDateKey", () => {
  const now = new Date(Date.UTC(2026, 11, 12, 18, 0));
  test("orders by real date, not by text", () => {
    const k = (s: string) => listingDateKey(s, now);
    expect(k("Dec 12 17:36")).toBeGreaterThan(k("Dec 8 09:12"));
    expect(k("Dec 8 09:12")).toBeGreaterThan(k("Nov 30 23:59"));
    expect(k("Dec 12 17:40")).toBeGreaterThan(k("Dec 12 17:36"));
  });
  test("old files with a year, and a month still ahead means last year", () => {
    expect(listingDateKey("Jan  1  2025", now)).toBe(Date.UTC(2025, 0, 1));
    expect(listingDateKey("Dec 30 10:00", now)).toBe(Date.UTC(2025, 11, 30, 10, 0));
    expect(listingDateKey("nonsense", now)).toBe(0);
  });
});
