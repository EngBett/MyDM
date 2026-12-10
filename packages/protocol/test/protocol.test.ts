import { describe, expect, it } from "vitest"
import { CaptureRequest, classifyMedia, ProgressEvent } from "../src/index"

describe("protocol", () => {
  it("validates a capture request", () => {
    const r = CaptureRequest.parse({
      url: "https://example.com/a.mp4",
      kind: "file",
      pageUrl: "https://example.com/",
      headers: { Referer: "https://example.com/" },
    })
    expect(r.kind).toBe("file")
    expect(() => CaptureRequest.parse({ url: "nope", kind: "file", pageUrl: "", headers: {} })).toThrow()
  })
  it("classifies media", () => {
    expect(classifyMedia("https://x.test/v/master.m3u8")).toBe("hls")
    expect(classifyMedia("https://x.test/manifest", "application/dash+xml")).toBe("dash")
    expect(classifyMedia("https://x.test/a", "video/mp4")).toBe("file")
    expect(classifyMedia("https://x.test/a.mp3")).toBe("file")
    expect(classifyMedia("https://x.test/a.html", "text/html")).toBeNull()
  })
  it("parses progress", () => {
    expect(ProgressEvent.parse({ id: "1", status: "downloading", bytesDone: 1, speedBps: 2 }).id).toBe("1")
  })
})
