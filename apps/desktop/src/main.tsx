import React from "react";
import ReactDOM from "react-dom/client";
import { CompactShell } from "./shell/CompactShell";
import "./styles.css";

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <CompactShell />
  </React.StrictMode>
);
