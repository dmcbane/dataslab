export type Rgb = [number, number, number];

const parts = (hex: string) => [1, 3, 5].map((at) => parseInt(hex.slice(at, at + 2), 16)) as Rgb;
const hexOf = (rgb: number[]) => `#${rgb.map((part) => Math.round(part).toString(16).padStart(2, "0")).join("")}`;

export const linear = (hex: string) =>
  parts(hex).map((part) => (part / 255 <= 0.04045 ? part / 255 / 12.92 : ((part / 255 + 0.055) / 1.055) ** 2.4)) as Rgb;

export const luminance = (hex: string) => {
  const [r, g, b] = linear(hex);
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
};

/** From 1 to 21, as WCAG counts it. */
export const contrast = (a: string, b: string) => {
  const [low, high] = [luminance(a), luminance(b)].sort((x, y) => x - y) as [number, number];
  return (high + 0.05) / (low + 0.05);
};

/** The colour, with just as much white as it needs to be read on all of these dark ones. */
export function lighten(hex: string, grounds: string[], wanted: number): string {
  for (let white = 0; white < 1; white += 0.05) {
    const mixed = hexOf(parts(hex).map((part) => part + (255 - part) * white));
    if (grounds.every((ground) => contrast(mixed, ground) >= wanted)) return mixed;
  }
  return "#ffffff";
}

/** What `getComputedStyle` says: "rgb(1, 2, 3)". */
export function fromComputed(text: string): string {
  const found = /^rgb\((\d+), (\d+), (\d+)\)$/.exec(text);
  if (!found) throw new Error(`"${text}" isn't a plain colour`);
  return hexOf(found.slice(1).map(Number));
}
