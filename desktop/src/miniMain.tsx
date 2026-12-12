import React from "react";
import ReactDOM from "react-dom/client";
import { MiniPlayer } from "./components/MiniPlayer";
import "./styles/index.css";

ReactDOM.createRoot(document.getElementById("root")!).render(
  <React.StrictMode>
    <MiniPlayer />
  </React.StrictMode>
);
