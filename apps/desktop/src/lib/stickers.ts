/**
 * DropArc's own sticker drawings, in a wax-crayon style: a white cut-out edge, wobbly outlines and
 * a grainy fill. Each one is a list of shapes on a 120 x 120 sheet. "C" is the colour people can change.
 */
type Shape = [d: string, fill?: string, stroke?: string, width?: number];
type Art = { name: string; group: string; color: string; shapes: Shape[] };

const INK = "#2b2a33";
const oval = (x: number, y: number, rx: number, ry = rx) => `M${x - rx} ${y}a${rx} ${ry} 0 1 0 ${2 * rx} 0a${rx} ${ry} 0 1 0 ${-2 * rx} 0Z`;
const face = (x: number, y: number, s = 1): Shape[] => [
  [oval(x - 9 * s, y, 2.6 * s), INK, "none"],
  [oval(x + 9 * s, y, 2.6 * s), INK, "none"],
  [`M${x - 5 * s} ${y + 5 * s}q${5 * s} ${6 * s} ${10 * s} 0`, "none", INK, 2.8],
];

export const ART: Record<string, Art> = {
  heart: { name: "Heart", group: "Marks", color: "#ef4b5f", shapes: [["M60 98C22 72 16 50 24 36c8-14 28-13 36 4 8-17 28-18 36-4 8 14 2 36-36 62Z", "C"], ["M34 42c2-5 6-7 10-7", "none", "#fff", 5]] },
  star: { name: "Star", group: "Marks", color: "#ffc53d", shapes: [["M60 17l13 27 30 4-22 21 6 30-27-15-27 15 6-30-22-21 30-4Z", "C"], ...face(60, 58, 0.9)] },
  tick: { name: "Tick", group: "Marks", color: "#2fae66", shapes: [["M22 64l14-13 17 17 36-42 14 12-49 59Z", "C"]] },
  cross: { name: "Cross", group: "Marks", color: "#ef4b5f", shapes: [["M31 22l29 27 28-27 13 13-27 26 27 27-13 13-28-27-29 27-12-13 27-27-27-26Z", "C"]] },
  arrow: { name: "Arrow", group: "Marks", color: "#3b7bff", shapes: [["M16 50l50-2-1-20 41 32-39 33-1-20-49 1Z", "C"]] },
  loop: { name: "Loop arrow", group: "Marks", color: "#ff7a3d", shapes: [["M16 84c30 8 58-8 60-36 0-18-24-18-24 0 0 22 32 28 50 4M84 48l19 3-4 20", "none", "C", 8]] },
  ring: { name: "Circle it", group: "Marks", color: "#ef4b5f", shapes: [["M84 28C52 14 14 32 15 62c1 30 42 38 68 27 26-11 29-44 6-59-14-9-37-10-52-2", "none", "C", 7]] },
  underline: { name: "Underline", group: "Marks", color: "#3b7bff", shapes: [["M12 54c30-8 62-9 96-5-28 3-52 6-72 13 20-3 38-3 56-1", "none", "C", 8]] },
  bolt: { name: "Bolt", group: "Marks", color: "#ffc53d", shapes: [["M68 13L29 66l25 2-9 40 45-57-26-3Z", "C"]] },
  bang: { name: "Look here", group: "Marks", color: "#ef4b5f", shapes: [["M46 16l28-2-7 58-14 1Z", "C"], [oval(60, 93, 10), "C"]] },

  sun: { name: "Sun", group: "Nature", color: "#ffb52e", shapes: [["M60 9v14M60 97v14M9 60h14M97 60h14M24 24l10 10M86 86l10 10M96 24L86 34M34 86L24 96", "none", "C", 8], [oval(60, 60, 27), "C"], ...face(60, 57)] },
  cloud: { name: "Cloud", group: "Nature", color: "#9fd0ff", shapes: [["M33 88c-26-1-25-34-1-34 1-28 40-33 48-9 27-5 33 41 3 43Z", "C"], ...face(58, 66)] },
  rainbow: { name: "Rainbow", group: "Nature", color: "#ef4b5f", shapes: [["M18 88c0-56 84-56 84 0", "none", "C", 12], ["M30 88c0-40 60-40 60 0", "none", "#ffc53d", 12], ["M42 88c0-24 36-24 36 0", "none", "#3b9bff", 12]] },
  flower: { name: "Flower", group: "Nature", color: "#ff8fb8", shapes: [["M60 66c2 16 0 30-2 44M60 96c10-12 20-10 24-8-3 9-13 13-24 11", "none", "#3f9a55", 6], [oval(60, 25, 14), "C"], [oval(81, 40, 14), "C"], [oval(73, 62, 14), "C"], [oval(47, 62, 14), "C"], [oval(39, 40, 14), "C"], [oval(60, 46, 12), "#ffd257"]] },
  leaf: { name: "Leaf", group: "Nature", color: "#5dbb63", shapes: [["M24 96C14 48 46 18 98 20c4 50-24 82-66 70Z", "C"], ["M20 104C36 76 56 54 80 38M46 74l-3-20M60 60l-2-18M50 72l20 2", "none", INK, 3]] },
  mushroom: { name: "Mushroom", group: "Nature", color: "#ef5a4c", shapes: [["M46 62c0 14-3 28-7 38 12 8 30 8 42 0-4-10-7-24-7-38Z", "#fff1d8"], ["M14 62c2-60 90-60 92 0-22 10-70 10-92 0Z", "C"], [oval(42, 42, 7), "#fff", "none"], [oval(68, 32, 8), "#fff", "none"], [oval(86, 52, 6), "#fff", "none"], ...face(60, 80, 0.8)] },
  cactus: { name: "Cactus", group: "Nature", color: "#58b374", shapes: [["M46 84V70c-17 0-24-5-24-14V46c0-10 15-10 15 0v8h9V34c0-20 28-20 28 0v14h9V38c0-10 15-10 15 0v14c0 9-7 13-24 13v19Z", "C"], ["M36 84h48l-6 25H42Z", "#e98a52"], ...face(60, 42, 0.8)] },
  moon: { name: "Moon", group: "Nature", color: "#ffd257", shapes: [["M74 14C38 16 20 44 27 73c7 28 42 40 68 19-36 2-54-42-21-78Z", "C"], ["M92 28l3 8 8 1-6 6 2 8-7-4-7 4 1-8-6-6 9-1Z", "#fff6cf"]] },

  cat: { name: "Cat", group: "Friends", color: "#ffa24c", shapes: [["M24 20l24 15c8-2 16-2 24 0l24-15 2 42c2 52-78 52-76 0Z", "C"], ...face(60, 62, 1.4), ["M12 64l17 4M13 80l16-3M108 64l-17 4M107 80l-16-3", "none", INK, 3]] },
  bear: { name: "Bear", group: "Friends", color: "#b98255", shapes: [[oval(30, 33, 15), "C"], [oval(90, 33, 15), "C"], [oval(60, 62, 43, 40), "C"], [oval(60, 76, 19, 14), "#f3dcc0", "none"], [oval(60, 69, 7, 5), INK, "none"], [oval(41, 54, 4), INK, "none"], [oval(79, 54, 4), INK, "none"], ["M52 80q8 7 16 0", "none", INK, 3]] },
  frog: { name: "Frog", group: "Friends", color: "#6cc25a", shapes: [[oval(36, 34, 17), "C"], [oval(84, 34, 17), "C"], ["M14 70c0-46 92-46 92 0 0 42-92 42-92 0Z", "C"], [oval(36, 34, 8), "#fff"], [oval(84, 34, 8), "#fff"], [oval(37, 35, 4), INK, "none"], [oval(83, 35, 4), INK, "none"], ["M34 72q26 20 52 0", "none", INK, 4]] },
  fish: { name: "Fish", group: "Friends", color: "#45b8d8", shapes: [["M78 60l28-24-3 25 5 25Z", "C"], ["M12 62c18-40 58-38 74-2-18 38-58 40-74 2Z", "C"], [oval(33, 55, 5), INK, "none"], ["M50 44c8 10 8 24 0 34", "none", INK, 3]] },
  bee: { name: "Bee", group: "Friends", color: "#ffc53d", shapes: [[oval(50, 34, 15, 21), "#dff1ff"], [oval(76, 34, 15, 21), "#dff1ff"], [oval(61, 70, 43, 28), "C"], ["M54 45c-4 17-4 34 0 50M76 46c4 17 4 31 0 48", "none", INK, 8], [oval(32, 64, 4), INK, "none"], ["M24 76q6 5 11 1", "none", INK, 3]] },
  ghost: { name: "Ghost", group: "Friends", color: "#e9e5ff", shapes: [["M24 104c2-22-6-88 36-88s34 66 36 88l-13-9-11 11-12-11-12 11-11-11Z", "C"], ...face(60, 52, 1.2)] },

  mug: { name: "Mug", group: "Treats", color: "#ef6a5a", shapes: [["M82 50c28-6 28 34-3 32", "none", "C", 7], ["M22 44h62l-5 52c-12 8-40 8-52 0Z", "C"], ["M40 32c-6-8 6-10 0-20M62 32c-6-8 6-10 0-20", "none", "#a9a7b8", 5], ...face(52, 66)] },
  pizza: { name: "Pizza", group: "Treats", color: "#ffc94f", shapes: [["M18 34L62 110l42-78C78 20 42 20 18 34Z", "C"], ["M12 32c30-18 66-18 96-1l-6 11C76 30 46 30 19 43Z", "#d98b45"], [oval(48, 54, 7), "#e2503f"], [oval(74, 52, 7), "#e2503f"], [oval(61, 78, 7), "#e2503f"]] },
  cherry: { name: "Cherries", group: "Treats", color: "#e5384f", shapes: [["M38 70c2-24 18-40 40-52-2 22 2 34 6 48", "none", "#4b8f4a", 6], ["M76 18c14-6 26 0 30 10-14 6-26 2-30-10Z", "#5dbb63"], [oval(38, 84, 20), "C"], [oval(83, 82, 20), "C"], ["M29 76c2-4 5-6 8-6M74 74c2-4 5-6 8-6", "none", "#fff", 4]] },
  cone: { name: "Ice cream", group: "Treats", color: "#ff9fc4", shapes: [["M36 58l25 52 24-52Z", "#e3a262"], ["M30 58c-12-46 72-46 60 0-6 9-14 9-18 2-6 9-16 9-22 0-5 7-15 6-20-2Z", "C"], [oval(62, 18, 7), "#e5384f"], ["M54 76l12 14M70 74L58 92", "none", "#b87a3e", 3]] },
  donut: { name: "Donut", group: "Treats", color: "#ff86b5", shapes: [[oval(60, 60, 44), "#dfa262"], ["M22 56c2-50 74-50 76 0 1 14-10 12-14 24-7 10-14 0-22 8-10 8-14-4-24-4-12 0-17-14-16-28Z", "C"], [oval(60, 58, 14), "#fff"], ["M36 42l6 6M80 36l-5 7M84 60l7 3M32 64l7-2M62 27l-1 8M52 82l3-6", "none", "#fff6cf", 5]] },

  rocket: { name: "Rocket", group: "Things", color: "#f25c54", shapes: [["M46 88c-4 10 6 16 14 24 8-8 18-14 14-24Z", "#ffb52e"], ["M40 60L20 80l4 16 20-10M80 60l20 20-4 16-20-10", "C"], ["M60 8c26 22 26 56 16 82H44C34 64 34 30 60 8Z", "#f4f3f8"], ["M60 8c10 9 16 18 19 28H41C44 26 50 17 60 8Z", "C"], [oval(60, 56, 10), "#7cc6ff"]] },
  planet: { name: "Planet", group: "Things", color: "#9b7bff", shapes: [[oval(60, 60, 30), "C"], ["M32 72C6 88 8 98 44 82c34-15 66-42 60-50-3-4-12-2-22 3", "none", "#ffc53d", 7], ["M46 46c4-5 9-7 14-7", "none", "#fff", 4]] },
  bulb: { name: "Idea", group: "Things", color: "#ffd257", shapes: [["M46 82c0-14-20-20-20-42 0-40 68-40 68 0 0 22-20 28-20 42Z", "C"], ["M46 82h28l-2 18c-6 8-18 8-24 0Z", "#b9bccb"], ["M50 46l10 10 10-10M60 56v24", "none", INK, 4]] },
  trophy: { name: "Trophy", group: "Things", color: "#ffc53d", shapes: [["M36 28H15c0 24 10 32 26 32M84 28h21c0 24-10 32-26 32", "none", "C", 7], ["M32 16h56c2 34-6 54-28 56C38 70 30 50 32 16Z", "C"], ["M54 72h12v18H54ZM38 90h44v14H38Z", "#c98a3c"]] },
  note: { name: "Note", group: "Things", color: "#ffe066", shapes: [["M20 18l80 3-3 62-20 20-59-3Z", "C"], ["M97 83l-20 1v19Z", "#e8bd3a"], ["M34 40l50 2M34 56l50 2M34 72l30 1", "none", INK, 4]] },
  flag: { name: "Flag", group: "Things", color: "#ef4b5f", shapes: [["M32 14v96", "none", "#8a6a4e", 8], ["M36 18c22-10 36 12 62 0v44c-26 12-40-10-62 0Z", "C"]] },
};

export const GROUPS = [...new Set(Object.values(ART).map((a) => a.group))];
export const COLORS = ["#ef4b5f", "#ff7a3d", "#ffc53d", "#5dbb63", "#45b8d8", "#3b7bff", "#9b7bff", "#ff8fb8", "#2b2a33", "#ffffff"];

const cache = new Map<string, string>();
const WOBBLE = `<feTurbulence type="fractalNoise" baseFrequency=".045" numOctaves="2" seed="4" result="n"/><feDisplacementMap in="SourceGraphic" in2="n" scale="3.4" result="d"/>`;

/** A drawing as an SVG data URL, usable in an <img> and inside other SVGs. */
export function stickerUrl(id: string, color?: string | null): string {
  const art = ART[id];
  if (!art) return "";
  const c = /^#[0-9a-f]{6}$/i.test(color ?? "") ? color! : art.color;
  const hit = cache.get(id + c);
  if (hit) return hit;
  const draw = ([d, f = "none", st, w = 4]: Shape, edge: boolean) => {
    const fill = f === "C" ? c : f;
    const stroke = st === "C" ? c : (st ?? INK);
    const lw = stroke === "none" ? 0 : w;
    if (edge) return `<path d="${d}" fill="${fill === "none" ? "none" : "#fff"}" stroke="#fff" stroke-width="${lw + 12}"/>`;
    // An open crayon line gets a dark rim, so light colours stay readable.
    const rim = fill === "none" && st === "C" ? `<path d="${d}" fill="none" stroke="${INK}" stroke-width="${w + 5}"/>` : "";
    return `${rim}<path d="${d}" fill="${fill}" stroke="${stroke}" stroke-width="${lw}"/>`;
  };
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 120 120" width="480" height="480"><defs><filter id="w" filterUnits="userSpaceOnUse" x="-8" y="-8" width="136" height="136">${WOBBLE}</filter><filter id="g" filterUnits="userSpaceOnUse" x="-8" y="-8" width="136" height="136">${WOBBLE}<feTurbulence type="fractalNoise" baseFrequency=".42 .6" numOctaves="2" seed="9"/><feColorMatrix values="0 0 0 0 1 0 0 0 0 1 0 0 0 0 1 0 0 0 -6 2.9" result="t"/><feComposite in="t" in2="d" operator="in"/><feComponentTransfer result="s"><feFuncA type="linear" slope=".28"/></feComponentTransfer><feMerge><feMergeNode in="d"/><feMergeNode in="s"/></feMerge></filter></defs><g stroke-linecap="round" stroke-linejoin="round" transform="translate(7 7) scale(.883)"><g filter="url(#w)">${art.shapes.map((s) => draw(s, true)).join("")}</g><g filter="url(#g)">${art.shapes.map((s) => draw(s, false)).join("")}</g></g></svg>`;
  const url = `data:image/svg+xml,${encodeURIComponent(svg)}`;
  cache.set(id + c, url);
  return url;
}
