import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import { installIos } from "./ios";

// The iPhone app's `window.Sokki…` objects (Android puts its own there).
installIos();

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>,
);
