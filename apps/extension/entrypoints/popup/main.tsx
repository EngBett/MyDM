import "@fontsource-variable/source-sans-3"
import "@/styles/app.css"

import { StrictMode } from "react"
import { createRoot } from "react-dom/client"

import { App } from "./App"

if (window.matchMedia("(prefers-color-scheme: dark)").matches) document.documentElement.classList.add("dark")

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <App />
  </StrictMode>,
)
