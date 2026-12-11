import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import App from "./App";
import "./styles/app.css";
import "./styles/features.css";
import "./styles/vivid.css";

async function start() {
  // Browser review mode only (`VITE_MOCK_IPC=1 pnpm dev`); statically removed from real builds.
  if (import.meta.env.VITE_MOCK_IPC === "1") {
    await import("./dev/mockIpc");
  }
  createRoot(document.getElementById("root")!).render(
    <StrictMode>
      <App />
    </StrictMode>,
  );
}

void start();
