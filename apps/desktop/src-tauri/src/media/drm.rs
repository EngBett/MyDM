//! DRM detection for HLS and DASH manifests. Detection only: protected media is refused.

use std::sync::LazyLock;

use regex::Regex;

/// Known DRM system IDs (lower-case, without `urn:uuid:`).
const DRM_SYSTEM_IDS: &[&str] = &[
    "edef8ba9-79d6-4ace-a3c8-27dcd51d21ed", // Widevine
    "9a04f079-9840-4286-ab92-e65be0885f95", // PlayReady
    "94ce86fb-07ff-4f43-adb8-93d2fa968ca2", // FairPlay
    "e2719d58-a985-b3c9-781a-b030af78d30e", // ClearKey (EME)
    "1077efec-c0b2-4d02-ace3-3c1e52e2fb4b", // W3C common PSSH
    "f239e769-efa3-4850-9c16-a903c6932efb", // Adobe Primetime
];

const HLS_DRM_KEYFORMATS: &[&str] = &[
    "com.apple.streamingkeydelivery",
    "com.microsoft.playready",
    "com.widevine",
    "urn:uuid:edef8ba9-79d6-4ace-a3c8-27dcd51d21ed",
    "urn:uuid:9a04f079-9840-4286-ab92-e65be0885f95",
];

static ATTR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"([A-Z0-9-]+)=("[^"]*"|[^,]*)"#).unwrap());
static CONTENT_PROTECTION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?is)<(?:\w+:)?ContentProtection\b[^>]*schemeIdUri\s*=\s*"([^"]+)""#).unwrap());

/// HLS: `#EXT-X-KEY` / `#EXT-X-SESSION-KEY` with `METHOD=SAMPLE-AES*` or a DRM `KEYFORMAT`.
/// Plain `AES-128` (key served over HTTP) is not DRM.
pub fn hls_is_drm(manifest: &str) -> bool {
    manifest.lines().any(|line| {
        let line = line.trim();
        let Some(attrs) = line.strip_prefix("#EXT-X-KEY:").or_else(|| line.strip_prefix("#EXT-X-SESSION-KEY:")) else {
            return false;
        };
        let mut method = String::new();
        let mut keyformat = String::new();
        for c in ATTR.captures_iter(attrs) {
            let v = c[2].trim_matches('"').to_string();
            match &c[1] {
                "METHOD" => method = v.to_ascii_uppercase(),
                "KEYFORMAT" => keyformat = v.to_ascii_lowercase(),
                _ => {}
            }
        }
        method.starts_with("SAMPLE-AES") || HLS_DRM_KEYFORMATS.iter().any(|k| keyformat.starts_with(k))
    })
}

/// DASH: any `<ContentProtection>` with a DRM system ID, or the generic CENC scheme.
pub fn dash_is_drm(mpd: &str) -> bool {
    CONTENT_PROTECTION.captures_iter(mpd).any(|c| {
        let scheme = c[1].to_ascii_lowercase();
        scheme == "urn:mpeg:dash:mp4protection:2011"
            || DRM_SYSTEM_IDS.iter().any(|id| scheme.strip_prefix("urn:uuid:") == Some(id))
    })
}

pub fn manifest_is_drm(text: &str) -> bool {
    if text.trim_start().starts_with("#EXTM3U") {
        hls_is_drm(text)
    } else {
        dash_is_drm(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hls() {
        let clear = "#EXTM3U\n#EXT-X-VERSION:3\n#EXTINF:4,\nseg0.ts\n";
        let aes128 = "#EXTM3U\n#EXT-X-KEY:METHOD=AES-128,URI=\"key.bin\",IV=0x1\n#EXTINF:4,\nseg0.ts\n";
        let sample = "#EXTM3U\n#EXT-X-KEY:METHOD=SAMPLE-AES,URI=\"skd://x\",KEYFORMAT=\"com.apple.streamingkeydelivery\"\n";
        let widevine = "#EXTM3U\n#EXT-X-SESSION-KEY:METHOD=SAMPLE-AES-CTR,KEYFORMAT=\"urn:uuid:edef8ba9-79d6-4ace-a3c8-27dcd51d21ed\",URI=\"data:x\"\n";
        assert!(!hls_is_drm(clear));
        assert!(!hls_is_drm(aes128));
        assert!(hls_is_drm(sample));
        assert!(hls_is_drm(widevine));
    }

    #[test]
    fn dash() {
        let clear = r#"<MPD><Period><AdaptationSet mimeType="video/mp4"/></Period></MPD>"#;
        let cenc = r#"<MPD><AdaptationSet><ContentProtection schemeIdUri="urn:mpeg:dash:mp4protection:2011" value="cenc"/>
            <ContentProtection schemeIdUri="urn:uuid:EDEF8BA9-79D6-4ACE-A3C8-27DCD51D21ED"/></AdaptationSet></MPD>"#;
        let ns = r#"<MPD><cenc:x/><ContentProtection
            schemeIdUri="urn:uuid:9a04f079-9840-4286-ab92-e65be0885f95"/></MPD>"#;
        assert!(!dash_is_drm(clear));
        assert!(dash_is_drm(cenc));
        assert!(dash_is_drm(ns));
    }

    #[test]
    fn fixtures_classify() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../test-fixtures/static/video");
        let hls = std::fs::read_to_string(dir.join("drm-fake.m3u8")).unwrap();
        let mpd = std::fs::read_to_string(dir.join("drm-fake.mpd")).unwrap();
        let clear = std::fs::read_to_string(dir.join("clear-aes128.m3u8")).unwrap();
        assert!(manifest_is_drm(&hls));
        assert!(manifest_is_drm(&mpd));
        assert!(!manifest_is_drm(&clear));
    }
}
