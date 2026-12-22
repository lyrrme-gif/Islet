// oggOpus.ts: packs Opus sound packets into an Ogg file, the form WhatsApp wants for voice messages (task 147 step 5). The rules of the format: RFC 3533 (Ogg) and RFC 7845 (Opus in Ogg).

// The check number of an Ogg page (a CRC-32 with Ogg's own settings).
function crc(bytes: Uint8Array): number {
  let value = 0;
  for (const byte of bytes) {
    // Mix the next byte into the top.
    value ^= byte << 24;
    // Then work through its 8 bits.
    for (let bit = 0; bit < 8; bit++) value = value & 0x80000000 ? (value << 1) ^ 0x04c11db7 : value << 1;
  }
  // As a number without sign.
  return value >>> 0;
}

// One Ogg page holding one packet. flags: 2 = first page, 4 = last page. position = how many samples (at 48000 a second) are done at its end.
function page(packet: Uint8Array, flags: number, position: number, number: number): Uint8Array {
  // A packet is cut into pieces of 255; the last piece is shorter (it may be 0), which marks its end.
  const pieces = Math.floor(packet.length / 255) + 1;
  const out = new Uint8Array(27 + pieces + packet.length);
  const view = new DataView(out.buffer);
  // The page label "OggS"; version 0 is already there.
  out.set([79, 103, 103, 83]);
  view.setUint8(5, flags);
  view.setBigUint64(6, BigInt(position), true);
  // Any number, the same on every page of this file.
  view.setUint32(14, 0x49534c54, true);
  view.setUint32(18, number, true);
  view.setUint8(26, pieces);
  // The piece lengths.
  out.fill(255, 27, 27 + pieces - 1);
  out[27 + pieces - 1] = packet.length % 255;
  out.set(packet, 27 + pieces);
  // The check number is counted with its own place still empty.
  view.setUint32(22, crc(out), true);
  return out;
}

// Text as bytes.
const bytes = (text: string): Uint8Array => new TextEncoder().encode(text);

// The whole file: two label pages, then one page per packet. "samples" = how long each packet is, at 48000 a second.
export function oggOpus(packets: { data: Uint8Array; samples: number }[]): Uint8Array<ArrayBuffer> {
  // Samples the player throws away at the start (the encoder's warm up).
  const skip = 312;
  // First label: "OpusHead", version 1, 1 channel, the skip, 48000 samples a second, no volume change.
  const head = new Uint8Array(19);
  head.set(bytes("OpusHead"));
  const view = new DataView(head.buffer);
  view.setUint8(8, 1);
  view.setUint8(9, 1);
  view.setUint16(10, skip, true);
  view.setUint32(12, 48000, true);
  // Second label: "OpusTags", who made it, and no tags.
  const maker = bytes("Islet");
  const tags = new Uint8Array(16 + maker.length);
  tags.set(bytes("OpusTags"));
  new DataView(tags.buffer).setUint32(8, maker.length, true);
  tags.set(maker, 12);
  // Build the pages.
  const pages = [page(head, 2, 0, 0), page(tags, 0, 0, 1)];
  let position = 0;
  packets.forEach((packet, index) => {
    position += packet.samples;
    pages.push(page(packet.data, index === packets.length - 1 ? 4 : 0, position, index + 2));
  });
  // Glue them together.
  const out = new Uint8Array(pages.reduce((sum, one) => sum + one.length, 0));
  let at = 0;
  for (const one of pages) {
    out.set(one, at);
    at += one.length;
  }
  return out;
}
