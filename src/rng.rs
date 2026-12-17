//! Kryptografischer Zufall aus dem Betriebssystem (getrandom).
//!
//! Ersatz für `ssh_key::rand_core::OsRng`, das es ab ssh-key 0.7 / rand_core 0.10
//! nicht mehr gibt. `OsRng.fill_bytes(&mut buf)` bleibt so lesbar wie bisher;
//! für Bibliotheken, die einen `CryptoRng` erwarten (ssh-key), liefert
//! [`crypto_rng`] die Systemquelle in der rand_core-0.10-Form.

/// Systemzufall (getrandom). Schlägt die Quelle fehl, bricht der Prozess ab:
/// ohne Zufall dürfen weder Schlüssel noch Nonces entstehen.
#[derive(Clone, Copy, Debug, Default)]
pub struct OsRng;

impl OsRng {
    pub fn fill_bytes(&self, buf: &mut [u8]) {
        getrandom::fill(buf).expect("Zufallsquelle des Betriebssystems nicht verfügbar");
    }
}

/// Systemzufall als `rand_core::CryptoRng` (rand_core 0.10, wie ssh-key 0.7).
pub fn crypto_rng() -> ssh_key::rand_core::UnwrapErr<getrandom::SysRng> {
    ssh_key::rand_core::UnwrapErr(getrandom::SysRng)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fills_with_os_randomness() {
        let mut a = [0u8; 32];
        let mut b = [0u8; 32];
        OsRng.fill_bytes(&mut a);
        OsRng.fill_bytes(&mut b);
        assert_ne!(a, [0u8; 32]);
        assert_ne!(a, b);
        let k = ssh_key::PrivateKey::random(&mut crypto_rng(), ssh_key::Algorithm::Ed25519)
            .expect("Ed25519-Schlüssel");
        assert_eq!(k.algorithm(), ssh_key::Algorithm::Ed25519);
    }
}
