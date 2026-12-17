import "@fontsource-variable/inter/index.css";
import "@fontsource-variable/manrope/index.css";
import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import "./index.css";
import { applyCachedTheme } from "./theme";

if (new URLSearchParams(window.location.search).get("view") !== "capsule") applyCachedTheme();

ReactDOM.createRoot(document.getElementById("root")!).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>,
);
