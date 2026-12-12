import { expect, test } from "vitest";
import { distanceM, formatDistance, getTrackApi, pathLength } from "./gps";

test("distances", () => {
  // 0.001° of latitude ≈ 111.2 m
  expect(distanceM({ lat: 46, lon: 11 }, { lat: 46.001, lon: 11 })).toBeCloseTo(111.2, 0);
  expect(pathLength([{ lat: 46, lon: 11 }, { lat: 46.001, lon: 11 }, { lat: 46.002, lon: 11 }])).toBeCloseTo(222.4, 0);
  expect(formatDistance(950)).toBe("950 m");
  expect(formatDistance(12345)).toBe("12.35 km");
});

test("demo track storage drops inaccurate points", async () => {
  const api = getTrackApi();
  await api.start();
  const t0 = Date.UTC(2026, 11, 12, 7, 0, 0);
  await api.add([
    { timeMs: t0, lat: 46, lon: 11, ele: null, accuracy: 5 },
    { timeMs: t0 + 1000, lat: 46.0005, lon: 11, ele: null, accuracy: 300 },
    { timeMs: t0 + 2000, lat: 46.001, lon: 11, ele: null, accuracy: 8 },
  ]);
  const f = await api.stop();
  expect(f?.points).toBe(2);
  expect(f?.distanceM).toBeCloseTo(111.2, 0);
  expect((await api.list()).length).toBe(1);
});
