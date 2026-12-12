// SPDX-License-Identifier: AGPL-3.0-or-later
// Live view decoding: H.264 access units (Annex-B) -> WebCodecs -> canvas.
// Message format: see src-tauri/src/live.rs.

export const KIND_CONFIG = 0;
export const KIND_KEY = 1;

/** Splits an Annex-B stream into NAL units (without start codes). */
export function splitAnnexB(data: Uint8Array): Uint8Array[] {
  const out: Uint8Array[] = [];
  let start = -1;
  let i = 0;
  while (i + 3 <= data.length) {
    if (data[i] === 0 && data[i + 1] === 0 && data[i + 2] === 1) {
      if (start >= 0) out.push(trimZeros(data.subarray(start, i)));
      start = i + 3;
      i += 3;
    } else {
      i++;
    }
  }
  if (start >= 0) out.push(data.subarray(start));
  return out;
}

function trimZeros(b: Uint8Array): Uint8Array {
  let end = b.length;
  while (end > 0 && b[end - 1] === 0) end--;
  return b.subarray(0, end);
}

/** NAL units -> 4-byte length prefixed (AVCC sample). */
export function toAvcc(nals: Uint8Array[]): Uint8Array {
  const size = nals.reduce((n, x) => n + 4 + x.length, 0);
  const out = new Uint8Array(size);
  const dv = new DataView(out.buffer);
  let p = 0;
  for (const n of nals) {
    dv.setUint32(p, n.length);
    out.set(n, p + 4);
    p += 4 + n.length;
  }
  return out;
}

/** avcC decoder configuration record from SPS and PPS NAL units. */
export function avcC(sps: Uint8Array, pps: Uint8Array): Uint8Array {
  const out = new Uint8Array(11 + sps.length + pps.length);
  out.set([1, sps[1], sps[2], sps[3], 0xff, 0xe1, sps.length >> 8, sps.length & 255]);
  out.set(sps, 8);
  let p = 8 + sps.length;
  out.set([1, pps.length >> 8, pps.length & 255], p);
  out.set(pps, p + 3);
  return out;
}

export function codecString(sps: Uint8Array): string {
  const h = (b: number) => b.toString(16).padStart(2, "0");
  return `avc1.${h(sps[1])}${h(sps[2])}${h(sps[3])}`;
}

export const liveSupported = typeof VideoDecoder !== "undefined";

export interface LivePlayer {
  push(message: ArrayBuffer): void;
  close(): void;
}

/** Decodes messages and draws them on the canvas. */
export function createPlayer(canvas: HTMLCanvasElement, onError: (e: string) => void): LivePlayer {
  const ctx = canvas.getContext("2d");
  let decoder: VideoDecoder | null = null;
  let waitKey = true;
  let drawn: VideoFrame | null = null;
  let raf = 0;

  // Draw at most once per display frame, always the latest decoded frame.
  const paint = () => {
    raf = 0;
    if (!drawn || !ctx) return;
    if (canvas.width !== drawn.displayWidth) canvas.width = drawn.displayWidth;
    if (canvas.height !== drawn.displayHeight) canvas.height = drawn.displayHeight;
    ctx.drawImage(drawn, 0, 0);
    drawn.close();
    drawn = null;
  };

  const configure = (annexb: Uint8Array) => {
    const nals = splitAnnexB(annexb);
    const sps = nals.find((n) => (n[0] & 0x1f) === 7);
    const pps = nals.find((n) => (n[0] & 0x1f) === 8);
    if (!sps || !pps) {
      onError("missing SPS/PPS");
      return;
    }
    decoder?.close();
    decoder = new VideoDecoder({
      output: (f) => {
        drawn?.close();
        drawn = f;
        if (!raf) raf = requestAnimationFrame(paint);
      },
      error: (e) => onError(e.message),
    });
    decoder.configure({
      codec: codecString(sps),
      description: avcC(sps, pps),
      optimizeForLatency: true,
    });
    waitKey = true;
  };

  return {
    push(m) {
      const v = new Uint8Array(m);
      if (v.length < 6) return;
      const kind = v[0];
      const ts = new DataView(m).getUint32(1);
      const body = v.subarray(5);
      if (kind === KIND_CONFIG) return configure(body);
      if (!decoder || decoder.state !== "configured") return;
      if (waitKey && kind !== KIND_KEY) return;
      waitKey = false;
      // Do not let a slow decoder build up delay: drop until the next keyframe.
      if (decoder.decodeQueueSize > 10) {
        waitKey = true;
        return;
      }
      decoder.decode(
        new EncodedVideoChunk({
          type: kind === KIND_KEY ? "key" : "delta",
          timestamp: Math.round((ts / 90000) * 1e6),
          data: toAvcc(splitAnnexB(body)),
        }),
      );
    },
    close() {
      if (raf) cancelAnimationFrame(raf);
      drawn?.close();
      drawn = null;
      if (decoder && decoder.state !== "closed") decoder.close();
      decoder = null;
    },
  };
}
