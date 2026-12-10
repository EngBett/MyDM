//! Pairing: a short-lived 6-digit code shown in the app is exchanged once for a
//! random 256-bit bearer token. Only the token's SHA-256 is stored.

use std::{
    sync::{Mutex, RwLock},
    time::{Duration, Instant},
};

use rand::Rng;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{db::Db, error::Result};

const CODE_TTL: Duration = Duration::from_secs(300);
const MAX_FAILURES: u32 = 5;
const KV_KEY: &str = "bridge_pairings";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Paired {
    pub token_sha256: String,
    /// Origin recorded at pairing (`chrome-extension://…` / `moz-extension://…`), or None.
    pub origin: Option<String>,
    pub created_at: i64,
}

struct Code {
    code: String,
    issued: Instant,
    failures: u32,
}

pub struct Pairing {
    db: Db,
    code: Mutex<Option<Code>>,
    paired: RwLock<Vec<Paired>>,
}

pub fn hash_token(t: &str) -> String {
    hex::encode(Sha256::digest(t.as_bytes()))
}

impl Pairing {
    pub async fn load(db: Db) -> Result<Self> {
        let paired = db.get_kv(KV_KEY).await?.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        Ok(Self { db, code: Mutex::new(None), paired: RwLock::new(paired) })
    }

    /// Generate (and show) a fresh code; any previous code stops working.
    pub fn new_code(&self) -> String {
        let code = format!("{:06}", rand::rng().random_range(0..1_000_000u32));
        *self.code.lock().unwrap() = Some(Code { code: code.clone(), issued: Instant::now(), failures: 0 });
        code
    }

    pub fn current_code(&self) -> Option<String> {
        let g = self.code.lock().unwrap();
        g.as_ref().filter(|c| c.issued.elapsed() < CODE_TTL).map(|c| c.code.clone())
    }

    pub fn is_paired(&self) -> bool {
        !self.paired.read().unwrap().is_empty()
    }

    pub fn count(&self) -> usize {
        self.paired.read().unwrap().len()
    }

    /// Exchange a code for a token. Too many wrong guesses burn the code.
    pub async fn pair(&self, code: &str, origin: Option<String>) -> Option<String> {
        {
            let mut g = self.code.lock().unwrap();
            let c = g.as_mut()?;
            if c.issued.elapsed() >= CODE_TTL {
                *g = None;
                return None;
            }
            let ok = constant_time_eq(c.code.as_bytes(), code.as_bytes());
            if !ok {
                c.failures += 1;
                if c.failures >= MAX_FAILURES {
                    *g = None;
                }
                return None;
            }
            *g = None; // single use
        }
        let token = hex::encode(rand::rng().random::<[u8; 32]>());
        let entry = Paired { token_sha256: hash_token(&token), origin, created_at: crate::util::now_ms() };
        self.paired.write().unwrap().push(entry);
        self.persist().await.ok()?;
        Some(token)
    }

    /// Validate a bearer token *and* that the request's origin matches the one recorded.
    pub fn authorize(&self, token: &str, origin: Option<&str>) -> bool {
        let h = hash_token(token);
        self.paired
            .read()
            .unwrap()
            .iter()
            .any(|p| constant_time_eq(p.token_sha256.as_bytes(), h.as_bytes()) && p.origin.as_deref() == origin)
    }

    pub async fn revoke_all(&self) -> Result<()> {
        self.paired.write().unwrap().clear();
        self.persist().await
    }

    async fn persist(&self) -> Result<()> {
        let s = serde_json::to_string(&*self.paired.read().unwrap()).unwrap_or_else(|_| "[]".into());
        self.db.put_kv(KV_KEY, &s).await
    }
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}
