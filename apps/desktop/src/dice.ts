const randomByte = () => crypto.getRandomValues(new Uint8Array(1))[0];

/** Rolls dice with up to 256 sides. */
export function roll(count: number, sides: number, byte: () => number = randomByte): number[] {
  // Above this, low sides would come up more often.
  const fair = 256 - (256 % sides);
  return Array.from({ length: count }, () => {
    let value = byte();
    while (value >= fair) value = byte();
    return (value % sides) + 1;
  });
}
