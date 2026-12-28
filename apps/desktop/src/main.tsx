import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import App from "./App";
import Overlay from "./Overlay";
import Shelf from "./Shelf";
import ToolPanel from "./ToolPanel";
import "./index.css";

const hash = location.hash;
const param = new URLSearchParams(location.search).get("window");
let view = <App />;

if (hash === "#overlay" || param === "overlay") {
  document.documentElement.style.background = "transparent";
  document.body.style.background = "transparent";
  view = <Overlay />;
} else if (hash === "#shelf" || param === "shelf") {
  document.documentElement.style.background = "transparent";
  document.body.style.background = "transparent";
  view = <Shelf />;
} else if (hash.startsWith("#tool") || param === "tool") {
  view = <ToolPanel initialTool="crop" initialPath="" />;
}

createRoot(document.getElementById("root")!).render(<StrictMode>{view}</StrictMode>);
