// The prototype's entry. Everything on the page is fake and in memory; see README.md.
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { Prototype } from "./frame/Prototype";
import "./tokens.css";

const root = document.getElementById("root");
if (root !== null) {
  createRoot(root).render(
    <StrictMode>
      <Prototype />
    </StrictMode>,
  );
}
