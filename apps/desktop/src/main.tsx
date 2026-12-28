import { lazy, Suspense } from "react";
import { createRoot } from "react-dom/client";
import "./index.css";

// One page, several windows. Each window loads only its own code.
const views = {
  wheel: lazy(() => import("./windows/Wheel")),
  tool: lazy(() => import("./studio/Studio")),
  float: lazy(() => import("./windows/Float")),
  panel: lazy(() => import("./windows/Panel")),
  stickers: lazy(() => import("./windows/Stickers")),
  main: lazy(() => import("./windows/Main")),
};
const name = location.hash.slice(1);
const id = (name in views ? name : "main") as keyof typeof views;
// The rest have a frosted window behind them, which the page tints.
if (["wheel", "float", "stickers"].includes(id)) document.documentElement.classList.add("clear");

// Nothing in the app needs the browser's own menu, except copying from text fields.
addEventListener("contextmenu", (e) => {
  if (!(e.target as Element).closest?.("input, textarea, .select-text")) e.preventDefault();
});

const View = views[id];
createRoot(document.getElementById("root")!).render(
  <Suspense>
    <View />
  </Suspense>,
);
