import { describe, expect, it } from "vitest";
import { avcC, codecString, splitAnnexB, toAvcc } from "./live";

describe("live view helpers", () => {
  it("splits Annex-B with 3 and 4 byte start codes", () => {
    const d = new Uint8Array([0, 0, 0, 1, 0x67, 1, 2, 0, 0, 1, 0x68, 3]);
    const n = splitAnnexB(d);
    expect(n.map((x) => Array.from(x))).toEqual([[0x67, 1, 2], [0x68, 3]]);
  });

  it("length-prefixes NAL units", () => {
    expect(Array.from(toAvcc([new Uint8Array([0x65, 9])]))).toEqual([0, 0, 0, 2, 0x65, 9]);
  });

  it("builds the avcC record and codec string of the GA300 stream", () => {
    const sps = new Uint8Array([0x67, 0x64, 0x00, 0x28, 0xac]);
    const pps = new Uint8Array([0x68, 0xee]);
    const c = avcC(sps, pps);
    expect(Array.from(c.subarray(0, 8))).toEqual([1, 0x64, 0, 0x28, 0xff, 0xe1, 0, 5]);
    expect(c.length).toBe(8 + 5 + 3 + 2);
    expect(codecString(sps)).toBe("avc1.640028");
  });
});
