//! Sperren ohne „Vergiftung“: Ein Panic in einem Task, der gerade eine Sperre hält,
//! darf nicht dazu führen, dass jede weitere Abfrage dieser Sperre ebenfalls paniks
//! (std::sync markiert die Sperre sonst dauerhaft als vergiftet). Für einen
//! 24/7-Dienst ist der weiter nutzbare Zustand wichtiger als der Abbruch.

use std::sync::{Mutex, MutexGuard, PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard};

pub trait LockExt<T: ?Sized> {
    /// wie `lock().unwrap()`, aber ohne Panic bei vergifteter Sperre
    fn lk(&self) -> MutexGuard<'_, T>;
}

impl<T: ?Sized> LockExt<T> for Mutex<T> {
    fn lk(&self) -> MutexGuard<'_, T> {
        self.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

pub trait RwLockExt<T: ?Sized> {
    /// wie `read().unwrap()`, aber ohne Panic bei vergifteter Sperre
    fn rd(&self) -> RwLockReadGuard<'_, T>;
    /// wie `write().unwrap()`, aber ohne Panic bei vergifteter Sperre
    fn wr(&self) -> RwLockWriteGuard<'_, T>;
}

impl<T: ?Sized> RwLockExt<T> for RwLock<T> {
    fn rd(&self) -> RwLockReadGuard<'_, T> {
        self.read().unwrap_or_else(PoisonError::into_inner)
    }
    fn wr(&self) -> RwLockWriteGuard<'_, T> {
        self.write().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn poisoned_lock_stays_usable() {
        let m = Arc::new(Mutex::new(1));
        let m2 = m.clone();
        let _ = std::thread::spawn(move || {
            let _g = m2.lock().unwrap();
            panic!("Test-Panic mit gehaltener Sperre");
        })
        .join();
        assert!(m.is_poisoned());
        *m.lk() += 1;
        assert_eq!(*m.lk(), 2);
        let r = Arc::new(RwLock::new(5));
        let r2 = r.clone();
        let _ = std::thread::spawn(move || {
            let _g = r2.write().unwrap();
            panic!("Test-Panic");
        })
        .join();
        assert_eq!(*r.rd(), 5);
        *r.wr() = 6;
        assert_eq!(*r.rd(), 6);
    }
}
