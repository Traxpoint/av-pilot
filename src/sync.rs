//! Sperren ohne „Vergiftung“: Ein Panic in einem Task, der gerade eine Sperre hält,
//! darf nicht dazu führen, dass jede weitere Abfrage dieser Sperre ebenfalls paniks
//! (std::sync markiert die Sperre sonst dauerhaft als vergiftet). Für einen
//! 24/7-Dienst ist der weiter nutzbare Zustand wichtiger als der Abbruch.

//!
//! Außerdem: In Debug-Builds (also in allen Tests) bricht ein erneutes Sperren derselben
//! Sperre im selben Thread sofort mit einem Panic ab. Bei `std::sync::RwLock` blockiert
//! ein zweites `read()` im selben Thread, sobald ein Schreiber wartet – eine dauerhafte
//! Verklemmung (so in v1.70.0 auf dem Align Controller: Geräteliste liest, Demo-Laden
//! will schreiben). Ein zweites `lock()` auf einen Mutex verklemmt immer.

use std::ops::{Deref, DerefMut};
use std::sync::{Mutex, MutexGuard, PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard};

#[cfg(debug_assertions)]
mod held {
    use std::cell::RefCell;

    thread_local! {
        static HELD: RefCell<Vec<(usize, &'static std::panic::Location<'static>)>> =
            const { RefCell::new(Vec::new()) };
    }

    /// Merkt die Sperre für diesen Thread; Panic, wenn er sie schon hält.
    #[track_caller]
    pub fn enter(key: usize, what: &str) {
        let here = std::panic::Location::caller();
        HELD.with(|h| {
            let mut h = h.borrow_mut();
            if let Some((_, first)) = h.iter().find(|(k, _)| *k == key) {
                let first = *first;
                drop(h);
                panic!(
                    "Sperre erneut im selben Thread angefordert ({what} bei {here}, gehalten seit {first}) – das verklemmt die App"
                );
            }
            h.push((key, here));
        });
    }

    pub fn leave(key: usize) {
        HELD.with(|h| {
            let mut h = h.borrow_mut();
            if let Some(i) = h.iter().rposition(|(k, _)| *k == key) {
                h.swap_remove(i);
            }
        });
    }
}

/// Schlüssel einer Sperre (ihre Adresse), nur für die Prüfung in Debug-Builds.
#[cfg(debug_assertions)]
fn key_of<T: ?Sized>(l: &T) -> usize {
    l as *const T as *const u8 as usize
}

/// Lesesperre aus `rd()` (wie `RwLockReadGuard`).
pub struct ReadGuard<'a, T: ?Sized> {
    g: RwLockReadGuard<'a, T>,
    #[cfg(debug_assertions)]
    key: usize,
}

/// Schreibsperre aus `wr()` (wie `RwLockWriteGuard`).
pub struct WriteGuard<'a, T: ?Sized> {
    g: RwLockWriteGuard<'a, T>,
    #[cfg(debug_assertions)]
    key: usize,
}

/// Sperre aus `lk()` (wie `MutexGuard`).
pub struct LockGuard<'a, T: ?Sized> {
    g: MutexGuard<'a, T>,
    #[cfg(debug_assertions)]
    key: usize,
}

macro_rules! guard_impls {
    ($t:ident) => {
        impl<T: ?Sized> Deref for $t<'_, T> {
            type Target = T;
            fn deref(&self) -> &T {
                &self.g
            }
        }
        #[cfg(debug_assertions)]
        impl<T: ?Sized> Drop for $t<'_, T> {
            fn drop(&mut self) {
                held::leave(self.key);
            }
        }
    };
}
guard_impls!(ReadGuard);
guard_impls!(WriteGuard);
guard_impls!(LockGuard);

impl<T: ?Sized> DerefMut for WriteGuard<'_, T> {
    fn deref_mut(&mut self) -> &mut T {
        &mut self.g
    }
}
impl<T: ?Sized> DerefMut for LockGuard<'_, T> {
    fn deref_mut(&mut self) -> &mut T {
        &mut self.g
    }
}

pub trait LockExt<T: ?Sized> {
    /// wie `lock().unwrap()`, aber ohne Panic bei vergifteter Sperre
    fn lk(&self) -> LockGuard<'_, T>;
}

impl<T: ?Sized> LockExt<T> for Mutex<T> {
    #[track_caller]
    fn lk(&self) -> LockGuard<'_, T> {
        #[cfg(debug_assertions)]
        let key = key_of(self);
        #[cfg(debug_assertions)]
        held::enter(key, "Mutex::lk");
        LockGuard {
            g: self.lock().unwrap_or_else(PoisonError::into_inner),
            #[cfg(debug_assertions)]
            key,
        }
    }
}

pub trait RwLockExt<T: ?Sized> {
    /// wie `read().unwrap()`, aber ohne Panic bei vergifteter Sperre
    fn rd(&self) -> ReadGuard<'_, T>;
    /// wie `write().unwrap()`, aber ohne Panic bei vergifteter Sperre
    fn wr(&self) -> WriteGuard<'_, T>;
}

impl<T: ?Sized> RwLockExt<T> for RwLock<T> {
    #[track_caller]
    fn rd(&self) -> ReadGuard<'_, T> {
        #[cfg(debug_assertions)]
        let key = key_of(self);
        #[cfg(debug_assertions)]
        held::enter(key, "RwLock::rd");
        ReadGuard {
            g: self.read().unwrap_or_else(PoisonError::into_inner),
            #[cfg(debug_assertions)]
            key,
        }
    }
    #[track_caller]
    fn wr(&self) -> WriteGuard<'_, T> {
        #[cfg(debug_assertions)]
        let key = key_of(self);
        #[cfg(debug_assertions)]
        held::enter(key, "RwLock::wr");
        WriteGuard {
            g: self.write().unwrap_or_else(PoisonError::into_inner),
            #[cfg(debug_assertions)]
            key,
        }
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

    #[test]
    #[cfg(debug_assertions)]
    fn reentrant_lock_panics_in_debug() {
        let r = RwLock::new(1);
        let outer = r.rd();
        let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _inner = r.rd();
        }));
        assert!(res.is_err(), "zweites rd() im selben Thread muss auffallen");
        drop(outer);
        // nach dem Freigeben geht es wieder, auch aus anderen Threads parallel
        let _a = r.rd();
        std::thread::scope(|s| {
            s.spawn(|| assert_eq!(*r.rd(), 1));
        });
        let m = Mutex::new(0);
        let g = m.lk();
        assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| *m.lk())).is_err());
        drop(g);
        assert_eq!(*m.lk(), 0);
    }
}
