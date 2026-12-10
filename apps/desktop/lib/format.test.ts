import { describe, expect, it } from "vitest"
import { formatBytes, formatEta, parseRate, percent } from "./format"

describe("format", () => {
  it("bytes", () => {
    expect(formatBytes(512)).toBe("512 B")
    expect(formatBytes(1536)).toBe("1.5 KB")
    expect(formatBytes(16 * 1024 * 1024)).toBe("16.0 MB")
    expect(formatBytes(null)).toBe("—")
  })
  it("eta", () => {
    expect(formatEta(5)).toBe("5s")
    expect(formatEta(125)).toBe("2m 5s")
    expect(formatEta(3 * 3600 + 60)).toBe("3h 1m")
  })
  it("rate + percent", () => {
    expect(parseRate("2 MB")).toBe(2 * 1024 * 1024)
    expect(parseRate("512")).toBe(512 * 1024)
    expect(parseRate("abc")).toBeNull()
    expect(percent(50, 200)).toBe(25)
  })
})
