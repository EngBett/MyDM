/**
 * PostCSS plugin that makes Tailwind v4 / shadcn CSS work inside a shadow root
 * injected into arbitrary pages:
 *  1. rem → px (16px base): rem follows the *page's* <html> font size, which sites change.
 *  2. `:root` → `:root, :host` so theme variables reach the shadow tree.
 *  3. `@property` is ignored in shadow DOM, so emit its initial values as plain variables.
 */
const REM = /(-?\d*\.?\d+)rem\b/g

export default function shadowDom() {
  return {
    postcssPlugin: "mydm-shadow-dom",
    OnceExit(root, { AtRule, Rule, Declaration }) {
      const initials = []
      root.walkAtRules("property", (at) => {
        let initial = null
        at.walkDecls("initial-value", (d) => (initial = d.value))
        initials.push([at.params.trim(), initial ?? "initial"])
      })
      root.walkDecls((d) => {
        if (d.value.includes("rem")) d.value = d.value.replace(REM, (_, n) => `${+(parseFloat(n) * 16).toFixed(3)}px`)
      })
      root.walkAtRules("media", (at) => {
        if (at.params.includes("rem")) at.params = at.params.replace(REM, (_, n) => `${parseFloat(n) * 16}px`)
      })
      root.walkRules((r) => {
        if (r.selectors?.some((s) => s.trim() === ":root")) {
          r.selectors = [...new Set(r.selectors.flatMap((s) => (s.trim() === ":root" ? [":root", ":host"] : [s])))]
        }
      })
      if (initials.length) {
        const rule = new Rule({ selector: ":host, :host *, ::before, ::after" })
        for (const [name, value] of initials) rule.append(new Declaration({ prop: name, value }))
        const layer = new AtRule({ name: "layer", params: "base" })
        layer.append(rule)
        root.prepend(layer)
      }
    },
  }
}
shadowDom.postcss = true
