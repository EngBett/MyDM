import tailwind from "@tailwindcss/postcss"
import shadowDom from "./postcss-shadow-dom.mjs"

// Tailwind first, then make the CSS safe for a shadow root on any web page.
export default { plugins: [tailwind(), shadowDom()] }
